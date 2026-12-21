use jade_core::{ensure_device, get_settings, list_peers};
use serde_json::json;

use crate::db::open_cli_db;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};
use crate::sync::{peer_sync_settings_to_value, peer_to_value};

pub fn run(globals: &Globals, show_token: bool) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    let device = ensure_device(&db, None)?;
    let settings = get_settings(&db)?;
    let peers = list_peers(&db)?;

    match globals.effective_format(None) {
        ListFormat::Json => {
            let value = status_value(&device, &settings.peer_sync, &peers, show_token);
            emit_json(&value, globals)?;
        }
        ListFormat::Ndjson => {
            let value = status_value(&device, &settings.peer_sync, &peers, show_token);
            emit_ndjson(std::slice::from_ref(&value), globals)?;
        }
        ListFormat::Csv => {
            let headers = [
                "peer_device_id",
                "base_url",
                "last_pulled_seq",
                "last_push_ack",
                "enabled",
                "last_sync_at",
                "last_error",
                "token_set",
            ];
            let rows: Vec<Vec<String>> = peers
                .iter()
                .map(|p| {
                    vec![
                        p.peer_device_id.to_string(),
                        p.base_url.clone(),
                        p.last_pulled_seq.to_string(),
                        p.last_push_ack.to_string(),
                        p.enabled.to_string(),
                        p.last_sync_at.map(|t| t.to_rfc3339()).unwrap_or_default(),
                        p.last_error.clone().unwrap_or_default(),
                        (!p.token.is_empty()).to_string(),
                    ]
                })
                .collect();
            emit_csv_rows(&headers, &rows);
        }
        ListFormat::Plain => {
            println!("device_id={}", device.device_id);
            if !device.display_name.is_empty() {
                println!("display_name={}", device.display_name);
            }
            println!("sync_enabled={}", settings.peer_sync.enabled);
            println!("bind={}", settings.peer_sync.bind);
            let token_set = !settings.peer_sync.token.is_empty();
            if show_token {
                if token_set {
                    println!("token={}", settings.peer_sync.token);
                } else {
                    println!("token=(unset)");
                }
            } else if token_set {
                println!("token=(set)");
            } else {
                println!("token=(unset)");
            }

            if peers.is_empty() {
                println!("peers: (none)");
            } else {
                println!("peers:");
                for p in &peers {
                    let err = p.last_error.as_deref().unwrap_or("-");
                    let when = p
                        .last_sync_at
                        .map(|t| t.to_rfc3339())
                        .unwrap_or_else(|| "-".into());
                    println!(
                        "  {}  {}  pulled_seq={}  last_sync={}  error={}",
                        p.peer_device_id, p.base_url, p.last_pulled_seq, when, err
                    );
                }
            }
        }
    }
    Ok(())
}

fn status_value(
    device: &jade_core::SyncDevice,
    settings: &jade_core::PeerSyncSettings,
    peers: &[jade_core::SyncPeer],
    show_token: bool,
) -> serde_json::Value {
    let peer_values: Vec<serde_json::Value> =
        peers.iter().map(|p| peer_to_value(p, show_token)).collect();
    json!({
        "device": device,
        "settings": peer_sync_settings_to_value(settings, show_token),
        "peers": peer_values,
    })
}
