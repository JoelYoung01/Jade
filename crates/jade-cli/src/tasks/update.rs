use anyhow::{anyhow, bail};
use chrono::Utc;
use jade_core::{
    first_monday_next_month, get_task, list_tasks, next_monday, normalize_cron, push_to_today,
    push_to_tomorrow, update_task, Db, DueUpdate, RepeatCronUpdate, StatusUpdateResult, Tag, Task,
    TaskStatus, UpdateTaskInput,
};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::due::parse_due_for_update;
use crate::ids::resolve_id;
use crate::output::{
    emit_csv_rows, emit_json_value, read_stdin_text, status_update_to_value, task_to_value,
    Globals, ListFormat,
};
use crate::tasks::{
    print_task_fields, project_if_fields, task_csv_row, UpdateArgs, TASK_CSV_HEADERS,
};

pub fn run(db: &Db, args: UpdateArgs, globals: &Globals) -> anyhow::Result<()> {
    let status = args
        .status
        .as_deref()
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            TaskStatus::parse(&normalized).map_err(|e| anyhow!("{e}"))
        })
        .transpose()?;

    let due = args.due.as_deref().map(parse_due_for_update).transpose()?;

    let repeat_cron = match args.repeat.as_deref() {
        None => None,
        Some(value) if value.eq_ignore_ascii_case("none") => Some(RepeatCronUpdate::Clear),
        Some(value) => {
            normalize_cron(Some(value))?;
            Some(RepeatCronUpdate::Set(value.to_owned()))
        }
    };

    let description = if args.stdin {
        Some(read_stdin_text()?)
    } else {
        args.description.clone()
    };

    let has_tag_edits = !args.add_tags.is_empty() || !args.remove_tags.is_empty();
    let replace_tags = if args.clear_tags {
        Some(Vec::new())
    } else if !args.tags.is_empty() {
        Some(args.tags.clone())
    } else {
        None
    };

    if args.title.is_none()
        && description.is_none()
        && status.is_none()
        && due.is_none()
        && replace_tags.is_none()
        && !has_tag_edits
        && repeat_cron.is_none()
    {
        bail!("no fields to update");
    }

    if let Some(title) = &args.title {
        if title.trim().is_empty() {
            bail!("title cannot be empty");
        }
    }
    for name in args
        .tags
        .iter()
        .chain(args.add_tags.iter())
        .chain(args.remove_tags.iter())
    {
        if name.trim().is_empty() {
            bail!("tag name cannot be empty");
        }
    }

    // Resolve every target id up front; this also validates all ids exist before
    // any task is mutated.
    let all_tasks = list_tasks(db)?;
    let candidates: Vec<(Uuid, String)> = all_tasks
        .iter()
        .map(|task| (task.id, task.title.clone()))
        .collect();
    let mut ids = Vec::new();
    for raw in &args.id {
        let id = resolve_id(raw, candidates.clone(), "task")?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }

    let mut current_tasks = Vec::with_capacity(ids.len());
    for id in &ids {
        current_tasks.push(get_task(db, *id)?);
    }

    let planned_tags: Vec<Option<Vec<String>>> = current_tasks
        .iter()
        .map(|task| {
            if has_tag_edits {
                Some(apply_tag_edits(task, &args.add_tags, &args.remove_tags))
            } else {
                replace_tags.clone()
            }
        })
        .collect();

    if args.dry_run {
        let mut previews = Vec::with_capacity(current_tasks.len());
        for (current, tag_names) in current_tasks.iter().zip(planned_tags.iter()) {
            let (preview, changes) = build_preview(
                current,
                &args,
                &description,
                status,
                due,
                &repeat_cron,
                tag_names,
            )?;
            previews.push(DryRunPreview {
                current_id: current.id,
                current_title: current.title.clone(),
                preview,
                changes,
            });
        }
        return emit_dry_run(&previews, globals);
    }

    let mut results = Vec::with_capacity(current_tasks.len());
    for (current, tag_names) in current_tasks.iter().zip(planned_tags.into_iter()) {
        let result = update_task(
            db,
            UpdateTaskInput {
                id: current.id,
                title: args.title.clone(),
                description: description.clone(),
                status,
                due,
                tag_names,
                repeat_cron: repeat_cron.clone(),
            },
        )?;
        results.push(result);
    }

    emit_update_results(&results, globals)
}

