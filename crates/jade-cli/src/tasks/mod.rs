mod add;
mod delete;
mod get;
mod history;
mod list;
mod update;

use clap::{Args, Subcommand};
use jade_core::Task;
use serde_json::Value;

use crate::db::open_cli_db;
use crate::output::{emit_csv_rows, emit_json_value, project_value, task_to_value, ListFormat};

#[derive(Debug, Subcommand)]
pub enum TasksCommand {
    /// List tasks ordered by due date (filter, sort, paginate)
    List(ListArgs),
    /// Show a single task in full (UUID or unique short id prefix)
    Get(GetArgs),
    /// Create a new task
    Add(AddArgs),
    /// Partially update one or more existing tasks
    Update(UpdateArgs),
    /// Soft-delete one or more tasks
    Delete(DeleteArgs),
    /// Show the task event log (newest first, or oldest first with --after-seq)
    History(HistoryArgs),
    /// Print the highest task event sequence number (polling cursor)
    LatestSeq,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Output format: plain, csv, json, or ndjson (overrides global --format)
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,

    /// Filter by status: inactive, active, or complete (repeatable, comma-separated)
    #[arg(long, value_delimiter = ',')]
    pub status: Vec<String>,

    /// Filter to tasks having any of these tags (repeatable, case-insensitive exact match)
    #[arg(long = "tag")]
    pub tags: Vec<String>,

    /// Text query: OR terms separated by `|`, case-insensitive substring over title, description, tags
    #[arg(long)]
    pub query: Option<String>,

    /// Due window: today, this-week, overdue, or upcoming
    #[arg(long)]
    pub due: Option<String>,

    /// Only tasks due before this date/time (same values as --due, e.g. 2026-07-22 or RFC3339)
    #[arg(long = "due-before")]
    pub due_before: Option<String>,

    /// Only tasks due after this date/time (same values as --due, e.g. 2026-07-22 or RFC3339)
    #[arg(long = "due-after")]
    pub due_after: Option<String>,

    /// Sort by: due (default), status, title, updated, or created
    #[arg(long, default_value = "due")]
    pub sort: String,

    /// Reverse the sort order
    #[arg(long)]
    pub desc: bool,

    /// Maximum number of tasks to return
    #[arg(long)]
    pub limit: Option<usize>,

    /// Number of tasks to skip (default 0)
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Print only the number of matching tasks
    #[arg(long)]
    pub count: bool,

    /// Print only task UUIDs (one per line in plain/csv, JSON array in json)
    #[arg(long = "ids-only")]
    pub ids_only: bool,

    /// Show full description lines under each row
    #[arg(long)]
    pub long: bool,
}

#[derive(Debug, Args)]
pub struct GetArgs {
    /// Task id (full UUID or unique short hex prefix)
    #[arg(long)]
    pub id: String,
}

#[derive(Debug, Args)]
pub struct AddArgs {
    /// Task title
    pub title: String,

    /// Optional description
    #[arg(long, short = 'd', conflicts_with = "stdin")]
    pub description: Option<String>,

    /// Read description from stdin
    #[arg(long, conflicts_with = "description")]
    pub stdin: bool,

    /// Due date: today, tomorrow, next-monday, first-monday-next-month, RFC3339, YYYY-MM-DDTHH:MM, or YYYY-MM-DD
    #[arg(long)]
    pub due: Option<String>,

    /// Tag name (repeatable)
    #[arg(long = "tag", short = 't')]
    pub tags: Vec<String>,

    /// 5-field POSIX cron schedule (e.g. "0 9 * * 1-5")
    #[arg(long = "repeat")]
    pub repeat: Option<String>,
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Task id (UUID or unique short hex prefix). Repeat or comma-separate to update multiple tasks
    #[arg(long, required = true, value_delimiter = ',')]
    pub id: Vec<String>,

    /// New title
    #[arg(long)]
    pub title: Option<String>,

    /// New description (empty string clears it)
    #[arg(long, short = 'd', conflicts_with = "stdin")]
    pub description: Option<String>,

    /// Read new description from stdin (empty/whitespace clears it)
    #[arg(long, conflicts_with = "description")]
    pub stdin: bool,

    /// New status: inactive, active, or complete
    #[arg(long)]
    pub status: Option<String>,

    /// New due: today, tomorrow, next-monday, first-monday-next-month, RFC3339, YYYY-MM-DDTHH:MM, or YYYY-MM-DD
    #[arg(long)]
    pub due: Option<String>,

