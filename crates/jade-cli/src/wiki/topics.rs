use std::collections::HashMap;

use jade_core::{list_wiki_pages, Db};
use serde_json::{json, Value};

use crate::output::{emit_csv_rows, truncate_text, Globals, ListFormat};
use crate::wiki::helpers::{
    emit_count, emit_values, page_range, print_pagination_hint, resolve_root_id,
};
use crate::wiki::TopicsArgs;

pub fn run(db: &Db, args: TopicsArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let root_id = match &args.root {
        Some(input) => Some(resolve_root_id(db, input)?),
        None => None,
    };
    let pages = list_wiki_pages(db, root_id)?;
    let mut counts: HashMap<String, u64> = HashMap::new();
    for page in &pages {
        for tag in &page.tags_cache {
            let name = tag.trim();
            if name.is_empty() {
                continue;
            }
            *counts.entry(name.to_owned()).or_insert(0) += 1;
        }
    }
    let mut topics: Vec<(String, u64)> = counts.into_iter().collect();
    topics.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });

    let total = topics.len();
    if args.count {
        return emit_count(total, format, globals);
    }
    let (start, end) = page_range(total, args.offset, args.limit);
    let selected = &topics[start..end];

    match format {
        ListFormat::Json | ListFormat::Ndjson => {
            let values: Vec<Value> = selected
                .iter()
                .map(|(name, count)| json!({ "name": name, "count": count }))
                .collect();
            emit_values(&values, format, globals)?;
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = selected
                .iter()
                .map(|(name, count)| vec![name.clone(), count.to_string()])
                .collect();
            emit_csv_rows(&["name", "count"], &rows);
        }
        ListFormat::Plain => {
            if selected.is_empty() {
                println!("(no wiki topics)");
                return Ok(());
            }
            println!("{:<40}  COUNT", "NAME");
            println!("{}", "-".repeat(48));
            for (name, count) in selected {
                println!(
                    "{:<40}  {}",
                    truncate_text(name, 40, globals.no_truncate),
                    count
                );
            }
        }
    }
    print_pagination_hint(total, args.offset, selected.len(), format);
    Ok(())
}
