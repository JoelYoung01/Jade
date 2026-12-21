use jade_core::{get_wiki_page, Db};

use crate::output::{emit_csv_rows, Globals, ListFormat};
use crate::wiki::helpers::{
    absolute_path_for, emit_value, resolve_page_id, root_paths_map, wiki_page_to_value,
};
use crate::wiki::GetArgs;

pub fn run(db: &Db, args: GetArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let id = resolve_page_id(db, &args.id)?;
    let page = get_wiki_page(db, id)?;
    let roots = root_paths_map(db)?;
    let absolute_path = absolute_path_for(&page, &roots);
    let value = wiki_page_to_value(&page, &absolute_path, globals.view);

    match format {
        ListFormat::Json => emit_value(&value, globals.pretty, globals)?,
        ListFormat::Ndjson => {
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| crate::output::project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
        }
        ListFormat::Csv => {
            let title = page.title_cache.clone().unwrap_or_default();
            let tags = page.tags_cache.join(";");
            let summary = page.summary_cache.clone().unwrap_or_default();
            let date_added = page.date_added_cache.clone().unwrap_or_default();
            let rows = vec![vec![
                page.id.to_string(),
                page.root_id.to_string(),
                title,
                page.rel_path.clone(),
                absolute_path.clone(),
                tags,
                summary,
                date_added,
            ]];
            emit_csv_rows(
                &[
                    "id",
                    "root_id",
                    "title",
                    "rel_path",
                    "absolute_path",
                    "tags",
                    "summary",
                    "date_added",
                ],
                &rows,
            );
        }
        ListFormat::Plain => {
            println!("id: {}", page.id);
            println!(
                "title: {}",
                page.title_cache
                    .as_deref()
                    .unwrap_or(page.rel_path.as_str())
            );
            println!("root_id: {}", page.root_id);
            println!("rel_path: {}", page.rel_path);
            println!("absolute_path: {absolute_path}");
            println!("tags: {}", page.tags_cache.join(", "));
            println!("summary: {}", page.summary_cache.as_deref().unwrap_or("-"));
            println!(
                "date_added: {}",
                page.date_added_cache.as_deref().unwrap_or("-")
            );
            println!("mtime: {}", page.mtime.to_rfc3339());
            println!("indexed_at: {}", page.indexed_at.to_rfc3339());
            println!("created_at: {}", page.created_at.to_rfc3339());
            println!("updated_at: {}", page.updated_at.to_rfc3339());
        }
    }
    Ok(())
}
