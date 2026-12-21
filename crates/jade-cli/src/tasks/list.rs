use anyhow::{anyhow, bail};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, TimeZone, Utc};
use jade_core::{get_settings, list_tasks, Db, Task, TaskStatus};
use serde_json::json;

use crate::due::parse_due_for_create_with_eod;
use crate::output::{
    emit_csv_rows, emit_json, emit_json_value, emit_ndjson, task_to_value, truncate_text, Globals,
    ListFormat,
};
use crate::tasks::{task_csv_row, ListArgs, TASK_CSV_HEADERS};

pub fn run(db: &Db, args: ListArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let settings = get_settings(db)?;
    let filters = Filters::from_args(&args, settings.end_of_day)?;
    let sort_key = SortKey::parse(&args.sort)?;

    let all_tasks = list_tasks(db)?;
    let mut tasks: Vec<Task> = all_tasks
        .into_iter()
        .filter(|task| filters.matches(task))
        .collect();
    sort_tasks(&mut tasks, sort_key, args.desc);

    let total = tasks.len();
    if args.count {
        match format {
            ListFormat::Plain | ListFormat::Csv => println!("{total}"),
            ListFormat::Json => emit_json_value(&json!({ "count": total }), globals.pretty)?,
            ListFormat::Ndjson => {
                println!("{}", serde_json::to_string(&json!({ "count": total }))?);
            }
        }
        return Ok(());
    }

    let start = args.offset.min(total);
    let end = match args.limit {
        Some(limit) => start.saturating_add(limit).min(total),
        None => total,
    };
    let page = &tasks[start..end];
    let truncated = total > 0 && (start > 0 || end < total);
    let hint = hint_text(start, end, total);

    if args.ids_only {
        match format {
            ListFormat::Plain | ListFormat::Csv => {
                for task in page {
                    println!("{}", task.id);
                }
            }
            ListFormat::Json => {
                let ids: Vec<String> = page.iter().map(|task| task.id.to_string()).collect();
                emit_json_value(&json!(ids), globals.pretty)?;
            }
            ListFormat::Ndjson => {
                for task in page {
                    println!("{}", serde_json::to_string(&task.id.to_string())?);
                }
            }
        }
        if truncated {
            emit_hint(format, &hint);
        }
        return Ok(());
    }

    match format {
        ListFormat::Plain => {
            print_tasks_plain(page, args.long, globals.no_truncate);
            if truncated {
                println!("{hint}");
            }
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = page.iter().map(task_csv_row).collect();
            emit_csv_rows(&TASK_CSV_HEADERS, &rows);
        }
        ListFormat::Json => {
            let values: Vec<serde_json::Value> = page
                .iter()
                .map(|task| task_to_value(task, globals.view))
                .collect();
            emit_json(&values, globals)?;
            if truncated {
                eprintln!("{hint}");
            }
        }
        ListFormat::Ndjson => {
            let values: Vec<serde_json::Value> = page
                .iter()
                .map(|task| task_to_value(task, globals.view))
                .collect();
            emit_ndjson(&values, globals)?;
            if truncated {
                eprintln!("{hint}");
            }
        }
    }
    Ok(())
}

fn emit_hint(format: ListFormat, hint: &str) {
    match format {
        ListFormat::Plain => println!("{hint}"),
        ListFormat::Json | ListFormat::Ndjson => eprintln!("{hint}"),
        // Keep CSV machine-readable on stdout.
        ListFormat::Csv => {}
    }
}

fn hint_text(start: usize, end: usize, total: usize) -> String {
    let shown = end.saturating_sub(start);
    if shown == 0 {
        format!("showing 0 of {total}; pass --limit/--offset")
    } else {
        format!(
            "showing {}-{} of {total}; pass --limit/--offset",
            start + 1,
            end
        )
    }
}

struct Filters {
    statuses: Vec<TaskStatus>,
    tags: Vec<String>,
    query_terms: Vec<String>,
    due: Option<DueFilter>,
    due_before: Option<DateTime<Utc>>,
    due_after: Option<DateTime<Utc>>,
}

