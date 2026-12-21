use std::io::Write;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use jade_core::{
    ensure_device, generate_token, get_settings, serve_sync, set_peer_sync_settings,
    PeerSyncSettings, SyncServerConfig, DEFAULT_SYNC_BIND,
};
use tokio::sync::oneshot;

use crate::db::open_cli_db;
use crate::output::Globals;
use crate::sync::resolve_token;

pub fn run(
    globals: &Globals,
    bind: Option<&str>,
    token: Option<&str>,
    token_env: Option<&str>,
    token_stdin: bool,
) -> anyhow::Result<()> {
    let provided_token = resolve_token(token, token_env, token_stdin)?;
    let db_path = resolve_db_path(globals.db.clone())?;
    let db = open_cli_db(Some(db_path.clone()))?;
    let device = ensure_device(&db, None)?;

    let settings = get_settings(&db)?;
    let bind_str = bind.map(str::to_owned).unwrap_or_else(|| {
        if settings.peer_sync.bind.is_empty() {
            DEFAULT_SYNC_BIND.to_owned()
        } else {
            settings.peer_sync.bind.clone()
        }
    });
    let addr: SocketAddr = bind_str
        .parse()
        .map_err(|e| anyhow::anyhow!("invalid --bind {bind_str}: {e}"))?;

    let (token, token_generated) = match provided_token {
        Some(t) => (t, false),
        None if !settings.peer_sync.token.is_empty() => (settings.peer_sync.token.clone(), false),
        None => {
            let t = generate_token();
            eprintln!("generated token (save for pairing): {t}");
            (t, true)
        }
    };

    let _ = set_peer_sync_settings(
        &db,
        PeerSyncSettings {
            enabled: settings.peer_sync.enabled,
            bind: bind_str.clone(),
            token: token.clone(),
        },
    )?;
    drop(db);

    eprintln!("jade sync serve on http://{addr}");
    eprintln!("token={token}");
    eprintln!(
        "pair from another peer: jade sync pair http://<this-host>:{} --token {token}",
        addr.port()
    );

    if globals.is_json_like(None) {
        let readiness = serde_json::json!({
            "event": "listening",
            "url": format!("http://{addr}"),
            "device_id": device.device_id.to_string(),
            "token_generated": token_generated,
        });
        println!("{}", serde_json::to_string(&readiness)?);
        let _ = std::io::stdout().flush();
    }

    let config = SyncServerConfig {
        bind: addr,
        token,
        sync_interval: Duration::from_secs(5),
    };

    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async move {
        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            let _ = tokio::signal::ctrl_c().await;
            let _ = tx.send(());
        });
        serve_sync(db_path, config, rx)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))
    })?;
    Ok(())
}

fn resolve_db_path(override_path: Option<PathBuf>) -> anyhow::Result<PathBuf> {
    if let Some(p) = override_path {
        return Ok(p);
    }
    jade_core::default_db_path().map_err(|e| anyhow::anyhow!("{e}"))
}
