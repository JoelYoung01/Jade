use jade_core::{delete_task, get_task, list_tasks, Db};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::ids::resolve_id;
use crate::output::{emit_csv_rows, emit_json_value, Globals, ListFormat};
use crate::tasks::{project_if_fields, DeleteArgs};

pub fn run(db: &Db, args: DeleteArgs, globals: &Globals) -> anyhow::Result<()> {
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

    // Validate every target exists before deleting anything.
    let mut targets = Vec::with_capacity(ids.len());
    for id in &ids {
        targets.push(get_task(db, *id)?);
    }

    if !args.dry_run {
        for task in &targets {
            delete_task(db, task.id)?;
        }
    }

    let format = globals.effective_format(None);
    let values: Vec<Value> = targets
        .iter()
        .map(|task| {
            if args.dry_run {
                json!({
                    "dry_run": true,
                    "deleted": false,
                    "id": task.id,
                })
            } else {
                json!({
                    "deleted": true,
                    "id": task.id,
                })
            }
        })
        .collect();

    match format {
        ListFormat::Plain => {
            for task in &targets {
                if args.dry_run {
                    println!("[dry-run] Would delete task {} ({})", task.id, task.title);
                } else {
                    println!("Deleted task {} ({})", task.id, task.title);
                }
            }
        }
        ListFormat::Csv => {
            let headers = ["id", "deleted", "dry_run"];
            let rows: Vec<Vec<String>> = targets
                .iter()
                .map(|task| {
                    vec![
                        task.id.to_string(),
                        (!args.dry_run).to_string(),
                        args.dry_run.to_string(),
                    ]
                })
                .collect();
            emit_csv_rows(&headers, &rows);
        }
        ListFormat::Json => {
            let mut value = if values.len() == 1 {
                values.into_iter().next().unwrap_or(Value::Null)
            } else {
                Value::Array(values)
            };
            value = project_if_fields(value, globals);
            emit_json_value(&value, globals.pretty)?;
        }
        ListFormat::Ndjson => {
            for value in values {
                let value = project_if_fields(value, globals);
                println!("{}", serde_json::to_string(&value)?);
            }
        }
    }
    Ok(())
}
