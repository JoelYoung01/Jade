use jade_core::{reindex_all, reindex_root, Db, ReindexStats};

use crate::output::{emit_csv_rows, project_value, Globals, ListFormat};
use crate::wiki::helpers::{emit_value, resolve_root_id};
use crate::wiki::ReindexArgs;

pub fn run(db: &Db, args: ReindexArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let stats = match &args.root {
        Some(input) => {
            let root_id = resolve_root_id(db, input)?;
            reindex_root(db, root_id)?
        }
        None => reindex_all(db)?,
    };

    match format {
        ListFormat::Json => {
            let value = serde_json::to_value(&stats)?;
            emit_value(&value, globals.pretty, globals)?;
        }
        ListFormat::Ndjson => {
            let value = serde_json::to_value(&stats)?;
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
        }
        ListFormat::Csv => emit_issues_csv(&stats),
        ListFormat::Plain => print_stats_plain(&stats),
    }
    Ok(())
}

fn print_stats_plain(stats: &ReindexStats) {
    println!("scanned: {}", stats.scanned);
    println!("upserted: {}", stats.upserted);
    println!("missing: {}", stats.missing);
    println!("issues: {}", stats.issues.len());
    for issue in &stats.issues {
        let repair = issue
            .repair_label
            .as_deref()
            .map_or_else(String::new, |label| format!(" [{label}]"));
        let severity = if issue.repairable {
            "repairable"
        } else {
            "unrepairable"
        };
        let location = match (issue.line, issue.column) {
            (Some(line), Some(column)) => format!(" (line {line}, col {column})"),
            (Some(line), None) => format!(" (line {line})"),
            _ => String::new(),
        };
        println!(
            "  issue ({severity}): {}: {}{}{}",
            issue.rel_path, issue.message, location, repair
        );
    }
}

fn emit_issues_csv(stats: &ReindexStats) {
    let rows: Vec<Vec<String>> = stats
        .issues
        .iter()
        .map(|issue| {
            let kind = serde_json::to_value(&issue.kind)
                .ok()
                .and_then(|value| value.as_str().map(str::to_owned))
                .unwrap_or_default();
            vec![
                issue.root_id.to_string(),
                issue.rel_path.clone(),
                issue.absolute_path.clone(),
                kind,
                issue.field.clone().unwrap_or_default(),
                issue.message.clone(),
                issue
                    .line
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                issue
                    .column
                    .map(|value| value.to_string())
                    .unwrap_or_default(),
                issue.repairable.to_string(),
                issue.repair_label.clone().unwrap_or_default(),
            ]
        })
        .collect();
    emit_csv_rows(
        &[
            "root_id",
            "rel_path",
            "absolute_path",
            "kind",
            "field",
            "message",
            "line",
            "column",
            "repairable",
            "repair_label",
        ],
        &rows,
    );
}
