use anyhow::anyhow;
use jade_core::{write_wiki_page, Db, WriteWikiPageInput};

use crate::output::{project_value, read_stdin_text, Globals, ListFormat};
use crate::wiki::helpers::{emit_value, resolve_page_id, wiki_content_to_value};
use crate::wiki::WriteArgs;

pub fn run(db: &Db, args: WriteArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let content = if args.stdin {
        read_stdin_text()?
    } else if let Some(content) = args.content {
        content
    } else {
        return Err(anyhow!(
            "one of --content or --stdin is required to write a wiki page"
        ));
    };
    let id = resolve_page_id(db, &args.id)?;
    let result = write_wiki_page(
        db,
        WriteWikiPageInput {
            id,
            content,
            ensure_front_matter: Some(!args.no_ensure_front_matter),
        },
    )?;

    let value = wiki_content_to_value(&result, globals.view);
    match format {
        ListFormat::Json => emit_value(&value, globals.pretty, globals)?,
        ListFormat::Ndjson => {
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
        }
        ListFormat::Csv | ListFormat::Plain => {
            println!("updated wiki page {}", result.page.id);
            println!("  absolute_path: {}", result.absolute_path);
        }
    }
    Ok(())
}
