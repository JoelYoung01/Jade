use std::path::Path;

use jade_core::{get_settings, get_wiki_root, status_for_path, Db, SyncthingClientConfig};

use crate::output::{emit_csv_rows, project_value, Globals, ListFormat};
use crate::wiki::helpers::{emit_value, resolve_root_id};
use crate::wiki::SyncthingArgs;

pub fn run(db: &Db, args: SyncthingArgs, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(args.format);
    let root_id = resolve_root_id(db, &args.root)?;
    let root = get_wiki_root(db, root_id)?;
    let settings = get_settings(db)?;
    let config = SyncthingClientConfig {
        address: settings.syncthing.address,
        api_key: settings.syncthing.api_key,
    };
    let status = status_for_path(Path::new(&root.path), Some(&config));

    match format {
        ListFormat::Json => {
            let value = serde_json::to_value(&status)?;
            emit_value(&value, globals.pretty, globals)?;
        }
        ListFormat::Ndjson => {
            let value = serde_json::to_value(&status)?;
            let rendered = globals.fields.as_ref().map_or_else(
                || value.clone(),
                |fields| project_value(value.clone(), fields),
            );
            println!("{}", serde_json::to_string(&rendered)?);
        }
        ListFormat::Csv => {
            let row = vec![
                status.under_syncthing.to_string(),
                status.marker_detected.to_string(),
                status
                    .folder
                    .as_ref()
                    .map(|folder| folder.id.clone())
                    .unwrap_or_default(),
                status
                    .folder
                    .as_ref()
                    .map(|folder| folder.label.clone())
                    .unwrap_or_default(),
                status
                    .folder
                    .as_ref()
                    .map(|folder| folder.path.clone())
                    .unwrap_or_default(),
                status
                    .folder
                    .as_ref()
                    .map(|folder| folder.paused.to_string())
                    .unwrap_or_default(),
                status.error.clone().unwrap_or_default(),
            ];
            emit_csv_rows(
                &[
                    "under_syncthing",
                    "marker_detected",
                    "folder_id",
                    "folder_label",
                    "folder_path",
                    "folder_paused",
                    "error",
                ],
                &[row],
            );
        }
        ListFormat::Plain => {
            println!("root: {} ({})", root.label, root.path);
            println!("under_syncthing: {}", status.under_syncthing);
            println!("marker_detected: {}", status.marker_detected);
            if let Some(folder) = &status.folder {
                println!("folder: {} — {} ({})", folder.id, folder.label, folder.path);
                if folder.paused {
                    println!("folder_paused: true");
                }
            } else {
                println!("folder: none");
            }
            if let Some(error) = &status.error {
                println!("error: {error}");
            }
        }
    }
    Ok(())
}
