use clap::{Args, Subcommand};
use jade_core::{count_tasks_with_tag, delete_tag, ensure_tag, list_tags, Db, Tag};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::db::open_cli_db;
use crate::ids::resolve_id;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, truncate_text, Globals, ListFormat};

#[derive(Debug, Subcommand)]
pub enum TagsCommand {
    /// List tags with task counts
    List(ListArgs),
    /// Create a tag if it does not already exist
    #[command(alias = "ensure")]
    Add(AddArgs),
    /// Delete one or more tags
    Delete(DeleteArgs),
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Maximum number of tags to return (0 = unlimited)
    #[arg(long)]
    pub limit: Option<usize>,

    /// Number of tags to skip
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Print only the total number of tags
    #[arg(long)]
    pub count: bool,

    /// Print only tag ids
    #[arg(long)]
    pub ids_only: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct AddArgs {
    /// Tag name
    pub name: String,
}

#[derive(Debug, Args)]
pub struct DeleteArgs {
    /// Tag id (UUID or short prefix). Repeat or comma-separate to delete multiple
    #[arg(long, required = true, value_delimiter = ',')]
    pub id: Vec<String>,

    /// Show what would be deleted without deleting anything
    #[arg(long)]
    pub dry_run: bool,
}

pub fn run(command: TagsCommand, globals: &Globals) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    match command {
        TagsCommand::List(args) => list(&db, args, globals),
        TagsCommand::Add(args) => add(&db, args, globals),
        TagsCommand::Delete(args) => delete(&db, args, globals),
    }
}

fn list(db: &Db, args: ListArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let tags = list_tags(db)?;

    if args.count {
        let count = tags.len();
        match format {
            ListFormat::Plain => println!("{count}"),
            ListFormat::Csv => emit_csv_rows(&["count"], &[vec![count.to_string()]]),
            ListFormat::Json => emit_json(&json!({ "count": count }), globals)?,
            ListFormat::Ndjson => emit_ndjson(&[json!({ "count": count })], globals)?,
        }
        return Ok(());
    }

    let total = tags.len();
    let start = args.offset.min(total);
    let limit = args.limit.filter(|value| *value > 0).unwrap_or(usize::MAX);
    let page: Vec<&Tag> = tags.iter().skip(start).take(limit).collect();

    if args.ids_only {
        let ids: Vec<String> = page.iter().map(|tag| tag.id.to_string()).collect();
        match format {
            ListFormat::Plain => {
                for id in &ids {
                    println!("{id}");
                }
            }
            ListFormat::Csv => {
                let rows: Vec<Vec<String>> = ids.iter().map(|id| vec![id.clone()]).collect();
                emit_csv_rows(&["id"], &rows);
            }
            ListFormat::Json => emit_json(&ids, globals)?,
            ListFormat::Ndjson => emit_ndjson(&ids, globals)?,
        }
    } else {
        let mut items = Vec::with_capacity(page.len());
        for tag in &page {
            let task_count = count_tasks_with_tag(db, tag.id)?;
            items.push(tag_value(tag, task_count, globals));
        }

        match format {
            ListFormat::Plain => print_plain(&items, globals),
            ListFormat::Csv => print_csv(&items),
            ListFormat::Json => emit_json(&items, globals)?,
            ListFormat::Ndjson => emit_ndjson(&items, globals)?,
        }
    }

    if !page.is_empty() {
        let end = args.offset.saturating_add(page.len());
        if end < total {
            let hint = format!(
                "showing {}-{} of {total}; pass --limit/--offset",
                args.offset + 1,
                end
            );
            if format == ListFormat::Plain {
                println!("{hint}");
            } else {
                eprintln!("{hint}");
            }
        }
    }

    Ok(())
}

fn add(db: &Db, args: AddArgs, globals: &Globals) -> anyhow::Result<()> {
    let tag = ensure_tag(db, &args.name)?;
    let task_count = count_tasks_with_tag(db, tag.id)?;
    let value = tag_value(&tag, task_count, globals);

    match globals.effective_format(None) {
        ListFormat::Plain => {
            println!(
                "ensured tag {} ({}) with {} task(s)",
                tag.name, tag.id, task_count
            );
        }
        ListFormat::Csv => {
            emit_csv_rows(
                &["id", "name", "task_count"],
                &[vec![
                    tag.id.to_string(),
                    tag.name.clone(),
                    task_count.to_string(),
                ]],
            );
        }
        ListFormat::Json => emit_json(&value, globals)?,
        ListFormat::Ndjson => emit_ndjson(std::slice::from_ref(&value), globals)?,
    }
    Ok(())
}

