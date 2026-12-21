use anyhow::{anyhow, bail, Context};
use clap::{Args, Subcommand};
use jade_core::{
    get_settings, set_end_of_day, set_lane_visibility, set_syncthing_settings, Db, EndOfDay,
    LaneVisibility, Settings, SyncthingSettings,
};
use serde_json::{json, Value};

use crate::db::open_cli_db;
use crate::output::{
    emit_csv_rows, emit_json, emit_ndjson, project_value, read_stdin_text, Globals, ListFormat,
};

#[derive(Debug, Subcommand)]
pub enum SettingsCommand {
    /// Show current settings
    Get(GetArgs),
    /// Set the local end-of-day time
    SetEndOfDay(SetEndOfDayArgs),
    /// Update Syncthing connection settings
    SetSyncthing(SetSyncthingArgs),
    /// Show or hide task lanes
    SetLanes(SetLanesArgs),
}

#[derive(Debug, Args)]
pub struct GetArgs {
    /// Include raw API key / peer token values in the output
    #[arg(long)]
    pub show_secrets: bool,
}

#[derive(Debug, Args)]
pub struct SetEndOfDayArgs {
    /// Local time in 24-hour HH:MM format
    pub time: String,
}

#[derive(Debug, Args)]
pub struct SetSyncthingArgs {
    /// Syncthing GUI/REST base URL (existing value is kept when omitted)
    #[arg(long)]
    pub address: Option<String>,

    /// Syncthing API key
    #[arg(long, conflicts_with_all = ["api_key_env", "api_key_stdin", "clear_api_key"])]
    pub api_key: Option<String>,

    /// Read the Syncthing API key from an environment variable
    #[arg(long, conflicts_with_all = ["api_key", "api_key_stdin", "clear_api_key"])]
    pub api_key_env: Option<String>,

    /// Read the Syncthing API key from stdin
    #[arg(long, conflicts_with_all = ["api_key", "api_key_env", "clear_api_key"])]
    pub api_key_stdin: bool,

    /// Clear the stored Syncthing API key
    #[arg(long, conflicts_with_all = ["api_key", "api_key_env", "api_key_stdin"])]
    pub clear_api_key: bool,
}

#[derive(Debug, Args)]
pub struct SetLanesArgs {
    /// Show the inactive lane
    #[arg(long, value_parser = clap::value_parser!(bool))]
    pub inactive: Option<bool>,

    /// Show the active lane
    #[arg(long, value_parser = clap::value_parser!(bool))]
    pub active: Option<bool>,

    /// Show the complete lane
    #[arg(long, value_parser = clap::value_parser!(bool))]
    pub complete: Option<bool>,
}

pub fn run(command: SettingsCommand, globals: &Globals) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    match command {
        SettingsCommand::Get(args) => {
            let settings = get_settings(&db)?;
            emit_settings(&settings, args.show_secrets, globals)
        }
        SettingsCommand::SetEndOfDay(args) => {
            let (hour, minute) = parse_hh_mm(&args.time)?;
            let settings = set_end_of_day(&db, EndOfDay { hour, minute })?;
            let confirmation = format!(
                "End of day set to {:02}:{:02}",
                settings.end_of_day.hour, settings.end_of_day.minute
            );
            emit_mutation(&settings, globals, &confirmation)
        }
        SettingsCommand::SetSyncthing(args) => set_syncthing(&db, args, globals),
        SettingsCommand::SetLanes(args) => set_lanes(&db, args, globals),
    }
}

fn set_syncthing(db: &Db, args: SetSyncthingArgs, globals: &Globals) -> anyhow::Result<()> {
    if args.address.is_none()
        && args.api_key.is_none()
        && args.api_key_env.is_none()
        && !args.api_key_stdin
        && !args.clear_api_key
    {
        bail!("no syncthing settings to update (provide --address or an API key option)");
    }

    let current = get_settings(db)?;
    let address = args
        .address
        .unwrap_or_else(|| current.syncthing.address.clone());
    let api_key = if let Some(key) = args.api_key {
        key
    } else if let Some(var) = args.api_key_env {
        std::env::var(&var)
            .with_context(|| format!("environment variable {var} is not set"))?
            .trim()
            .to_owned()
    } else if args.api_key_stdin {
        read_stdin_text()?.trim().to_owned()
    } else if args.clear_api_key {
        String::new()
    } else {
        current.syncthing.api_key.clone()
    };

    let settings = set_syncthing_settings(db, SyncthingSettings { address, api_key })?;
    let status = if settings.syncthing.is_configured() {
        "set"
    } else {
        "not set"
    };
    let confirmation = format!(
        "Syncthing settings updated (address: {}, API key: {status})",
        settings.syncthing.address
    );
    emit_mutation(&settings, globals, &confirmation)
}

fn set_lanes(db: &Db, args: SetLanesArgs, globals: &Globals) -> anyhow::Result<()> {
    if args.inactive.is_none() && args.active.is_none() && args.complete.is_none() {
        bail!("no lane changes specified (provide --inactive, --active, or --complete)");
    }

    let current = get_settings(db)?.lane_visibility;
    let settings = set_lane_visibility(
        db,
        LaneVisibility {
            inactive: args.inactive.unwrap_or(current.inactive),
            active: args.active.unwrap_or(current.active),
            complete: args.complete.unwrap_or(current.complete),
        },
    )?;
    let confirmation = format!(
        "Lane visibility updated: inactive={}, active={}, complete={}",
        settings.lane_visibility.inactive,
        settings.lane_visibility.active,
        settings.lane_visibility.complete
    );
    emit_mutation(&settings, globals, &confirmation)
}

