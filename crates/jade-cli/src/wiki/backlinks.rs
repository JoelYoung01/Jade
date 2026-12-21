use jade_core::{list_backlinks, Db, WikiBacklink};
use serde_json::{json, Map, Value};

use crate::output::{emit_csv_rows, truncate_text, Globals, JsonView, ListFormat};
use crate::wiki::helpers::{absolute_path_for, emit_values, resolve_page_id, root_paths_map};
use crate::wiki::BacklinksArgs;

pub fn run(db: &Db, args: BacklinksArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let page_id = resolve_page_id(db, &args.id)?;
    let backlinks = list_backlinks(db, page_id)?;
    let roots = root_paths_map(db)?;
    let entries: Vec<(String, Value)> = backlinks
        .iter()
        .map(|backlink| {
            let abs = absolute_path_for(&backlink.page, &roots);
            (abs.clone(), backlink_to_value(backlink, &abs, globals.view))
        })
        .collect();

    match format {
        ListFormat::Json | ListFormat::Ndjson => {
            let values: Vec<Value> = entries.into_iter().map(|(_, value)| value).collect();
            emit_values(&values, format, globals)?;
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = backlinks
                .iter()
                .zip(entries.iter())
                .map(|(backlink, (abs, _))| {
                    vec![
                        backlink.page.id.to_string(),
                        backlink
                            .page
                            .title_cache
                            .clone()
                            .unwrap_or_else(|| backlink.page.rel_path.clone()),
                        backlink.page.rel_path.clone(),
                        backlink.target_raw.clone(),
                        abs.clone(),
                    ]
                })
                .collect();
            emit_csv_rows(
                &["id", "title", "rel_path", "target_raw", "absolute_path"],
                &rows,
            );
        }
        ListFormat::Plain => {
            if backlinks.is_empty() {
                println!("(no backlinks)");
                return Ok(());
            }
            println!(
                "{:<36}  {:<32}  {:<28}  {:<20}  ABSOLUTE_PATH",
                "ID", "TITLE", "REL_PATH", "TARGET_RAW"
            );
            println!("{}", "-".repeat(72));
            for (backlink, (abs, _)) in backlinks.iter().zip(entries.iter()) {
                let title = backlink
                    .page
                    .title_cache
                    .as_deref()
                    .unwrap_or(backlink.page.rel_path.as_str());
                println!(
                    "{:<36}  {:<32}  {:<28}  {:<20}  {}",
                    backlink.page.id,
                    truncate_text(title, 32, globals.no_truncate),
                    backlink.page.rel_path,
                    truncate_text(&backlink.target_raw, 20, globals.no_truncate),
                    abs
                );
            }
        }
    }
    Ok(())
}

fn backlink_to_value(backlink: &WikiBacklink, absolute_path: &str, view: JsonView) -> Value {
    match view {
        JsonView::Full => {
            let mut value = serde_json::to_value(backlink).unwrap_or(Value::Null);
            if let Value::Object(map) = &mut value {
                map.insert("absolute_path".into(), json!(absolute_path));
                if let Some(Value::Object(page)) = map.get_mut("page") {
                    page.insert("absolute_path".into(), json!(absolute_path));
                }
            }
            value
        }
        JsonView::Compact => {
            let mut map = Map::new();
            map.insert("id".into(), json!(backlink.page.id));
            map.insert("root_id".into(), json!(backlink.page.root_id));
            map.insert(
                "title".into(),
                json!(backlink
                    .page
                    .title_cache
                    .clone()
                    .unwrap_or_else(|| backlink.page.rel_path.clone())),
            );
            map.insert("rel_path".into(), json!(backlink.page.rel_path));
            map.insert("target_raw".into(), json!(backlink.target_raw));
            map.insert("absolute_path".into(), json!(absolute_path));
            Value::Object(map)
        }
    }
}
