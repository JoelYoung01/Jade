use jade_core::pair_peer;

use crate::db::open_cli_db;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};
use crate::sync::{peer_to_value, resolve_token};

pub fn run(
    globals: &Globals,
    url: &str,
    token: Option<&str>,
    token_env: Option<&str>,
    token_stdin: bool,
    show_token: bool,
) -> anyhow::Result<()> {
    let resolved = resolve_token(token, token_env, token_stdin)?.ok_or_else(|| {
        anyhow::anyhow!("a token is required: use --token, --token-env, or --token-stdin")
    })?;
    let db = open_cli_db(globals.db.clone())?;
    let peer = pair_peer(&db, url, &resolved)?;

    match globals.effective_format(None) {
        ListFormat::Json => {
            let value = peer_to_value(&peer, show_token);
            emit_json(&value, globals)?;
        }
        ListFormat::Ndjson => {
            let value = peer_to_value(&peer, show_token);
            emit_ndjson(std::slice::from_ref(&value), globals)?;
        }
        ListFormat::Csv => {
            let token_set = !peer.token.is_empty();
            let token_cell = if show_token {
                peer.token.clone()
            } else {
                String::new()
            };
            emit_csv_rows(
                &[
                    "peer_device_id",
                    "base_url",
                    "last_pulled_seq",
                    "last_push_ack",
                    "enabled",
                    "token_set",
                    "token",
                ],
                &[vec![
                    peer.peer_device_id.to_string(),
                    peer.base_url.clone(),
                    peer.last_pulled_seq.to_string(),
                    peer.last_push_ack.to_string(),
                    peer.enabled.to_string(),
                    token_set.to_string(),
                    token_cell,
                ]],
            );
        }
        ListFormat::Plain => {
            println!("paired peer_device_id={}", peer.peer_device_id);
            println!("base_url={}", peer.base_url);
            if show_token {
                println!("token={}", peer.token);
            } else {
                println!("token_set={}", !peer.token.is_empty());
            }
        }
    }
    Ok(())
}
