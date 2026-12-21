use anyhow::anyhow;
use jade_core::{
    latest_event_seq, list_task_events, list_task_events_since, list_tasks, Db,
    ListTaskEventsInput, ListTaskEventsSinceInput, TaskEvent, TaskEventType,
};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::ids::resolve_id;
use crate::output::{emit_csv_rows, emit_json_value, truncate_text, Globals, JsonView, ListFormat};
use crate::tasks::{project_if_fields, HistoryArgs};

pub fn run(db: &Db, args: HistoryArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    if args.latest_seq {
        return emit_latest_seq(db, globals, format);
    }

    let task_id = match args.id.as_deref() {
        Some(raw) => Some(resolve_history_id(db, raw)?),
        None => None,
    };
    let event_types = parse_event_types(&args.event_types)?;

    let mut events = if let Some(after_seq) = args.after_seq {
        list_task_events_since(
            db,
            ListTaskEventsSinceInput {
                after_seq,
                limit: Some(u32::MAX),
            },
        )?
    } else {
        list_task_events(
            db,
            ListTaskEventsInput {
                task_id,
                limit: Some(u32::MAX),
            },
        )?
    };

    if let Some(task_id) = task_id {
        events.retain(|event| event.task_id == task_id);
    }
    if !event_types.is_empty() {
        events.retain(|event| event_types.contains(&event.event_type));
    }
    if let Some(origin) = &args.origin {
        events.retain(|event| event.origin == *origin);
    }

    let total = events.len();
    let start = args.offset.min(total);
    let end = start.saturating_add(args.limit as usize).min(total);
    let page = &events[start..end];
    let full = globals.view == JsonView::Full || args.full;

    match format {
        ListFormat::Plain => print_events(page, globals.no_truncate),
        ListFormat::Csv => {
            let headers = [
                "seq",
                "id",
                "task_id",
                "event_type",
                "origin",
                "created_at",
                "payload",
            ];
            let rows: Vec<Vec<String>> = page
                .iter()
                .map(|event| {
                    let payload = if full {
                        event.payload.clone()
                    } else {
                        slim_payload(event.event_type, &event.payload)
                    };
                    vec![
                        event.seq.to_string(),
                        event.id.to_string(),
                        event.task_id.to_string(),
                        event.event_type.as_str().to_owned(),
                        event.origin.clone(),
                        event.created_at.to_rfc3339(),
                        serde_json::to_string(&payload).unwrap_or_default(),
                    ]
                })
                .collect();
            emit_csv_rows(&headers, &rows);
        }
        ListFormat::Json => {
            let value = Value::Array(
                page.iter()
                    .map(|event| event_to_value(event, full))
                    .collect(),
            );
            let value = project_if_fields(value, globals);
            emit_json_value(&value, globals.pretty)?;
        }
        ListFormat::Ndjson => {
            for event in page {
                let value = project_if_fields(event_to_value(event, full), globals);
                println!("{}", serde_json::to_string(&value)?);
            }
        }
    }
    Ok(())
}

pub fn run_latest_seq(db: &Db, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(None);
    emit_latest_seq(db, globals, format)
}

fn emit_latest_seq(db: &Db, globals: &Globals, format: ListFormat) -> anyhow::Result<()> {
    let seq = latest_event_seq(db)?;
    match format {
        ListFormat::Plain => println!("{seq}"),
        ListFormat::Csv => {
            emit_csv_rows(&["latest_seq"], &[vec![seq.to_string()]]);
        }
        ListFormat::Json => {
            let value = project_if_fields(json!({ "latest_seq": seq }), globals);
            emit_json_value(&value, globals.pretty)?;
        }
        ListFormat::Ndjson => {
            let value = project_if_fields(json!({ "latest_seq": seq }), globals);
            println!("{}", serde_json::to_string(&value)?);
        }
    }
    Ok(())
}

fn resolve_history_id(db: &Db, raw: &str) -> anyhow::Result<Uuid> {
    let active = list_tasks(db)?;
    let mut candidates: Vec<(Uuid, String)> = active
        .iter()
        .map(|task| (task.id, task.title.clone()))
        .collect();
    // Deleted tasks are absent from list_tasks, so also collect task ids from
    // the event log (and use snapshot titles as labels when available).
    let events = list_task_events(
        db,
        ListTaskEventsInput {
            task_id: None,
            limit: Some(u32::MAX),
        },
    )?;
    for event in &events {
        if candidates.iter().any(|(id, _)| *id == event.task_id) {
            continue;
        }
        let title = event
            .payload
            .pointer("/task/title")
            .and_then(Value::as_str)
            .or_else(|| event.payload.get("title").and_then(Value::as_str))
            .unwrap_or("")
            .to_owned();
        candidates.push((event.task_id, title));
    }
    resolve_id(raw, candidates, "task")
}

