use std::collections::HashSet;
use std::path::Path;

use anyhow::anyhow;
use jade_core::{
    get_wiki_root, reindex_all, reindex_root, repair_wiki_front_matter, Db, WikiIndexIssue,
};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::output::{emit_csv_rows, Globals, JsonView, ListFormat};
use crate::wiki::helpers::{emit_value, emit_values, resolve_root_id, wiki_page_to_value};
use crate::wiki::RepairArgs;

pub fn run(db: &Db, args: RepairArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let (entries, single_mode) = if let Some(rel_path_input) = &args.path {
        if args.all_repairable {
            return Err(anyhow!("--path and --all-repairable cannot be combined"));
        }
        let root_input = args
            .root
            .as_deref()
            .ok_or_else(|| anyhow!("--root is required with --path"))?;
        let entry = repair_single(db, root_input, rel_path_input, args.dry_run, globals.view)?;
        (vec![entry], true)
    } else if args.all_repairable {
        (
            repair_all(db, args.root.as_deref(), args.dry_run, globals.view)?,
            false,
        )
    } else {
        return Err(anyhow!(
            "specify --root <id> --path <rel_path> or --all-repairable"
        ));
    };

    emit_entries(&entries, format, globals, single_mode)?;
    Ok(())
}

fn repair_single(
    db: &Db,
    root_input: &str,
    rel_path_input: &str,
    dry_run: bool,
    view: JsonView,
) -> anyhow::Result<Value> {
    let root_id = resolve_root_id(db, root_input)?;
    let root = get_wiki_root(db, root_id)?;
    let rel_path = normalize_rel_path(rel_path_input);
    let absolute_path = Path::new(&root.path)
        .join(&rel_path)
        .to_string_lossy()
        .into_owned();
    if !Path::new(&absolute_path).is_file() {
        return Err(anyhow!("wiki file not found: {absolute_path}"));
    }

    if dry_run {
        let stats = reindex_root(db, root_id)?;
        let matching: Vec<WikiIndexIssue> = stats
            .issues
            .into_iter()
            .filter(|issue| normalize_rel_path(&issue.rel_path) == rel_path)
            .collect();
        let repairable = matching.iter().any(|issue| issue.repairable);
        let repair_label = matching.iter().find_map(|issue| issue.repair_label.clone());
        let message = if matching.is_empty() {
            "no front matter issues".to_owned()
        } else {
            matching
                .iter()
                .map(|issue| issue.message.clone())
                .collect::<Vec<_>>()
                .join("; ")
        };
        return Ok(json!({
            "root_id": root_id.to_string(),
            "rel_path": rel_path,
            "absolute_path": absolute_path,
            "repaired": false,
            "dry_run": true,
            "repairable": repairable,
            "repair_label": repair_label,
            "message": message,
            "issues": matching,
        }));
    }

    let content = repair_wiki_front_matter(db, root_id, &rel_path)?;
    let mut map = Map::new();
    map.insert("root_id".into(), json!(root_id.to_string()));
    map.insert("repaired".into(), json!(true));
    map.insert("dry_run".into(), json!(false));
    map.insert("repairable".into(), json!(true));
    if let Some(label) = content
        .front_matter_issues
        .first()
        .and_then(|issue| issue.repair_label.clone())
    {
        map.insert("repair_label".into(), json!(label));
    }
    let page_value = wiki_page_to_value(&content.page, &content.absolute_path, view);
    if let Value::Object(page) = page_value.clone() {
        for (key, value) in page {
            map.entry(key).or_insert(value);
        }
    }
    map.insert("page".into(), page_value);
    map.insert("repaired".into(), json!(true));
    map.insert("dry_run".into(), json!(false));
    Ok(Value::Object(map))
}

