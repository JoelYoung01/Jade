use jade_core::{
    add_wiki_root_with_stats, list_wiki_roots, remove_wiki_root, AddWikiRootInput, Db,
    ReindexStats, WikiRoot,
};
use serde_json::{json, Map, Value};

use crate::output::{
    emit_csv_rows, emit_json_value, project_value, truncate_text, Globals, JsonView, ListFormat,
};
use crate::wiki::helpers::{emit_count, emit_ids, emit_values, print_pagination_hint};
use crate::wiki::{RootsAddArgs, RootsArgs, RootsCommand, RootsRemoveArgs};

pub fn run(db: &Db, args: RootsArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    match args.command {
        None => list_roots(db, args, format, globals),
        Some(RootsCommand::Add(add)) => add_root(db, add, format, globals),
        Some(RootsCommand::Remove(remove)) => remove_root(db, remove, format, globals),
    }
}

fn list_roots(
    db: &Db,
    args: RootsArgs,
    format: ListFormat,
    globals: &Globals,
) -> anyhow::Result<()> {
    let roots = list_wiki_roots(db)?;
    if args.count {
        return emit_count(roots.len(), format, globals);
    }
    let total = roots.len();
    let (start, end) = crate::wiki::helpers::page_range(total, args.offset, args.limit);
    let page = &roots[start..end];
    if args.ids_only {
        let ids: Vec<String> = page.iter().map(|root| root.id.to_string()).collect();
        emit_ids(&ids, format, globals)?;
        print_pagination_hint(total, args.offset, page.len(), format);
        return Ok(());
    }
    match format {
        ListFormat::Json | ListFormat::Ndjson => {
            let values: Vec<Value> = page
                .iter()
                .map(|root| root_to_value(root, globals.view))
                .collect();
            emit_values(&values, format, globals)?;
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = page
                .iter()
                .map(|root| {
                    vec![
                        root.id.to_string(),
                        root.label.clone(),
                        root.path.clone(),
                        root.enabled.to_string(),
                    ]
                })
                .collect();
            emit_csv_rows(&["id", "label", "path", "enabled"], &rows);
        }
        ListFormat::Plain => {
            if page.is_empty() {
                println!("(no wiki roots)");
                return Ok(());
            }
            println!("{:<36}  {:<24}  PATH", "ID", "LABEL");
            println!("{}", "-".repeat(72));
            for root in page {
                println!(
                    "{:<36}  {:<24}  {}",
                    root.id,
                    truncate_text(&root.label, 24, globals.no_truncate),
                    root.path
                );
            }
        }
    }
    print_pagination_hint(total, args.offset, page.len(), format);
    Ok(())
}

fn add_root(
    db: &Db,
    args: RootsAddArgs,
    format: ListFormat,
    globals: &Globals,
) -> anyhow::Result<()> {
    let (root, stats) = add_wiki_root_with_stats(
        db,
        AddWikiRootInput {
            path: args.path.to_string_lossy().into_owned(),
            label: args.label,
        },
    )?;
    if matches!(format, ListFormat::Json | ListFormat::Ndjson) {
        let value = json!({
            "root": root_to_value(&root, globals.view),
            "reindex": stats,
        });
        let projected = globals
            .fields
            .as_ref()
            .map_or(value.clone(), |fields| project_value(value, fields));
        if format == ListFormat::Ndjson {
            println!("{}", serde_json::to_string(&projected)?);
        } else {
            emit_json_value(&projected, globals.pretty)?;
        }
        return Ok(());
    }
    println!("added wiki root {}  {}  {}", root.id, root.label, root.path);
    print_reindex_stats_plain(&stats);
    Ok(())
}

fn remove_root(
    db: &Db,
    args: RootsRemoveArgs,
    format: ListFormat,
    globals: &Globals,
) -> anyhow::Result<()> {
    let id = crate::wiki::helpers::resolve_root_id(db, &args.id)?;
    remove_wiki_root(db, id)?;
    if matches!(format, ListFormat::Json | ListFormat::Ndjson) {
        let value = json!({
            "deleted": true,
            "id": id.to_string(),
        });
        let projected = globals
            .fields
            .as_ref()
            .map_or(value.clone(), |fields| project_value(value, fields));
        if format == ListFormat::Ndjson {
            println!("{}", serde_json::to_string(&projected)?);
        } else {
            emit_json_value(&projected, globals.pretty)?;
        }
    } else {
        println!("removed wiki root {id}");
    }
    Ok(())
}

fn root_to_value(root: &WikiRoot, view: JsonView) -> Value {
    match view {
        JsonView::Full => serde_json::to_value(root).unwrap_or(Value::Null),
        JsonView::Compact => {
            let mut map = Map::new();
            map.insert("id".into(), json!(root.id));
            map.insert("label".into(), json!(root.label));
            map.insert("path".into(), json!(root.path));
            map.insert("enabled".into(), json!(root.enabled));
            Value::Object(map)
        }
    }
}

/// Print reindex stats (used by `wiki roots add` and `wiki reindex`).
pub fn print_reindex_stats_plain(stats: &ReindexStats) {
    println!(
        "reindex: scanned {}, upserted {}, missing {}, issues {}",
        stats.scanned,
        stats.upserted,
        stats.missing,
        stats.issues.len()
    );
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
        println!(
            "  issue ({severity}): {}: {}{}",
            issue.rel_path, issue.message, repair
        );
    }
}