fn parse_event_types(raw: &[String]) -> anyhow::Result<Vec<TaskEventType>> {
    let mut out = Vec::new();
    for value in raw {
        let normalized = value.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            continue;
        }
        let event_type = TaskEventType::parse(&normalized).map_err(|e| anyhow!("{e}"))?;
        if !out.contains(&event_type) {
            out.push(event_type);
        }
    }
    Ok(out)
}

fn event_to_value(event: &TaskEvent, full: bool) -> Value {
    if full {
        return serde_json::to_value(event).unwrap_or(Value::Null);
    }
    let mut map = Map::new();
    map.insert("seq".into(), json!(event.seq));
    map.insert("id".into(), json!(event.id));
    map.insert("task_id".into(), json!(event.task_id));
    map.insert("event_type".into(), json!(event.event_type.as_str()));
    map.insert("origin".into(), json!(event.origin));
    map.insert("created_at".into(), json!(event.created_at));
    map.insert(
        "payload".into(),
        slim_payload(event.event_type, &event.payload),
    );
    Value::Object(map)
}

fn slim_payload(event_type: TaskEventType, payload: &Value) -> Value {
    let Value::Object(original) = payload else {
        return payload.clone();
    };
    let mut map = original.clone();
    let task = map.remove("task");
    match event_type {
        TaskEventType::Updated => map.remove("changes").map_or_else(
            || Value::Object(map),
            |changes| json!({ "changes": changes }),
        ),
        TaskEventType::Deleted => {
            let title = map.get("title").cloned().or_else(|| {
                task.as_ref()
                    .and_then(|snapshot| snapshot.get("title"))
                    .cloned()
            });
            match title {
                Some(title) => json!({ "title": title }),
                None => Value::Object(Map::new()),
            }
        }
        TaskEventType::Created => Value::Object(map),
    }
}

fn print_events(events: &[TaskEvent], no_truncate: bool) {
    if events.is_empty() {
        println!("(no events)");
        return;
    }

    let header = format!("{:<23}  {:<36}  {:<8}  CHANGES", "WHEN", "TASK", "TYPE");
    println!("{header}");
    println!("{}", "-".repeat(header.chars().count()));
    for event in events {
        let when = event.created_at.format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let summary = summarize_payload(event.event_type, &event.payload);
        let summary = truncate_text(&summary, 80, no_truncate);
        println!(
            "{:<23}  {:<36}  {:<8}  {}",
            when,
            event.task_id,
            event.event_type.as_str(),
            summary
        );
    }
}

fn summarize_payload(event_type: TaskEventType, payload: &Value) -> String {
    match event_type {
        TaskEventType::Created => {
            let title = payload
                .get("title")
                .or_else(|| payload.pointer("/task/title"))
                .and_then(Value::as_str)
                .unwrap_or("(untitled)");
            payload
                .get("spawned_from")
                .and_then(Value::as_str)
                .map_or_else(
                    || format!("created \"{title}\""),
                    |from| format!("created \"{title}\" (spawned from {from})"),
                )
        }
        TaskEventType::Deleted => payload
            .pointer("/task/title")
            .and_then(Value::as_str)
            .or_else(|| payload.get("title").and_then(Value::as_str))
            .map_or_else(
                || "deleted".to_owned(),
                |title| format!("deleted \"{title}\""),
            ),
        TaskEventType::Updated => {
            // Prefer nested `changes` (sync envelope); fall back to flat field map.
            let changes = payload
                .get("changes")
                .and_then(Value::as_object)
                .or_else(|| payload.as_object());
            let Some(obj) = changes else {
                return payload.to_string();
            };
            let mut parts = Vec::new();
            for (field, change) in obj {
                if field == "task" || field == "changes" {
                    continue;
                }
                let Some(change_obj) = change.as_object() else {
                    continue;
                };
                if !change_obj.contains_key("old") && !change_obj.contains_key("new") {
                    continue;
                }
                let old = format_value(change.get("old"));
                let new = format_value(change.get("new"));
                parts.push(format!("{field}: {old} -> {new}"));
            }
            if parts.is_empty() {
                "(no field changes)".to_owned()
            } else {
                parts.join("; ")
            }
        }
    }
}

fn format_value(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "null".to_owned(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => {
            let joined = items
                .iter()
                .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{joined}]")
        }
        Some(other) => other.to_string(),
    }
}