impl Filters {
    fn from_args(args: &ListArgs, end_of_day: jade_core::EndOfDay) -> anyhow::Result<Self> {
        let mut statuses = Vec::new();
        for raw in &args.status {
            let normalized = raw.trim().to_ascii_lowercase();
            if normalized.is_empty() {
                continue;
            }
            let status = TaskStatus::parse(&normalized).map_err(|e| anyhow!("{e}"))?;
            if !statuses.contains(&status) {
                statuses.push(status);
            }
        }

        let tags: Vec<String> = args
            .tags
            .iter()
            .map(|tag| tag.trim().to_owned())
            .filter(|tag| !tag.is_empty())
            .collect();

        let query_terms: Vec<String> = args
            .query
            .as_deref()
            .unwrap_or("")
            .split('|')
            .map(|term| term.trim().to_lowercase())
            .filter(|term| !term.is_empty())
            .collect();

        let due = args.due.as_deref().map(DueFilter::parse).transpose()?;
        let due_before = args
            .due_before
            .as_deref()
            .map(|value| parse_due_for_create_with_eod(value, end_of_day))
            .transpose()?;
        let due_after = args
            .due_after
            .as_deref()
            .map(|value| parse_due_for_create_with_eod(value, end_of_day))
            .transpose()?;

        Ok(Self {
            statuses,
            tags,
            query_terms,
            due,
            due_before,
            due_after,
        })
    }

    fn matches(&self, task: &Task) -> bool {
        if !self.statuses.is_empty() && !self.statuses.contains(&task.status) {
            return false;
        }

        if !self.tags.is_empty()
            && !task.tags.iter().any(|tag| {
                self.tags
                    .iter()
                    .any(|wanted| tag.name.eq_ignore_ascii_case(wanted))
            })
        {
            return false;
        }

        if !self.query_terms.is_empty() {
            let mut haystack = String::new();
            haystack.push_str(&task.title);
            haystack.push(' ');
            if let Some(description) = &task.description {
                haystack.push_str(description);
            }
            for tag in &task.tags {
                haystack.push(' ');
                haystack.push_str(&tag.name);
            }
            let haystack = haystack.to_lowercase();
            if !self
                .query_terms
                .iter()
                .any(|term| haystack.contains(term.as_str()))
            {
                return false;
            }
        }

        if let Some(due) = &self.due {
            if !due.matches(task) {
                return false;
            }
        }
        if let Some(cutoff) = self.due_before {
            if task.due_at >= cutoff {
                return false;
            }
        }
        if let Some(cutoff) = self.due_after {
            if task.due_at <= cutoff {
                return false;
            }
        }
        true
    }
}

enum DueFilter {
    /// Inclusive start, exclusive end.
    Range {
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    },
    Before(DateTime<Utc>),
    AtOrAfter(DateTime<Utc>),
}

impl DueFilter {
    fn parse(raw: &str) -> anyhow::Result<Self> {
        let normalized = raw.trim().to_ascii_lowercase().replace('_', "-");
        let now = Utc::now();
        let today = Local::now().date_naive();
        match normalized.as_str() {
            "today" => {
                let start = local_midnight(today)?;
                let end = local_midnight(today + Duration::days(1))?;
                Ok(Self::Range { start, end })
            }
            "this-week" | "week" => {
                let monday =
                    today - Duration::days(i64::from(today.weekday().num_days_from_monday()));
                let start = local_midnight(monday)?;
                let end = local_midnight(monday + Duration::days(7))?;
                Ok(Self::Range { start, end })
            }
            "overdue" => Ok(Self::Before(now)),
            "upcoming" => Ok(Self::AtOrAfter(now)),
            _ => bail!("invalid --due filter '{raw}'. Use today, this-week, overdue, or upcoming"),
        }
    }

    fn matches(&self, task: &Task) -> bool {
        match self {
            Self::Range { start, end } => task.due_at >= *start && task.due_at < *end,
            Self::Before(cutoff) => task.due_at < *cutoff,
            Self::AtOrAfter(cutoff) => task.due_at >= *cutoff,
        }
    }
}

