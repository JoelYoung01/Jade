use jade_core::{create_wiki_page, write_wiki_page, CreateWikiPageInput, Db, WriteWikiPageInput};

use crate::output::{read_stdin_text, Globals, ListFormat};
use crate::wiki::helpers::{emit_value, resolve_root_id, wiki_content_to_value};
use crate::wiki::CreateArgs;

pub fn run(db: &Db, args: CreateArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let root_id = resolve_root_id(db, &args.root)?;
    let body = if args.stdin {
        Some(read_stdin_text()?)
    } else {
        args.body
    };
    let tags: Vec<String> = args
        .tags
        .iter()
        .map(|tag| tag.trim().to_owned())
        .filter(|tag| !tag.is_empty())
        .collect();

    let created = create_wiki_page(
        db,
        CreateWikiPageInput {
            root_id,
            rel_path: args.path,
            title: args.title,
            body,
            tags: if tags.is_empty() {
                None
            } else {
                Some(tags.clone())
            },
        },
    )?;
    // Core currently doesn't persist input.tags on create; apply them through a
    // follow-up write so `--tag` behaves as expected.
    let created = if tags.is_empty() {
        created
    } else {
        let content = inject_tags(&created.content, &tags);
        write_wiki_page(
            db,
            WriteWikiPageInput {
                id: created.page.id,
                content,
                ensure_front_matter: Some(true),
            },
        )?
    };

    let value = wiki_content_to_value(&created, globals.view);
    match format {
        ListFormat::Json => emit_value(&value, globals.pretty, globals)?,
        ListFormat::Ndjson => {
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| crate::output::project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
        }
        ListFormat::Csv | ListFormat::Plain => {
            let title = created
                .page
                .title_cache
                .as_deref()
                .unwrap_or(created.page.rel_path.as_str());
            println!("created wiki page {}", created.page.id);
            println!("  title: {title}");
            println!("  absolute_path: {}", created.absolute_path);
        }
    }
    Ok(())
}

fn inject_tags(content: &str, tags: &[String]) -> String {
    let Some(rest) = content.strip_prefix("---\n") else {
        return content.to_owned();
    };
    let Some(close) = rest.find("\n---") else {
        return content.to_owned();
    };
    let yaml = &rest[..close];
    let after = &rest[close + 4..];
    let mut out = String::from("---\n");
    out.push_str(yaml);
    if !yaml.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("tags:\n");
    for tag in tags {
        let escaped = serde_json::to_string(tag).unwrap_or_else(|_| format!("\"{tag}\""));
        out.push_str(&format!("  - {escaped}\n"));
    }
    out.push_str("---");
    out.push_str(after);
    out
}
