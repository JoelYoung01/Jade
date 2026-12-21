use jade_core::{search_wiki_pages, Db, WikiSearchHit};

use crate::output::{emit_csv_rows, Globals, ListFormat};
use crate::wiki::helpers::{
    absolute_path_for, compare_pages, emit_count, emit_ids, emit_values, normalized_tag_filters,
    page_matches_tags, page_range, print_pagination_hint, resolve_root_id, root_paths_map,
    wiki_hit_to_value,
};
use crate::wiki::{PageSort, SearchArgs, SearchSort};

pub fn run(db: &Db, args: SearchArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let root_id = match &args.root {
        Some(input) => Some(resolve_root_id(db, input)?),
        None => None,
    };
    let filters = normalized_tag_filters(&args.tags);
    let mut hits = search_wiki_pages(db, &args.query)?;
    if let Some(root_id) = root_id {
        hits.retain(|hit| hit.page.root_id == root_id);
    }
    if !filters.is_empty() {
        hits.retain(|hit| page_matches_tags(&hit.page, &filters));
    }
    sort_hits(&mut hits, args.sort, args.desc);

    let total = hits.len();
    if args.count {
        return emit_count(total, format, globals);
    }

    let (start, end) = page_range(total, args.offset, Some(args.limit));
    let selected = &hits[start..end];
    let roots = root_paths_map(db)?;
    let absolute_paths: Vec<String> = selected
        .iter()
        .map(|hit| absolute_path_for(&hit.page, &roots))
        .collect();

    if args.ids_only {
        let ids: Vec<String> = selected.iter().map(|hit| hit.page.id.to_string()).collect();
        emit_ids(&ids, format, globals)?;
        print_pagination_hint(total, args.offset, selected.len(), format);
        return Ok(());
    }

    match format {
        ListFormat::Json | ListFormat::Ndjson => {
            let values: Vec<_> = selected
                .iter()
                .zip(absolute_paths.iter())
                .map(|(hit, abs)| wiki_hit_to_value(hit, abs, globals.view))
                .collect();
            emit_values(&values, format, globals)?;
        }
        ListFormat::Csv => {
            let mut headers = vec!["score", "kind", "title", "rel_path", "reason", "snippet"];
            if args.abs_path {
                headers.push("absolute_path");
            }
            let rows: Vec<Vec<String>> = selected
                .iter()
                .zip(absolute_paths.iter())
                .map(|(hit, abs)| {
                    let title = hit
                        .page
                        .title_cache
                        .as_deref()
                        .unwrap_or(hit.page.rel_path.as_str());
                    let snippet = hit.snippet.as_ref().map_or_else(String::new, |s| {
                        format!("{}{}{}", s.before, s.matched, s.after)
                    });
                    let mut row = vec![
                        hit.score.to_string(),
                        hit.kind.as_str().to_owned(),
                        title.to_owned(),
                        hit.page.rel_path.clone(),
                        hit.reason.clone(),
                        snippet,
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
                println!("(no matches)");
                return Ok(());
            }
            for (hit, abs) in selected.iter().zip(absolute_paths.iter()) {
                let title = hit
                    .page
                    .title_cache
                    .as_deref()
                    .unwrap_or(hit.page.rel_path.as_str());
                println!("{title}");
                println!("  id: {}", hit.page.id);
                let path = if args.abs_path {
                    abs.as_str()
                } else {
                    hit.page.rel_path.as_str()
                };
                println!("  {}  ·  {}", hit.reason, path);
                if let Some(snippet) = &hit.snippet {
                    println!(
                        "  …{}[{}]{}…",
                        trim_edges(&snippet.before),
                        snippet.matched,
                        trim_edges(&snippet.after)
                    );
                }
                println!();
            }
        }
    }
    print_pagination_hint(total, args.offset, selected.len(), format);
    Ok(())
}

fn sort_hits(hits: &mut [WikiSearchHit], sort: SearchSort, desc: bool) {
    let descending = desc || matches!(sort, SearchSort::Score);
    hits.sort_by(|a, b| {
        let ordering = match sort {
            SearchSort::Score => a
                .score
                .cmp(&b.score)
                .then_with(|| compare_pages(&a.page, &b.page, PageSort::Mtime)),
            SearchSort::Date => compare_pages(&a.page, &b.page, PageSort::Date),
            SearchSort::Title => compare_pages(&a.page, &b.page, PageSort::Title),
            SearchSort::Path => compare_pages(&a.page, &b.page, PageSort::Path),
            SearchSort::Mtime => compare_pages(&a.page, &b.page, PageSort::Mtime),
        };
        if descending {
            ordering.reverse()
        } else {
            ordering
        }
    });
}

fn trim_edges(value: &str) -> &str {
    value.trim_matches('…').trim()
}