fn delete(db: &Db, args: DeleteArgs, globals: &Globals) -> anyhow::Result<()> {
    let tags = list_tags(db)?;

    // Resolve and validate every id before deleting any tag.
    let mut resolved: Vec<Uuid> = Vec::with_capacity(args.id.len());
    for input in &args.id {
        let id = resolve_id(
            input,
            tags.iter().map(|tag| (tag.id, tag.name.as_str())),
            "tag",
        )?;
        if !resolved.contains(&id) {
            resolved.push(id);
        }
    }

    let mut targets: Vec<(Tag, u64)> = Vec::with_capacity(resolved.len());
    for id in resolved {
        let tag = tags
            .iter()
            .find(|tag| tag.id == id)
            .ok_or_else(|| anyhow::anyhow!("tag not found: {id}"))?
            .clone();
        let affected_tasks = count_tasks_with_tag(db, id)?;
        targets.push((tag, affected_tasks));
    }

    let mut values = Vec::with_capacity(targets.len());
    for (tag, affected_tasks) in targets {
        if !args.dry_run {
            delete_tag(db, tag.id)?;
        }
        let mut value = json!({
            "deleted": !args.dry_run,
            "id": tag.id,
            "name": tag.name,
            "affected_tasks": affected_tasks,
        });
        if args.dry_run {
            if let Some(map) = value.as_object_mut() {
                map.insert("dry_run".into(), json!(true));
            }
        }
        values.push(value);
    }

    match globals.effective_format(None) {
        ListFormat::Plain => {
            for value in &values {
                let id = value["id"].as_str().unwrap_or_default();
                let name = value["name"].as_str().unwrap_or_default();
                let affected = value["affected_tasks"].as_u64().unwrap_or(0);
                if args.dry_run {
                    println!("would delete tag {name} ({id}) affecting {affected} task(s)");
                } else {
                    println!("deleted tag {name} ({id}) affecting {affected} task(s)");
                }
            }
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = values
                .iter()
                .map(|value| {
                    vec![
                        value["deleted"].to_string(),
                        if args.dry_run { "true" } else { "false" }.to_owned(),
                        value["id"].as_str().unwrap_or_default().to_owned(),
                        value["name"].as_str().unwrap_or_default().to_owned(),
                        value["affected_tasks"].to_string(),
                    ]
                })
                .collect();
            emit_csv_rows(
                &["deleted", "dry_run", "id", "name", "affected_tasks"],
                &rows,
            );
        }
        ListFormat::Json => {
            if values.len() == 1 {
                emit_json(&values[0], globals)?;
            } else {
                emit_json(&values, globals)?;
            }
        }
        ListFormat::Ndjson => emit_ndjson(&values, globals)?,
    }

    Ok(())
}

fn tag_value(tag: &Tag, task_count: u64, globals: &Globals) -> Value {
    let mut map = Map::new();
    map.insert("id".into(), json!(tag.id));
    map.insert("name".into(), json!(tag.name));
    map.insert("task_count".into(), json!(task_count));
    if !globals.is_compact() {
        map.insert("created_at".into(), json!(tag.created_at));
        map.insert("updated_at".into(), json!(tag.updated_at));
    }
    Value::Object(map)
}

fn print_plain(items: &[Value], globals: &Globals) {
    if items.is_empty() {
        println!("(no tags)");
        return;
    }

    println!("{:<36}  {:<30}  TASKS", "ID", "NAME");
    println!("{}", "-".repeat(74));
    for item in items {
        let id = item["id"].as_str().unwrap_or_default();
        let name = item["name"].as_str().unwrap_or_default();
        let task_count = item["task_count"].as_u64().unwrap_or(0);
        println!(
            "{:<36}  {:<30}  {}",
            id,
            truncate_text(name, 30, globals.no_truncate),
            task_count
        );
    }
}

fn print_csv(items: &[Value]) {
    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|item| {
            vec![
                item["id"].as_str().unwrap_or_default().to_owned(),
                item["name"].as_str().unwrap_or_default().to_owned(),
                item["task_count"].as_u64().unwrap_or(0).to_string(),
            ]
        })
        .collect();
    emit_csv_rows(&["id", "name", "task_count"], &rows);
}
