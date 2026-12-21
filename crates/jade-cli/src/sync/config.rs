use std::net::SocketAddr;

use anyhow::bail;
use jade_core::{generate_token, get_settings, set_peer_sync_settings, PeerSyncSettings};

use crate::db::open_cli_db;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};
use crate::sync::{peer_sync_settings_to_value, resolve_token};

pub struct ConfigOptions {
    pub enabled: Option<bool>,
    pub bind: Option<String>,
    pub token: Option<String>,
    pub token_env: Option<String>,
    pub token_stdin: bool,
    pub generate_token: bool,
    pub show_token: bool,
}

pub fn run(globals: &Globals, opts: ConfigOptions) -> anyhow::Result<()> {
    let has_change = opts.enabled.is_some()
        || opts.bind.is_some()
        || opts.token.is_some()
        || opts.token_env.is_some()
        || opts.token_stdin
        || opts.generate_token;
    if !has_change {
        bail!(
            "no changes specified; use --enabled, --bind, --token, --token-env, \
             --token-stdin, or --generate-token"
        );
    }

    let db = open_cli_db(globals.db.clone())?;
    let current = get_settings(&db)?.peer_sync;

    let new_token = if opts.generate_token {
        if opts.token.is_some() || opts.token_env.is_some() || opts.token_stdin {
            bail!(
                "--generate-token is mutually exclusive with --token, --token-env, and --token-stdin"
            );
        }
        Some(generate_token())
    } else {
        resolve_token(
            opts.token.as_deref(),
            opts.token_env.as_deref(),
            opts.token_stdin,
        )?
    };

    let bind = match opts.bind {
        Some(bind) => {
            let trimmed = bind.trim();
            let addr: SocketAddr = trimmed
                .parse()
                .map_err(|e| anyhow::anyhow!("invalid --bind {trimmed}: {e}"))?;
            Some(addr.to_string())
        }
        None => None,
    };

    let updated = PeerSyncSettings {
        enabled: opts.enabled.unwrap_or(current.enabled),
        bind: bind.unwrap_or(current.bind),
        token: new_token.unwrap_or(current.token),
    };
    let saved = set_peer_sync_settings(&db, updated)?.peer_sync;

    let reveal = opts.show_token || opts.generate_token;
    let value = peer_sync_settings_to_value(&saved, reveal);
    match globals.effective_format(None) {
        ListFormat::Json => emit_json(&value, globals)?,
        ListFormat::Ndjson => emit_ndjson(std::slice::from_ref(&value), globals)?,
        ListFormat::Csv => {
            let token_set = !saved.token.is_empty();
            let token_cell = if reveal {
                saved.token.clone()
            } else {
                String::new()
            };
            emit_csv_rows(
                &["enabled", "bind", "token_set", "token"],
                &[vec![
                    saved.enabled.to_string(),
                    saved.bind.clone(),
                    token_set.to_string(),
                    token_cell,
                ]],
            );
        }
        ListFormat::Plain => {
            println!("enabled={}", saved.enabled);
            println!("bind={}", saved.bind);
            let token_set = !saved.token.is_empty();
            if reveal {
                if token_set {
                    println!("token={}", saved.token);
                } else {
                    println!("token=(unset)");
                }
            } else if token_set {
                println!("token=(set)");
            } else {
                println!("token=(unset)");
            }
        }
    }
    Ok(())
}
