mod config;
mod init;
mod now;
mod pair;
mod serve;
mod status;
mod token;
mod unpair;

use anyhow::bail;
use clap::Subcommand;
use jade_core::{PeerSyncSettings, SyncPeer};
use serde_json::{json, Map, Value};

use crate::output::{read_stdin_text, Globals};

#[derive(Debug, Subcommand)]
pub enum SyncCommand {
    /// Ensure this database has a sync device id
    Init {
        /// Optional display name for this device
        #[arg(long)]
        name: Option<String>,
    },
    /// Show device id, settings, peers, and last sync status
    Status {
        /// Include the raw sync token in output
        #[arg(long = "show-token")]
        show_token: bool,
    },
    /// Update peer sync settings (enabled, bind address, token)
    Config {
        /// Enable or disable the sync listener (true or false)
        #[arg(long, value_parser = clap::value_parser!(bool))]
        enabled: Option<bool>,
        /// Bind address for the sync listener (e.g. 0.0.0.0:7421)
        #[arg(long)]
        bind: Option<String>,
        /// Shared Bearer token
        #[arg(long, conflicts_with_all = ["token_env", "token_stdin", "generate_token"])]
        token: Option<String>,
        /// Read shared Bearer token from an environment variable
        #[arg(
            long = "token-env",
            value_name = "VAR",
            conflicts_with_all = ["token", "token_stdin", "generate_token"]
        )]
        token_env: Option<String>,
        /// Read shared Bearer token from stdin
        #[arg(
            long = "token-stdin",
            conflicts_with_all = ["token", "token_env", "generate_token"]
        )]
        token_stdin: bool,
        /// Generate and set a fresh random token
        #[arg(
            long = "generate-token",
            conflicts_with_all = ["token", "token_env", "token_stdin"]
        )]
        generate_token: bool,
        /// Include the raw token in output
        #[arg(long = "show-token")]
        show_token: bool,
    },
    /// Generate a fresh pairing token without saving it
    Token,
    /// Pair with a remote peer (hello + store peer)
    Pair {
        /// Base URL, e.g. http://192.168.1.10:7421
        url: String,
        /// Shared Bearer token
        #[arg(long, conflicts_with_all = ["token_env", "token_stdin"])]
        token: Option<String>,
        /// Read shared Bearer token from an environment variable
        #[arg(
            long = "token-env",
            value_name = "VAR",
            conflicts_with_all = ["token", "token_stdin"]
        )]
        token_env: Option<String>,
        /// Read shared Bearer token from stdin
        #[arg(long = "token-stdin", conflicts_with_all = ["token", "token_env"])]
        token_stdin: bool,
        /// Include the raw peer token in output
        #[arg(long = "show-token")]
        show_token: bool,
    },
    /// Remove a paired peer
    Unpair {
        /// Peer id (UUID or unambiguous short prefix)
        #[arg(long)]
        id: String,
        /// Validate the peer without removing it
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
    /// One-shot pull/push all enabled peers
    Now,
    /// Listen for peers and periodically sync
    Serve {
        /// Bind address (default 0.0.0.0:7421)
        #[arg(long)]
        bind: Option<String>,
        /// Shared Bearer token (generated and printed if omitted and unset)
        #[arg(long, conflicts_with_all = ["token_env", "token_stdin"])]
        token: Option<String>,
        /// Read shared Bearer token from an environment variable
        #[arg(
            long = "token-env",
            value_name = "VAR",
            conflicts_with_all = ["token", "token_stdin"]
        )]
        token_env: Option<String>,
        /// Read shared Bearer token from stdin
        #[arg(long = "token-stdin", conflicts_with_all = ["token", "token_env"])]
        token_stdin: bool,
    },
}

/// Resolve a token from `--token`, `--token-env`, or `--token-stdin`.
///
/// The sources are mutually exclusive. Returns `None` when no source was
/// supplied (callers decide whether a token is required).
pub fn resolve_token(
    token: Option<&str>,
    token_env: Option<&str>,
    token_stdin: bool,
) -> anyhow::Result<Option<String>> {
    let sources =
        usize::from(token.is_some()) + usize::from(token_env.is_some()) + usize::from(token_stdin);
    if sources > 1 {
        bail!("--token, --token-env, and --token-stdin are mutually exclusive");
    }

    if let Some(value) = token {
        let value = value.trim();
        if value.is_empty() {
            bail!("--token must not be empty");
        }
        return Ok(Some(value.to_owned()));
    }

    if let Some(var) = token_env {
        let var = var.trim();
        if var.is_empty() {
            bail!("--token-env requires an environment variable name");
        }
        let value = std::env::var(var).map_err(|_| {
            anyhow::anyhow!("environment variable {var} is not set (required by --token-env)")
        })?;
        let value = value.trim();
        if value.is_empty() {
            bail!("environment variable {var} is empty (required by --token-env)");
        }
        return Ok(Some(value.to_owned()));
    }

    if token_stdin {
        let text = read_stdin_text()?;
        let value = text.trim();
        if value.is_empty() {
            bail!("token read from stdin is empty");
        }
        return Ok(Some(value.to_owned()));
    }

    Ok(None)
}

/// Serialize a [`PeerSyncSettings`] for display, masking the raw token unless
/// `show_token` is true.
#[must_use]
pub(crate) fn peer_sync_settings_to_value(settings: &PeerSyncSettings, show_token: bool) -> Value {
    let token_set = !settings.token.is_empty();
    let mut map = Map::new();
    map.insert("enabled".into(), json!(settings.enabled));
    map.insert("bind".into(), json!(settings.bind));
    map.insert("token_set".into(), json!(token_set));
    if show_token {
        map.insert("token".into(), json!(settings.token));
    }
    Value::Object(map)
}

/// Serialize a [`SyncPeer`] for display, masking the raw token unless
/// `show_token` is true. `token_set` is always included.
#[must_use]
pub(crate) fn peer_to_value(peer: &SyncPeer, show_token: bool) -> Value {
    let token_set = !peer.token.is_empty();
    let mut value = serde_json::to_value(peer).unwrap_or(Value::Null);
    if let Value::Object(map) = &mut value {
        map.insert("token_set".into(), json!(token_set));
        if !show_token {
            map.remove("token");
        }
    }
    value
}

pub fn run(command: SyncCommand, globals: &Globals) -> anyhow::Result<()> {
    match command {
        SyncCommand::Init { name } => init::run(globals, name.as_deref()),
        SyncCommand::Status { show_token } => status::run(globals, show_token),
        SyncCommand::Config {
            enabled,
            bind,
            token,
            token_env,
            token_stdin,
            generate_token,
            show_token,
        } => config::run(
            globals,
            config::ConfigOptions {
                enabled,
                bind,
                token,
                token_env,
                token_stdin,
                generate_token,
                show_token,
            },
        ),
        SyncCommand::Token => token::run(globals),
        SyncCommand::Pair {
            url,
            token,
            token_env,
            token_stdin,
            show_token,
        } => pair::run(
            globals,
            &url,
            token.as_deref(),
            token_env.as_deref(),
            token_stdin,
            show_token,
        ),
        SyncCommand::Unpair { id, dry_run } => unpair::run(globals, &id, dry_run),
        SyncCommand::Now => now::run(globals),
        SyncCommand::Serve {
            bind,
            token,
            token_env,
            token_stdin,
        } => serve::run(
            globals,
            bind.as_deref(),
            token.as_deref(),
            token_env.as_deref(),
            token_stdin,
        ),
    }
}
