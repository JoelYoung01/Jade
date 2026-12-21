//! Shared helpers for the wiki CLI commands.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

use jade_core::{list_wiki_pages, list_wiki_roots, Db, WikiPage, WikiPageContent, WikiSearchHit};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::ids::resolve_id;
use crate::output::{emit_csv_rows, emit_json_value, project_value, Globals, JsonView, ListFormat};
use crate::wiki::PageSort;

/// Resolve a root id (full UUID or short prefix) against active wiki roots.
pub fn resolve_root_id(db: &Db, input: &str) -> anyhow::Result<Uuid> {
    let roots = list_wiki_roots(db)?;
    let items = roots.into_iter().map(|root| {
        let label = if root.label.trim().is_empty() {
            root.path
        } else {
            root.label
        };
        (root.id, label)
    });
    resolve_id(input, items, "wiki root")
}

/// Resolve a page id (full UUID or short prefix) against indexed wiki pages.
pub fn resolve_page_id(db: &Db, input: &str) -> anyhow::Result<Uuid> {
    let pages = list_wiki_pages(db, None)?;
    let items = pages.into_iter().map(|page| {
        let label = page
            .title_cache
            .clone()
            .unwrap_or_else(|| page.rel_path.clone());
        (page.id, label)
    });
    resolve_id(input, items, "wiki page")
}

/// Map of root id -> configured root filesystem path.
pub fn root_paths_map(db: &Db) -> anyhow::Result<HashMap<Uuid, String>> {
    Ok(list_wiki_roots(db)?
        .into_iter()
        .map(|root| (root.id, root.path))
        .collect())
}

/// Compute the absolute path for a page using the root path map.
pub fn absolute_path_for(page: &WikiPage, roots: &HashMap<Uuid, String>) -> String {
    roots.get(&page.root_id).map_or_else(
        || page.rel_path.clone(),
        |root| {
            Path::new(root)
                .join(&page.rel_path)
                .to_string_lossy()
                .into_owned()
        },
    )
}

/// Convert a wiki page into its JSON representation for the active view.
pub fn wiki_page_to_value(page: &WikiPage, absolute_path: &str, view: JsonView) -> Value {
    match view {
        JsonView::Full => {
            let mut value = serde_json::to_value(page).unwrap_or(Value::Null);
            if let Value::Object(map) = &mut value {
                map.insert("absolute_path".into(), json!(absolute_path));
            }
            value
        }
        JsonView::Compact => {
            let mut map = Map::new();
            map.insert("id".into(), json!(page.id));
            map.insert("root_id".into(), json!(page.root_id));
            map.insert("rel_path".into(), json!(page.rel_path));
            map.insert("absolute_path".into(), json!(absolute_path));
            if let Some(title) = &page.title_cache {
                map.insert("title".into(), json!(title));
            }
            map.insert("tags".into(), json!(page.tags_cache));
            if let Some(date_added) = &page.date_added_cache {
                map.insert("date_added".into(), json!(date_added));
            }
            if let Some(summary) = &page.summary_cache {
                map.insert("summary".into(), json!(summary));
            }
            Value::Object(map)
        }
    }
}

/// Convert a search hit into its JSON representation for the active view.
pub fn wiki_hit_to_value(hit: &WikiSearchHit, absolute_path: &str, view: JsonView) -> Value {
    match view {
        JsonView::Full => {
            let mut value = serde_json::to_value(hit).unwrap_or(Value::Null);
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
            map.insert("id".into(), json!(hit.page.id));
            map.insert("root_id".into(), json!(hit.page.root_id));
            map.insert("rel_path".into(), json!(hit.page.rel_path));
            map.insert("absolute_path".into(), json!(absolute_path));
            let title = hit
                .page
                .title_cache
                .clone()
                .unwrap_or_else(|| hit.page.rel_path.clone());
            map.insert("title".into(), json!(title));
            map.insert("tags".into(), json!(hit.page.tags_cache));
            map.insert("score".into(), json!(hit.score));
            map.insert("kind".into(), json!(hit.kind.as_str()));
            map.insert("reason".into(), json!(hit.reason));
            if let Some(snippet) = &hit.snippet {
                map.insert("snippet".into(), json!(snippet));
            }
            Value::Object(map)
        }
    }
}

/// Convert a created/written page content result into its JSON representation.
pub fn wiki_content_to_value(content: &WikiPageContent, view: JsonView) -> Value {
    match view {
        JsonView::Full => serde_json::to_value(content).unwrap_or(Value::Null),
        JsonView::Compact => {
            wiki_page_to_value(&content.page, &content.absolute_path, JsonView::Compact)
        }
    }
}

/// Lowercase, trimmed tag filters.
pub fn normalized_tag_filters(tags: &[String]) -> Vec<String> {
    tags.iter()
        .map(|tag| tag.trim().to_lowercase())
        .filter(|tag| !tag.is_empty())
        .collect()
}

/// True when the page contains every requested (lowercased) tag.
pub fn page_matches_tags(page: &WikiPage, filters: &[String]) -> bool {
    if filters.is_empty() {
        return true;
    }
    let tags: Vec<String> = page
        .tags_cache
        .iter()
        .map(|tag| tag.trim().to_lowercase())
        .collect();
    filters
        .iter()
        .all(|filter| tags.iter().any(|tag| tag == filter))
}