    /// Tag name (repeatable; replaces all existing tags)
    #[arg(
        long = "tag",
        short = 't',
        conflicts_with_all = ["clear_tags", "add_tags", "remove_tags"]
    )]
    pub tags: Vec<String>,

    /// Remove all tags from the task
    #[arg(
        long,
        conflicts_with_all = ["tags", "add_tags", "remove_tags"]
    )]
    pub clear_tags: bool,

    /// Add a tag (repeatable, case-insensitive dedupe; may combine with --remove-tag)
    #[arg(long = "add-tag", conflicts_with_all = ["tags", "clear_tags"])]
    pub add_tags: Vec<String>,

    /// Remove a tag by name (repeatable, case-insensitive; may combine with --add-tag)
    #[arg(long = "remove-tag", conflicts_with_all = ["tags", "clear_tags"])]
    pub remove_tags: Vec<String>,

    /// 5-field POSIX cron schedule, or `none` to clear
    #[arg(long = "repeat")]
    pub repeat: Option<String>,

    /// Validate flags and preview intended changes without modifying the database
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct DeleteArgs {
    /// Task id (UUID or unique short hex prefix). Repeat or comma-separate to delete multiple tasks
    #[arg(long, required = true, value_delimiter = ',')]
    pub id: Vec<String>,

    /// Validate ids and show what would be deleted without deleting
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct HistoryArgs {
    /// Filter to a single task id (UUID or unique short hex prefix)
    #[arg(long)]
    pub id: Option<String>,

    /// Max events to return (newest first)
    #[arg(long, default_value_t = 50)]
    pub limit: u32,

    /// Number of events to skip (default 0)
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Filter by event type: created, updated, deleted (repeatable, comma-separated)
    #[arg(long = "type", value_delimiter = ',')]
    pub event_types: Vec<String>,

    /// Return events with seq > N (oldest first; polling cursor)
    #[arg(long = "after-seq")]
    pub after_seq: Option<i64>,

    /// Filter by exact origin match
    #[arg(long)]
    pub origin: Option<String>,

    /// Emit full event payloads including the task snapshot
    #[arg(long)]
    pub full: bool,

    /// Print only the highest event sequence number
    #[arg(long = "latest-seq")]
    pub latest_seq: bool,

    /// Output format: plain, csv, json, or ndjson (overrides global --format)
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

pub use crate::output::Globals;

/// Task CSV headers used by list/get/add/update.
pub(crate) const TASK_CSV_HEADERS: [&str; 7] = [
    "id",
    "status",
    "due_at",
    "title",
    "description",
    "repeat_cron",
    "tags",
];

pub(crate) fn task_csv_row(task: &Task) -> Vec<String> {
    let tags = task
        .tags
        .iter()
        .map(|tag| tag.name.as_str())
        .collect::<Vec<_>>()
        .join(";");
    vec![
        task.id.to_string(),
        task.status.as_str().to_owned(),
        task.due_at.to_rfc3339(),
        task.title.clone(),
        task.description.clone().unwrap_or_default(),
        task.repeat_cron.clone().unwrap_or_default(),
        tags,
    ]
}

pub(crate) fn project_if_fields(value: Value, globals: &Globals) -> Value {
    if let Some(fields) = &globals.fields {
        project_value(value, fields)
    } else {
        value
    }
}

pub(crate) fn print_task_fields(task: &Task) {
    let tags = task
        .tags
        .iter()
        .map(|tag| tag.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    println!("ID:          {}", task.id);
    println!("Title:       {}", task.title);
    println!("Status:      {}", task.status.as_str());
    println!("Due:         {}", task.due_at.to_rfc3339());
    println!(
        "Repeat:      {}",
        task.repeat_cron.as_deref().unwrap_or("-")
    );
    println!("Tags:        {}", if tags.is_empty() { "-" } else { &tags });
    println!("Created:     {}", task.created_at.to_rfc3339());
    println!("Updated:     {}", task.updated_at.to_rfc3339());
    match &task.description {
        Some(description) => println!("Description: {description}"),
        None => println!("Description: -"),
    }
}

pub(crate) fn emit_task(task: &Task, globals: &Globals, format: ListFormat) -> anyhow::Result<()> {
    match format {
        ListFormat::Plain => {
            print_task_fields(task);
            Ok(())
        }
        ListFormat::Csv => {
            emit_csv_rows(&TASK_CSV_HEADERS, &[task_csv_row(task)]);
            Ok(())
        }
        ListFormat::Json => {
            let value = project_if_fields(task_to_value(task, globals.view), globals);
            emit_json_value(&value, globals.pretty)
        }
        ListFormat::Ndjson => {
            let value = project_if_fields(task_to_value(task, globals.view), globals);
            println!("{}", serde_json::to_string(&value)?);
            Ok(())
        }
    }
}

pub fn run(command: TasksCommand, globals: &Globals) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    match command {
        TasksCommand::List(args) => list::run(&db, args, globals),
        TasksCommand::Get(args) => get::run(&db, args, globals),
        TasksCommand::Add(args) => add::run(&db, args, globals),
        TasksCommand::Update(args) => update::run(&db, args, globals),
        TasksCommand::Delete(args) => delete::run(&db, args, globals),
        TasksCommand::History(args) => history::run(&db, args, globals),
        TasksCommand::LatestSeq => history::run_latest_seq(&db, globals),
    }
}
