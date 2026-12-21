use jade_core::{list_wiki_pages, Db};

use crate::output::{emit_csv_rows, truncate_text, Globals, ListFormat};
use crate::wiki::helpers::{
    absolute_path_for, emit_count, emit_ids, emit_values, normalized_tag_filters,
    page_matches_tags, page_range, print_pagination_hint, resolve_root_id, root_paths_map,
    sort_pages, wiki_page_to_value,
};
use crate::wiki::ListArgs;

pub fn run(db: &Db, args: ListArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let root_id = match &args.root {
        Some(input) => Some(resolve_root_id(db, input)?),
        None => None,
    };
    let mut pages = list_wiki_pages(db, root_id)?;
    let filters = normalized_tag_filters(&args.tags);
    if !filters.is_empty() {
        pages.retain(|page| page_matches_tags(page, &filters));
    }
    sort_pages(&mut pages, args.sort, args.desc);

    let total = pages.len();
    if args.count {
        return emit_count(total, format, globals);
    }

    let (start, end) = page_range(total, args.offset, args.limit);
    let selected = &pages[start..end];
    let roots = root_paths_map(db)?;
    let absolute_paths: Vec<String> = selected
        .iter()
        .map(|page| absolute_path_for(page, &roots))
        .collect();

    if args.ids_only {
        let ids: Vec<String> = selected.iter().map(|page| page.id.to_string()).collect();
        emit_ids(&ids, format, globals)?;
        print_pagination_hint(total, args.offset, selected.len(), format);
        return Ok(());
    }

    match format {
        ListFormat::Json | ListFormat::Ndjson => {
            let values: Vec<_> = selected
                .iter()
                .zip(absolute_paths.iter())
                .map(|(page, abs)| wiki_page_to_value(page, abs, globals.view))
                .collect();
            emit_values(&values, format, globals)?;
        }
        ListFormat::Csv => {
            let mut headers = vec!["id", "root_id", "title", "rel_path", "tags"];
            if args.abs_path {
                headers.push("absolute_path");
            }
            let rows: Vec<Vec<String>> = selected
                .iter()
                .zip(absolute_paths.iter())
                .map(|(page, abs)| {
                    let mut row = vec![
                        page.id.to_string(),
                        page.root_id.to_string(),
                        page.title_cache.clone().unwrap_or_default(),
                        page.rel_path.clone(),
                        page.tags_cache.join(";"),
                    ];
                    if args.abs_path {
                        row.push(abs.clone());
                    }
                    row
                })
                .collect();
            emit_csv_rows(&headers, &rows);
        }
        ListFormat::Plain => {
            if selected.is_empty() {
                println!("(no wiki pages)");
                return Ok(());
            }
            let path_header = if args.abs_path {
                "ABSOLUTE_PATH"
            } else {
                "REL_PATH"
            };
            println!(
                "{:<36}  {:<40}  {:<20}  {}",
                "ID", "TITLE", "TAGS", path_header
            );
            println!("{}", "-".repeat(72));
            for (page, abs) in selected.iter().zip(absolute_paths.iter()) {
                let title = page
                    .title_cache
                    .as_deref()
                    .unwrap_or(page.rel_path.as_str());
                let tags = page.tags_cache.join(", ");
                let path = if args.abs_path {
                    abs.as_str()
                } else {
                    page.rel_path.as_str()
                };
                println!(
                    "{:<36}  {:<40}  {:<20}  {}",
                    page.id,
                    truncate_text(title, 40, globals.no_truncate),
                    tags,
                    path
                );
            }
        }
    }
    print_pagination_hint(total, args.offset, selected.len(), format);
    Ok(())
}