fn parse_hh_mm(value: &str) -> anyhow::Result<(u8, u8)> {
    let trimmed = value.trim();
    let (hour_text, minute_text) = trimmed
        .split_once(':')
        .ok_or_else(|| anyhow!("invalid time '{value}': expected HH:MM"))?;
    if minute_text.contains(':') {
        return Err(anyhow!("invalid time '{value}': expected HH:MM"));
    }
    let hour: u8 = hour_text
        .parse()
        .map_err(|_| anyhow!("invalid time '{value}': expected HH:MM"))?;
    let minute: u8 = minute_text
        .parse()
        .map_err(|_| anyhow!("invalid time '{value}': expected HH:MM"))?;
    if hour > 23 {
        return Err(anyhow!(
            "invalid time '{value}': hour must be between 0 and 23"
        ));
    }
    if minute > 59 {
        return Err(anyhow!(
            "invalid time '{value}': minute must be between 0 and 59"
        ));
    }
    Ok((hour, minute))
}

fn emit_settings(settings: &Settings, show_secrets: bool, globals: &Globals) -> anyhow::Result<()> {
    let format = globals.effective_format(None);
    if format == ListFormat::Plain {
        print_settings_plain(settings, show_secrets);
        return Ok(());
    }
    let value = settings_value(settings, show_secrets);
    emit_value(&value, format, globals)
}

fn emit_mutation(settings: &Settings, globals: &Globals, confirmation: &str) -> anyhow::Result<()> {
    let format = globals.effective_format(None);
    if format == ListFormat::Plain {
        println!("{confirmation}");
        return Ok(());
    }
    let value = settings_value(settings, false);
    emit_value(&value, format, globals)
}

fn emit_value(value: &Value, format: ListFormat, globals: &Globals) -> anyhow::Result<()> {
    match format {
        ListFormat::Json => emit_json(value, globals),
        ListFormat::Ndjson => emit_ndjson(std::slice::from_ref(value), globals),
        ListFormat::Csv => {
            let projected = match &globals.fields {
                Some(fields) => project_value(value.clone(), fields),
                None => value.clone(),
            };
            let mut rows = Vec::new();
            flatten_value("", &projected, &mut rows);
            emit_csv_rows(&["key", "value"], &rows);
            Ok(())
        }
        ListFormat::Plain => {
            unreachable!("plain output is handled by callers")
        }
    }
}

fn settings_value(settings: &Settings, show_secrets: bool) -> Value {
    let api_key_set = !settings.syncthing.api_key.trim().is_empty();
    let token_set = !settings.peer_sync.token.trim().is_empty();

    let api_key = if show_secrets {
        settings.syncthing.api_key.clone()
    } else if api_key_set {
        "***".to_owned()
    } else {
        String::new()
    };
    let token = if show_secrets {
        settings.peer_sync.token.clone()
    } else if token_set {
        "***".to_owned()
    } else {
        String::new()
    };

    json!({
        "lane_visibility": {
            "inactive": settings.lane_visibility.inactive,
            "active": settings.lane_visibility.active,
            "complete": settings.lane_visibility.complete,
        },
        "syncthing": {
            "address": settings.syncthing.address.clone(),
            "api_key": api_key,
            "api_key_set": api_key_set,
        },
        "peer_sync": {
            "enabled": settings.peer_sync.enabled,
            "bind": settings.peer_sync.bind.clone(),
            "token": token,
            "token_set": token_set,
        },
        "end_of_day": {
            "hour": settings.end_of_day.hour,
            "minute": settings.end_of_day.minute,
        },
    })
}

fn print_settings_plain(settings: &Settings, show_secrets: bool) {
    println!("lane_visibility:");
    println!("  inactive: {}", settings.lane_visibility.inactive);
    println!("  active: {}", settings.lane_visibility.active);
    println!("  complete: {}", settings.lane_visibility.complete);
    println!("syncthing:");
    println!("  address: {}", settings.syncthing.address);
    println!(
        "  api_key: {}",
        display_secret(&settings.syncthing.api_key, show_secrets)
    );
    println!("peer_sync:");
    println!("  enabled: {}", settings.peer_sync.enabled);
    println!("  bind: {}", settings.peer_sync.bind);
    println!(
        "  token: {}",
        display_secret(&settings.peer_sync.token, show_secrets)
    );
    println!(
        "end_of_day: {:02}:{:02}",
        settings.end_of_day.hour, settings.end_of_day.minute
    );
}

fn display_secret(secret: &str, show_secrets: bool) -> String {
    if secret.trim().is_empty() {
        "(not set)".to_owned()
    } else if show_secrets {
        secret.to_owned()
    } else {
        "***".to_owned()
    }
}

fn flatten_value(prefix: &str, value: &Value, rows: &mut Vec<Vec<String>>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_value(&path, child, rows);
            }
        }
        Value::Array(items) => {
            let rendered = serde_json::to_string(items).unwrap_or_default();
            rows.push(vec![prefix.to_owned(), rendered]);
        }
        Value::Null => rows.push(vec![prefix.to_owned(), String::new()]),
        Value::Bool(flag) => rows.push(vec![prefix.to_owned(), flag.to_string()]),
        Value::Number(number) => rows.push(vec![prefix.to_owned(), number.to_string()]),
        Value::String(text) => rows.push(vec![prefix.to_owned(), text.clone()]),
    }
}
