use jade_core::{list_peers, remove_peer};
use serde_json::json;

use crate::db::open_cli_db;
use crate::ids::resolve_id;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};

pub fn run(globals: &Globals, id: &str, dry_run: bool) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    let peers = list_peers(&db)?;
    let peer_id = resolve_id(
        id,
        peers.iter().map(|p| (p.peer_device_id, p.base_url.clone())),
        "peer",
    )?;

    if !dry_run {
        remove_peer(&db, peer_id)?;
    }

    let value = if dry_run {
        json!({ "dry_run": true, "deleted": false, "id": peer_id })
    } else {
        json!({ "deleted": true, "id": peer_id })
    };

    match globals.effective_format(None) {
        ListFormat::Json => emit_json(&value, globals)?,
        ListFormat::Ndjson => emit_ndjson(std::slice::from_ref(&value), globals)?,
        ListFormat::Csv => {
            emit_csv_rows(
                &["id", "deleted", "dry_run"],
                &[vec![
                    peer_id.to_string(),
                    (!dry_run).to_string(),
                    dry_run.to_string(),
                ]],
            );
        }
        ListFormat::Plain => {
            if dry_run {
                println!("Would unpair peer {peer_id} (dry run)");
            } else {
                println!("Unpaired peer {peer_id}");
            }
        }
    }
    Ok(())
}