fn apply_tag_edits(current: &Task, add: &[String], remove: &[String]) -> Vec<String> {
    let removed: Vec<String> = remove
        .iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let mut out: Vec<String> = current
        .tags
        .iter()
        .filter(|tag| !removed.contains(&tag.name.to_lowercase()))
        .map(|tag| tag.name.clone())
        .collect();
    for name in add {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(trimmed))
        {
            out.push(trimmed.to_owned());
        }
    }
    out
}

struct DryRunPreview {
    current_id: Uuid,
    current_title: String,
    preview: Task,
    changes: Value,
}

fn build_preview(
    current: &Task,
    args: &UpdateArgs,
    description: &Option<String>,
    status: Option<TaskStatus>,
    due: Option<DueUpdate>,
    repeat_cron: &Option<RepeatCronUpdate>,
    tag_names: &Option<Vec<String>>,
) -> anyhow::Result<(Task, Value)> {
    let title = match &args.title {
        Some(title) => title.trim().to_owned(),
        None => current.title.clone(),
    };

    let description_after = match description {
        Some(description) => {
            let trimmed = description.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
        None => current.description.clone(),
    };

    let status_after = status.unwrap_or(current.status);
    let due_after = match due {
        None => current.due_at,
        Some(DueUpdate::Today) => push_to_today(current.due_at),
        Some(DueUpdate::Tomorrow) => push_to_tomorrow(current.due_at),
        Some(DueUpdate::NextMonday) => next_monday(current.due_at),
        Some(DueUpdate::FirstMondayNextMonth) => first_monday_next_month(current.due_at),
        Some(DueUpdate::At(dt)) => dt,
    };

    let repeat_after = match repeat_cron {
        None => current.repeat_cron.clone(),
        Some(RepeatCronUpdate::Clear) => None,
        Some(RepeatCronUpdate::Set(expr)) => normalize_cron(Some(expr))?,
    };
    let becoming_complete =
        status_after == TaskStatus::Complete && current.status != TaskStatus::Complete;
    let stored_repeat = if becoming_complete && repeat_after.is_some() {
        None
    } else {
        repeat_after
    };

    let now = Utc::now();
    let mut tags_after: Vec<Tag> = match tag_names {
        Some(names) => {
            let mut out = Vec::new();
            for name in names {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if out
                    .iter()
                    .any(|tag: &Tag| tag.name.eq_ignore_ascii_case(trimmed))
                {
                    continue;
                }
                let tag = current
                    .tags
                    .iter()
                    .find(|tag| tag.name.eq_ignore_ascii_case(trimmed))
                    .cloned()
                    .unwrap_or_else(|| Tag {
                        id: Uuid::new_v4(),
                        name: trimmed.to_owned(),
                        created_at: now,
                        updated_at: now,
                    });
                out.push(tag);
            }
            out
        }
        None => current.tags.clone(),
    };
    tags_after.sort_by_key(|tag| tag.name.to_lowercase());

    let preview = Task {
        id: current.id,
        title,
        description: description_after,
        status: status_after,
        due_at: due_after,
        repeat_cron: stored_repeat,
        created_at: current.created_at,
        updated_at: now,
        deleted_at: None,
        tags: tags_after,
    };

    let changes = compute_changes(current, &preview, tag_names.is_some());
    Ok((preview, changes))
}

fn compute_changes(current: &Task, preview: &Task, include_tags: bool) -> Value {
    let mut changes = Map::new();
    if current.title != preview.title {
        changes.insert(
            "title".into(),
            field_change(json!(&current.title), json!(&preview.title)),
        );
    }
    if current.description != preview.description {
        changes.insert(
            "description".into(),
            field_change(json!(&current.description), json!(&preview.description)),
        );
    }
    if current.status != preview.status {
        changes.insert(
            "status".into(),
            field_change(
                json!(current.status.as_str()),
                json!(preview.status.as_str()),
            ),
        );
    }
    if current.due_at != preview.due_at {
        changes.insert(
            "due_at".into(),
            field_change(
                json!(current.due_at.to_rfc3339()),
                json!(preview.due_at.to_rfc3339()),
            ),
        );
    }
    if current.repeat_cron != preview.repeat_cron {
        changes.insert(
            "repeat_cron".into(),
            field_change(json!(&current.repeat_cron), json!(&preview.repeat_cron)),
        );
    }
    if include_tags {
        let old_tags: Vec<&str> = current.tags.iter().map(|tag| tag.name.as_str()).collect();
        let new_tags: Vec<&str> = preview.tags.iter().map(|tag| tag.name.as_str()).collect();
        if old_tags != new_tags {
            changes.insert(
                "tags".into(),
                field_change(json!(old_tags), json!(new_tags)),
            );
        }
    }
    Value::Object(changes)
}

fn field_change(old: Value, new: Value) -> Value {
    json!({ "old": old, "new": new })
}

fn dry_run_value(item: &DryRunPreview, globals: &Globals) -> Value {
    let mut value = task_to_value(&item.preview, globals.view);
    if let Value::Object(map) = &mut value {
        map.insert("dry_run".into(), Value::Bool(true));
        map.insert("changes".into(), item.changes.clone());
    }
    value
}

fn emit_dry_run(previews: &[DryRunPreview], globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(None);
    match format {
        ListFormat::Plain => {
            for (index, item) in previews.iter().enumerate() {
                if index > 0 {
                    println!();
                }
                println!(
                    "[dry-run] Would update task {} ({})",
                    item.current_id, item.current_title
                );
                let Some(changes) = item.changes.as_object() else {
                    println!("  (no field changes)");
                    continue;
                };
                if changes.is_empty() {
                    println!("  (no field changes)");
                } else {
                    for (field, change) in changes {
                        let old = format_change_value(change.get("old"));
                        let new = format_change_value(change.get("new"));
                        println!("  {field}: {old} -> {new}");
                    }
                }
            }
            Ok(())
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = previews
                .iter()
                .map(|item| task_csv_row(&item.preview))
                .collect();
            emit_csv_rows(&TASK_CSV_HEADERS, &rows);
            Ok(())
        }
        ListFormat::Json => {
            let values: Vec<Value> = previews
                .iter()
                .map(|item| dry_run_value(item, globals))
                .collect();
            let mut value = if values.len() == 1 {
                values.into_iter().next().unwrap_or(Value::Null)
            } else {
                Value::Array(values)
            };
            value = project_if_fields(value, globals);
            emit_json_value(&value, globals.pretty)
        }
        ListFormat::Ndjson => {
            for item in previews {
                let value = project_if_fields(dry_run_value(item, globals), globals);
                println!("{}", serde_json::to_string(&value)?);
            }
            Ok(())
        }
    }
}

fn format_change_value(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "null".to_owned(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => {
            let joined = items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map_or_else(|| item.to_string(), str::to_owned)
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{joined}]")
        }
        Some(other) => other.to_string(),
    }
}

fn emit_update_results(results: &[StatusUpdateResult], globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(None);
    match format {
        ListFormat::Plain => {
            for (index, result) in results.iter().enumerate() {
                if index > 0 {
                    println!();
                }
                if let Some(spawned) = &result.spawned {
                    println!("Spawned next occurrence:");
                    print_task_fields(spawned);
                    println!();
                    println!("Completed:");
                }
                print_task_fields(&result.task);
            }
            Ok(())
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = results
                .iter()
                .map(|result| task_csv_row(&result.task))
                .collect();
            emit_csv_rows(&TASK_CSV_HEADERS, &rows);
            Ok(())
        }
        ListFormat::Json => {
            let values: Vec<Value> = results
                .iter()
                .map(|result| status_update_to_value(result, globals.view))
                .collect();
            let mut value = if values.len() == 1 {
                values.into_iter().next().unwrap_or(Value::Null)
            } else {
                Value::Array(values)
            };
            value = project_if_fields(value, globals);
            emit_json_value(&value, globals.pretty)
        }
        ListFormat::Ndjson => {
            for result in results {
                let value =
                    project_if_fields(status_update_to_value(result, globals.view), globals);
                println!("{}", serde_json::to_string(&value)?);
            }
            Ok(())
        }
    }
}