pub fn page_date_key(page: &WikiPage) -> String {
    page.date_added_cache
        .clone()
        .unwrap_or_else(|| page.created_at.to_rfc3339())
}

pub fn page_title_key(page: &WikiPage) -> String {
    page.title_cache
        .clone()
        .unwrap_or_else(|| page.rel_path.clone())
}

/// Compare two pages for a given sort key (ascending).
pub fn compare_pages(a: &WikiPage, b: &WikiPage, sort: PageSort) -> Ordering {
    let primary = match sort {
        PageSort::Date => page_date_key(a).cmp(&page_date_key(b)),
        PageSort::Title => page_title_key(a)
            .to_lowercase()
            .cmp(&page_title_key(b).to_lowercase()),
        PageSort::Path => a.rel_path.cmp(&b.rel_path),
        PageSort::Mtime => a.mtime.cmp(&b.mtime),
    };
    primary.then_with(|| a.rel_path.cmp(&b.rel_path))
}

/// Sort pages in place, optionally reversing the ascending sort.
pub fn sort_pages(pages: &mut [WikiPage], sort: PageSort, desc: bool) {
    pages.sort_by(|a, b| {
        let ordering = compare_pages(a, b, sort);
        if desc {
            ordering.reverse()
        } else {
            ordering
        }
    });
}

/// Apply offset/limit slicing. A limit of `None` or `Some(0)` means unlimited.
pub fn page_range(len: usize, offset: usize, limit: Option<usize>) -> (usize, usize) {
    let start = offset.min(len);
    let max = limit.filter(|value| *value > 0).unwrap_or(usize::MAX);
    let end = start.saturating_add(max).min(len);
    (start, end)
}

/// Print a pagination hint. Plain output goes to stdout after the table; JSON,
/// NDJSON, and CSV hints go to stderr so stdout stays machine-parseable.
pub fn print_pagination_hint(total: usize, offset: usize, shown: usize, format: ListFormat) {
    if shown == 0 {
        return;
    }
    let end = offset.saturating_add(shown);
    if end >= total {
        return;
    }
    let message = format!(
        "showing {}-{} of {}; pass --limit/--offset",
        offset + 1,
        end,
        total
    );
    if format == ListFormat::Plain {
        println!("{message}");
    } else {
        eprintln!("{message}");
    }
}

/// Emit a list of JSON values honoring projection and pretty-printing.
pub fn emit_values(values: &[Value], format: ListFormat, globals: &Globals) -> anyhow::Result<()> {
    match format {
        ListFormat::Json => {
            let mut value = Value::Array(values.to_vec());
            if let Some(fields) = &globals.fields {
                value = project_value(value, fields);
            }
            emit_json_value(&value, globals.pretty)?;
        }
        ListFormat::Ndjson => {
            for value in values {
                let rendered = globals.fields.as_ref().map_or_else(
                    || value.clone(),
                    |fields| project_value(value.clone(), fields),
                );
                println!("{}", serde_json::to_string(&rendered)?);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Emit only ids in the requested format.
pub fn emit_ids(ids: &[String], format: ListFormat, globals: &Globals) -> anyhow::Result<()> {
    match format {
        ListFormat::Plain => {
            for id in ids {
                println!("{id}");
            }
        }
        ListFormat::Csv => {
            let rows: Vec<Vec<String>> = ids.iter().map(|id| vec![id.clone()]).collect();
            emit_csv_rows(&["id"], &rows);
        }
        ListFormat::Json => {
            let value = Value::Array(ids.iter().map(|id| json!(id)).collect());
            emit_json_value(&value, globals.pretty)?;
        }
        ListFormat::Ndjson => {
            for id in ids {
                println!("{}", serde_json::to_string(id)?);
            }
        }
    }
    Ok(())
}

/// Emit only a count in the requested format.
pub fn emit_count(total: usize, format: ListFormat, globals: &Globals) -> anyhow::Result<()> {
    match format {
        ListFormat::Plain => println!("{total}"),
        ListFormat::Csv => {
            emit_csv_rows(&["count"], &[vec![total.to_string()]]);
        }
        ListFormat::Json => {
            let mut value = json!({ "count": total });
            if let Some(fields) = &globals.fields {
                value = project_value(value, fields);
            }
            emit_json_value(&value, globals.pretty)?;
        }
        ListFormat::Ndjson => {
            let mut value = json!({ "count": total });
            if let Some(fields) = &globals.fields {
                value = project_value(value, fields);
            }
            println!("{}", serde_json::to_string(&value)?);
        }
    }
    Ok(())
}

/// Project and emit a single JSON value.
pub fn emit_value(value: &Value, pretty: bool, globals: &Globals) -> anyhow::Result<()> {
    let value = globals.fields.as_ref().map_or_else(
        || value.clone(),
        |fields| project_value(value.clone(), fields),
    );
    emit_json_value(&value, pretty)
}

/// Emit a single value as JSON, NDJSON, or plain fallback by format.
pub fn emit_single(
    value: &Value,
    format: ListFormat,
    globals: &Globals,
    plain: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    match format {
        ListFormat::Json => emit_value(value, globals.pretty, globals),
        ListFormat::Ndjson => {
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
            Ok(())
        }
        ListFormat::Csv | ListFormat::Plain => plain(),
    }
}