fn local_midnight(date: NaiveDate) -> anyhow::Result<DateTime<Utc>> {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| anyhow!("invalid date: {date}"))?;
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|dt| dt.with_timezone(&Utc))
        .ok_or_else(|| anyhow!("could not resolve local midnight for {date}"))
}

#[derive(Debug, Clone, Copy)]
enum SortKey {
    Due,
    Status,
    Title,
    Updated,
    Created,
}

impl SortKey {
    fn parse(raw: &str) -> anyhow::Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "due" | "due_at" => Ok(Self::Due),
            "status" => Ok(Self::Status),
            "title" => Ok(Self::Title),
            "updated" | "updated_at" => Ok(Self::Updated),
            "created" | "created_at" => Ok(Self::Created),
            _ => bail!("invalid --sort key '{raw}'. Use due, status, title, updated, or created"),
        }
    }
}

fn status_rank(status: TaskStatus) -> u8 {
    match status {
        TaskStatus::Inactive => 0,
        TaskStatus::Active => 1,
        TaskStatus::Complete => 2,
    }
}

fn sort_tasks(tasks: &mut [Task], key: SortKey, desc: bool) {
    tasks.sort_by(|a, b| {
        let ordering = match key {
            SortKey::Due => a.due_at.cmp(&b.due_at).then_with(|| a.id.cmp(&b.id)),
            SortKey::Status => status_rank(a.status)
                .cmp(&status_rank(b.status))
                .then_with(|| a.due_at.cmp(&b.due_at))
                .then_with(|| a.id.cmp(&b.id)),
            SortKey::Title => a
                .title
                .to_lowercase()
                .cmp(&b.title.to_lowercase())
                .then_with(|| a.id.cmp(&b.id)),
            SortKey::Updated => a
                .updated_at
                .cmp(&b.updated_at)
                .then_with(|| a.id.cmp(&b.id)),
            SortKey::Created => a
                .created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id)),
        };
        if desc {
            ordering.reverse()
        } else {
            ordering
        }
    });
}

fn print_tasks_plain(tasks: &[Task], long: bool, no_truncate: bool) {
    if tasks.is_empty() {
        println!("(no tasks)");
        return;
    }

    let title_width = if no_truncate {
        tasks
            .iter()
            .map(|task| task.title.chars().count())
            .max()
            .unwrap_or(0)
            .max("TITLE".len())
    } else {
        40
    };
    let repeat_width = if no_truncate {
        tasks
            .iter()
            .filter_map(|task| task.repeat_cron.as_deref())
            .map(|cron| cron.chars().count())
            .max()
            .unwrap_or(1)
            .max("REPEAT".len())
    } else {
        14
    };

    let header = format!(
        "{:<8}  {:<10}  {:<20}  {:<width$}  {:<repeat_width$}  TAGS",
        "ID",
        "STATUS",
        "DUE",
        "TITLE",
        "REPEAT",
        width = title_width,
        repeat_width = repeat_width
    );
    println!("{header}");
    println!("{}", "-".repeat(header.chars().count()));

    for task in tasks {
        let short_id: String = task.id.to_string().chars().take(8).collect();
        let due = task.due_at.format("%Y-%m-%d %H:%M UTC").to_string();
        let title = truncate_text(&task.title, title_width, no_truncate);
        let repeat = task.repeat_cron.as_deref().map_or_else(
            || "-".to_owned(),
            |cron| truncate_text(cron, repeat_width, no_truncate),
        );
        let tags = task
            .tags
            .iter()
            .map(|tag| tag.name.as_str())
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{:<8}  {:<10}  {:<20}  {:<width$}  {:<repeat_width$}  {}",
            short_id,
            task.status.as_str(),
            due,
            title,
            repeat,
            tags,
            width = title_width,
            repeat_width = repeat_width
        );

        if let Some(description) = &task.description {
            if long {
                for line in description.lines() {
                    println!("        {line}");
                }
            } else {
                let preview = description.split_whitespace().collect::<Vec<_>>().join(" ");
                if !preview.is_empty() {
                    println!("        ↳ {}", truncate_text(&preview, 80, no_truncate));
                }
            }
        }
    }
}
