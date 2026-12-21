use std::io::Read;
use std::path::PathBuf;

use anyhow::Context;
use clap::ValueEnum;
use jade_core::{StatusUpdateResult, Task};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ListFormat {
    /// Human-readable table
    Plain,
    /// CSV with header row
    Csv,
    /// Pretty-printed JSON array
    Json,
    /// One compact JSON object per line
    Ndjson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum JsonView {
    /// Compact task representation (core fields only, tags as strings)
    Compact,
    /// Full serialized domain objects
    Full,
}

#[derive(Debug, Clone)]
pub struct Globals {
    pub db: Option<PathBuf>,
    pub json: bool,
    pub format: Option<ListFormat>,
    pub pretty: bool,
    pub view: JsonView,
    pub fields: Option<Vec<String>>,
    pub no_truncate: bool,
}

impl Default for Globals {
    fn default() -> Self {
        Self {
            db: None,
            json: false,
            format: None,
            pretty: false,
            view: JsonView::Compact,
            fields: None,
            no_truncate: false,
        }
    }
}

impl Globals {
    /// Resolve the effective list format: local flag > global --format > --json > plain.
    pub fn effective_format(&self, local: Option<ListFormat>) -> ListFormat {
        if let Some(format) = local {
            format
        } else if let Some(format) = self.format {
            format
        } else if self.json {
            ListFormat::Json
        } else {
            ListFormat::Plain
        }
    }

    pub fn is_json_like(&self, local: Option<ListFormat>) -> bool {
        matches!(
            self.effective_format(local),
            ListFormat::Json | ListFormat::Ndjson
        ) || self.json
    }

    pub fn is_compact(&self) -> bool {
        self.view == JsonView::Compact
    }
}

pub fn emit_json_value(value: &Value, pretty: bool) -> anyhow::Result<()> {
    if pretty {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        println!("{}", serde_json::to_string(value)?);
    }
    Ok(())
}

pub fn emit_json<T: serde::Serialize>(value: &T, globals: &Globals) -> anyhow::Result<()> {
    let mut value = serde_json::to_value(value)?;
    if let Some(fields) = &globals.fields {
        value = project_value(value, fields);
    }
    emit_json_value(&value, globals.pretty)
}

pub fn emit_ndjson<T: serde::Serialize>(items: &[T], globals: &Globals) -> anyhow::Result<()> {
    for item in items {
        let mut value = serde_json::to_value(item)?;
        if let Some(fields) = &globals.fields {
            value = project_value(value, fields);
        }
        println!("{}", serde_json::to_string(&value)?);
    }
    Ok(())
}

#[must_use]
pub fn project_value(value: Value, fields: &[String]) -> Value {
    match value {
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| project_value(item, fields))
                .collect(),
        ),
        Value::Object(map) => {
            let mut out = Map::new();
            for field in fields {
                let path: Vec<&str> = field.split('.').collect();
                if path.len() == 1 {
                    if let Some(v) = map.get(field) {
                        out.insert(field.clone(), v.clone());
                    }
                } else if let Some(v) = get_path(&map, &path) {
                    insert_path(&mut out, &path, v.clone());
                }
            }
            Value::Object(out)
        }
        other => other,
    }
}

fn get_path<'a>(map: &'a Map<String, Value>, path: &[&str]) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    let value = map.get(*first)?;
    if rest.is_empty() {
        return Some(value);
    }
    value.as_object().and_then(|next| get_path(next, rest))
}

fn insert_path(out: &mut Map<String, Value>, path: &[&str], value: Value) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        out.insert((*first).to_owned(), value);
        return;
    }
    let entry = out
        .entry((*first).to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    if let Some(child) = entry.as_object_mut() {
        insert_path(child, rest, value);
    }
}

pub fn emit_csv_rows(headers: &[&str], rows: &[Vec<String>]) {
    println!(
        "{}",
        headers
            .iter()
            .map(|h| csv_escape(h))
            .collect::<Vec<_>>()
            .join(",")
    );
    for row in rows {
        println!(
            "{}",
            row.iter()
                .map(|cell| csv_escape(cell))
                .collect::<Vec<_>>()
                .join(",")
        );
    }
}

#[must_use]
pub fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_owned()
    }
}

#[must_use]
pub fn truncate_text(value: &str, max: usize, no_truncate: bool) -> String {
    if no_truncate || value.chars().count() <= max {
        return value.to_owned();
    }
    let mut out: String = value.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub fn read_stdin_text() -> anyhow::Result<String> {
    let mut buf = String::new();
    std::io::stdin()
        .read_to_string(&mut buf)
        .context("failed to read stdin")?;
    Ok(buf)
}

#[must_use]
pub fn task_to_value(task: &Task, view: JsonView) -> Value {
    match view {
        JsonView::Full => serde_json::to_value(task).unwrap_or(Value::Null),
        JsonView::Compact => {
            let mut map = Map::new();
            map.insert("id".into(), json!(task.id));
            map.insert("title".into(), json!(task.title));
            if let Some(description) = &task.description {
                map.insert("description".into(), json!(description));
            }
            map.insert("status".into(), json!(task.status));
            map.insert("due_at".into(), json!(task.due_at));
            if let Some(repeat_cron) = &task.repeat_cron {
                map.insert("repeat_cron".into(), json!(repeat_cron));
            }
            let tags: Vec<&str> = task.tags.iter().map(|t| t.name.as_str()).collect();
            map.insert("tags".into(), json!(tags));
            Value::Object(map)
        }
    }
}

#[must_use]
pub fn status_update_to_value(result: &StatusUpdateResult, view: JsonView) -> Value {
    let mut value = task_to_value(&result.task, view);
    if let Some(spawned) = &result.spawned {
        if let Value::Object(map) = &mut value {
            map.insert("spawned".into(), task_to_value(spawned, view));
        }
    }
    value
}

pub fn print_error(err: &anyhow::Error, json_mode: bool) {
    if json_mode {
        eprintln!("{}", json!({ "error": format!("{err:#}") }));
    } else {
        eprintln!("error: {err:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globals_format_priority() {
        let mut g = Globals::default();
        assert_eq!(g.effective_format(None), ListFormat::Plain);
        assert!(!g.is_json_like(None));
        g.json = true;
        assert_eq!(g.effective_format(None), ListFormat::Json);
        assert!(g.is_json_like(Some(ListFormat::Plain)));
        g.format = Some(ListFormat::Csv);
        assert_eq!(g.effective_format(None), ListFormat::Csv);
        assert_eq!(
            g.effective_format(Some(ListFormat::Ndjson)),
            ListFormat::Ndjson
        );
        assert!(g.is_json_like(Some(ListFormat::Ndjson)));
    }

    #[test]
    fn project_value_handles_arrays_and_dotted_paths() {
        let value = json!([
            {"id": "1", "title": "a", "page": {"title": "p", "rel_path": "x.md"}},
            {"id": "2", "title": "b", "page": {"title": "q", "rel_path": "y.md"}}
        ]);
        let fields = vec!["id".to_owned(), "page.title".to_owned()];
        let projected = project_value(value, &fields);
        assert_eq!(projected[0]["id"], "1");
        assert_eq!(projected[0]["page"]["title"], "p");
        assert!(projected[0].get("title").is_none());
        assert!(projected[0]["page"].get("rel_path").is_none());
    }

    #[test]
    fn csv_and_truncate_helpers() {
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("a\"b"), "\"a\"\"b\"");
        assert_eq!(truncate_text("abcdef", 4, false), "abc…");
        assert_eq!(truncate_text("abcdef", 4, true), "abcdef");
    }
}
