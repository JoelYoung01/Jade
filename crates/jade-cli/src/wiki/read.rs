use jade_core::{read_wiki_page, Db, FrontMatter};

use crate::output::{emit_csv_rows, project_value, Globals, ListFormat};
use crate::wiki::helpers::{emit_value, resolve_page_id};
use crate::wiki::ReadArgs;

pub fn run(db: &Db, args: ReadArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let id = resolve_page_id(db, &args.id)?;
    let content = read_wiki_page(db, id)?;

    let value = if args.body_only {
        serde_json::json!({ "body": content.body })
    } else if args.front_matter_only {
        serde_json::json!({ "front_matter": content.front_matter })
    } else {
        serde_json::to_value(&content)?
    };

    match format {
        ListFormat::Json => emit_value(&value, globals.pretty, globals)?,
        ListFormat::Ndjson => {
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
        }
        ListFormat::Csv => {
            if args.body_only {
                emit_csv_rows(&["body"], &[vec![content.body.clone()]]);
            } else if args.front_matter_only {
                emit_csv_rows(
                    &["front_matter"],
                    &[vec![serde_json::to_string(&content.front_matter)?]],
                );
            } else {
                emit_csv_rows(
                    &["id", "title", "absolute_path", "body"],
                    &[vec![
                        content.page.id.to_string(),
                        content.page.title_cache.clone().unwrap_or_default(),
                        content.absolute_path.clone(),
                        content.body.clone(),
                    ]],
                );
            }
        }
        ListFormat::Plain => {
            if args.body_only {
                print_block(&content.body);
            } else if args.front_matter_only {
                print_front_matter(content.front_matter.as_ref());
            } else {
                print_block(&content.content);
            }
        }
    }
    Ok(())
}

fn print_block(text: &str) {
    print!("{text}");
    if !text.ends_with('\n') {
        println!();
    }
}

fn print_front_matter(front_matter: Option<&FrontMatter>) {
    let Some(fm) = front_matter else {
        println!("(no front matter)");
        return;
    };
    if let Some(id) = fm.id {
        println!("id: {id}");
    }
    if let Some(title) = &fm.title {
        println!("title: {title}");
    }
    print_list_field("tags", &fm.tags);
    if let Some(summary) = &fm.summary {
        println!("summary: {summary}");
    }
    if let Some(date) = &fm.date {
        println!("date: {date}");
    }
    if let Some(date_added) = &fm.date_added {
        println!("date_added: {date_added}");
    }
    if let Some(author) = &fm.author {
        println!("author: {author}");
    }
    if let Some(url) = &fm.url {
        println!("url: {url}");
    }
    if let Some(source) = &fm.source {
        println!("source: {source}");
    }
    print_list_field("references", &fm.references);
    for (key, value) in &fm.extra {
        let rendered = match value {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        println!("{key}: {rendered}");
    }
}

fn print_list_field(name: &str, values: &[String]) {
    if values.is_empty() {
        println!("{name}: []");
        return;
    }
    println!("{name}:");
    for value in values {
        println!("  - {value}");
    }
}