fn repair_all(
    db: &Db,
    root_input: Option<&str>,
    dry_run: bool,
    view: JsonView,
) -> anyhow::Result<Vec<Value>> {
    let stats = if let Some(input) = root_input {
        let root_id = resolve_root_id(db, input)?;
        reindex_root(db, root_id)?
    } else {
        reindex_all(db)?
    };

    let mut seen: HashSet<(Uuid, String)> = HashSet::new();
    let mut groups: Vec<(Uuid, String, Vec<WikiIndexIssue>)> = Vec::new();
    for issue in stats.issues {
        if !issue.repairable {
            continue;
        }
        let rel_path = normalize_rel_path(&issue.rel_path);
        let key = (issue.root_id, rel_path);
        if seen.insert(key.clone()) {
            groups.push((key.0, key.1, vec![issue]));
        } else if let Some(group) = groups
            .iter_mut()
            .find(|group| group.0 == key.0 && group.1 == key.1)
        {
            group.2.push(issue);
        }
    }

    let mut entries = Vec::new();
    for (root_id, rel_path, issues) in groups {
        let repair_label = issues.iter().find_map(|issue| issue.repair_label.clone());
        let absolute_path = issues
            .first()
            .map(|issue| issue.absolute_path.clone())
            .unwrap_or_default();
        let message = issues
            .iter()
            .map(|issue| issue.message.clone())
            .collect::<Vec<_>>()
            .join("; ");
        if dry_run {
            entries.push(json!({
                "root_id": root_id.to_string(),
                "rel_path": rel_path,
                "absolute_path": absolute_path,
                "repaired": false,
                "dry_run": true,
                "repairable": true,
                "repair_label": repair_label,
                "message": message,
                "issues": issues,
            }));
            continue;
        }
        match repair_wiki_front_matter(db, root_id, &rel_path) {
            Ok(content) => {
                let mut map = Map::new();
                map.insert("root_id".into(), json!(root_id.to_string()));
                map.insert("repaired".into(), json!(true));
                map.insert("dry_run".into(), json!(false));
                map.insert("repairable".into(), json!(true));
                if let Some(label) = repair_label {
                    map.insert("repair_label".into(), json!(label));
                }
                map.insert("message".into(), json!(message));
                let page_value = wiki_page_to_value(&content.page, &content.absolute_path, view);
                if let Value::Object(page) = page_value.clone() {
                    for (key, value) in page {
                        map.entry(key).or_insert(value);
                    }
                }
                map.insert("page".into(), page_value);
                map.insert("repaired".into(), json!(true));
                map.insert("dry_run".into(), json!(false));
                entries.push(Value::Object(map));
            }
            Err(err) => {
                entries.push(json!({
                    "root_id": root_id.to_string(),
                    "rel_path": rel_path,
                    "absolute_path": absolute_path,
                    "repaired": false,
                    "dry_run": false,
                    "repairable": true,
                    "repair_label": repair_label,
                    "message": message,
                    "error": err.to_string(),
                }));
            }
        }
    }
    Ok(entries)
}

fn normalize_rel_path(input: &str) -> String {
    let mut rel = input.trim().replace('\\', "/");
    while rel.starts_with('/') {
        rel = rel[1..].to_owned();
    }
    rel
}

fn emit_entries(
    entries: &[Value],
    format: ListFormat,
    globals: &Globals,
    single_mode: bool,
) -> anyhow::Result<()> {
    match format {
        ListFormat::Json => {
            if single_mode {
                if let Some(entry) = entries.first() {
                    emit_value(entry, globals.pretty, globals)?;
                }
            } else {
                emit_values(entries, ListFormat::Json, globals)?;
            }
        }
        ListFormat::Ndjson => {
            if single_mode {
                if let Some(entry) = entries.first() {
                    crate::wiki::helpers::emit_single(entry, ListFormat::Ndjson, globals, || {
                        Ok(())
                    })?;
                }
            } else {
                emit_values(entries, ListFormat::Ndjson, globals)?;
            }
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = entries
                .iter()
                .map(|entry| {
                    vec![
                        string_field(entry, "root_id"),
                        string_field(entry, "rel_path"),
                        string_field(entry, "absolute_path"),
                        string_field(entry, "repaired"),
                        string_field(entry, "dry_run"),
                        string_field(entry, "repairable"),
                        string_field(entry, "repair_label"),
                        string_field(entry, "message"),
                        string_field(entry, "error"),
                    ]
                })
                .collect();
            emit_csv_rows(
                &[
                    "root_id",
                    "rel_path",
                    "absolute_path",
                    "repaired",
                    "dry_run",
                    "repairable",
                    "repair_label",
                    "message",
                    "error",
                ],
                &rows,
            );
        }
        ListFormat::Plain => {
            if entries.is_empty() {
                println!("(no repairable issues)");
                return Ok(());
            }
            for entry in entries {
                let rel_path = entry.get("rel_path").and_then(Value::as_str).unwrap_or("");
                if let Some(error) = entry.get("error").and_then(Value::as_str) {
                    println!("failed to repair {rel_path}: {error}");
                } else if entry
                    .get("dry_run")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    if entry
                        .get("repairable")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        let message = entry.get("message").and_then(Value::as_str).unwrap_or("");
                        println!("would repair {rel_path}: {message}");
                    } else {
                        println!("nothing to repair in {rel_path}");
                    }
                } else {
                    println!("repaired {rel_path}");
                }
            }
        }
    }
    Ok(())
}

fn string_field(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}
