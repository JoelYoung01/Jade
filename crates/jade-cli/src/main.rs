mod db;
mod due;
mod help;
mod ids;
mod output;
mod schema;
mod settings;
mod sync;
mod tags;
mod tasks;
mod update;
mod wiki;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use output::{Globals, JsonView, ListFormat};
use settings::SettingsCommand;
use sync::SyncCommand;
use tags::TagsCommand;
use tasks::TasksCommand;
use wiki::WikiCommand;

#[derive(Debug, Parser)]
#[command(
    name = "jade",
    version,
    about = "Jade — local-first personal toolkit CLI",
    long_about = "Feature-first CLI for Jade. Start with a feature (e.g. tasks), then a verb \
(list, add, update, delete).\n\nRich help: jade help | jade tasks help | jade tasks update status help\n\
Also accepts --help / -h at any command level.",
    disable_help_subcommand = true
)]
pub(crate) struct Cli {
    /// Override the SQLite database path
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    /// Emit JSON instead of human-readable tables
    #[arg(long, global = true)]
    json: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, global = true, value_enum)]
    format: Option<ListFormat>,

    /// Pretty-print JSON output
    #[arg(long, global = true)]
    pretty: bool,

    /// JSON detail level: compact (default) or full
    #[arg(long, global = true, value_enum, default_value_t = JsonView::Compact)]
    view: JsonView,

    /// Comma-separated fields to keep in JSON output (supports dotted paths)
    #[arg(long, global = true, value_delimiter = ',')]
    fields: Option<Vec<String>>,

    /// Do not truncate long text in human-readable output
    #[arg(long = "no-truncate", global = true)]
    no_truncate: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Task tracking
    Tasks {
        #[command(subcommand)]
        command: TasksCommand,
    },
    /// Filesystem wiki (markdown index)
    Wiki {
        #[command(subcommand)]
        command: WikiCommand,
    },
    /// LAN peer sync for tasks
    Sync {
        #[command(subcommand)]
        command: SyncCommand,
    },
    /// Tag management
    Tags {
        #[command(subcommand)]
        command: TagsCommand,
    },
    /// Settings management
    Settings {
        #[command(subcommand)]
        command: SettingsCommand,
    },
    /// Print the machine-readable CLI schema
    Schema,
    /// Check for and install Jade updates for this install channel
    Update {
        /// Only report whether an update is available (do not install)
        #[arg(long)]
        check: bool,
        /// Skip confirmation prompts (AUR uses yay --noconfirm)
        #[arg(long, short = 'y')]
        yes: bool,
    },
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();

    if raw.is_empty() {
        return print_help(&[], false);
    }

    // clap defaults to -V; also accept -v for convenience.
    if is_version_request(&raw) {
        println!("jade {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let raw_globals = globals_from_raw(&raw);

    if !raw.iter().any(|a| a == "--help" || a == "-h") {
        if let Some(path) = help::extract_help_path(&raw) {
            if raw_globals.is_json_like(None) {
                return match schema::run(&raw_globals) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(err) => {
                        output::print_error(&err, true);
                        ExitCode::FAILURE
                    }
                };
            }
            return print_help(&path, false);
        }
    }

    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            let json_mode = raw_globals.is_json_like(None);
            if !err.use_stderr() {
                err.print().ok();
                return ExitCode::SUCCESS;
            }
            if json_mode {
                let err = anyhow::anyhow!("{err}");
                output::print_error(&err, true);
            } else {
                err.print().ok();
            }
            return ExitCode::FAILURE;
        }
    };

    let globals = Globals {
        db: cli.db,
        json: cli.json,
        format: cli.format,
        pretty: cli.pretty,
        view: cli.view,
        fields: cli.fields,
        no_truncate: cli.no_truncate,
    };

    let result = match cli.command {
        Commands::Tasks { command } => tasks::run(command, &globals),
        Commands::Wiki { command } => wiki::run(command, &globals),
        Commands::Sync { command } => sync::run(command, &globals),
        Commands::Tags { command } => tags::run(command, &globals),
        Commands::Settings { command } => settings::run(command, &globals),
        Commands::Schema => schema::run(&globals),
        Commands::Update { check, yes } => update::run(check, yes, globals.is_json_like(None)),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output::print_error(&err, globals.is_json_like(None));
            ExitCode::FAILURE
        }
    }
}

fn print_help(path: &[String], json_mode: bool) -> ExitCode {
    match help::print_topic(path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            output::print_error(&err, json_mode);
            ExitCode::FAILURE
        }
    }
}

fn is_version_request(args: &[String]) -> bool {
    let has_version = args
        .iter()
        .any(|a| matches!(a.as_str(), "-v" | "-V" | "--version"));
    let has_command = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "tasks" | "wiki" | "sync" | "update" | "help" | "tags" | "settings" | "schema"
        )
    });
    has_version && !has_command
}

/// Best-effort parse of global flags directly from argv, for pre-parse help/errors.
fn globals_from_raw(raw: &[String]) -> Globals {
    let mut globals = Globals::default();
    let mut i = 0;
    while i < raw.len() {
        let arg = raw[i].as_str();
        if arg == "--json" {
            globals.json = true;
        } else if arg == "--pretty" {
            globals.pretty = true;
        } else if arg == "--no-truncate" {
            globals.no_truncate = true;
        } else if arg == "--db" {
            if let Some(value) = raw.get(i + 1) {
                globals.db = Some(PathBuf::from(value));
                i += 1;
            }
        } else if let Some(value) = arg.strip_prefix("--db=") {
            globals.db = Some(PathBuf::from(value));
        } else if arg == "--format" {
            if let Some(value) = raw.get(i + 1) {
                globals.format = parse_list_format(value);
                i += 1;
            }
        } else if let Some(value) = arg.strip_prefix("--format=") {
            globals.format = parse_list_format(value);
        } else if arg == "--view" {
            if let Some(value) = raw.get(i + 1) {
                globals.view = parse_json_view(value);
                i += 1;
            }
        } else if let Some(value) = arg.strip_prefix("--view=") {
            globals.view = parse_json_view(value);
        } else if arg == "--fields" {
            if let Some(value) = raw.get(i + 1) {
                globals.fields = Some(split_fields(value));
                i += 1;
            }
        } else if let Some(value) = arg.strip_prefix("--fields=") {
            globals.fields = Some(split_fields(value));
        }
        i += 1;
    }
    globals
}

fn parse_list_format(value: &str) -> Option<ListFormat> {
    match value.trim().to_ascii_lowercase().as_str() {
        "plain" => Some(ListFormat::Plain),
        "csv" => Some(ListFormat::Csv),
        "json" => Some(ListFormat::Json),
        "ndjson" => Some(ListFormat::Ndjson),
        _ => None,
    }
}

fn parse_json_view(value: &str) -> JsonView {
    match value.trim().to_ascii_lowercase().as_str() {
        "full" => JsonView::Full,
        _ => JsonView::Compact,
    }
}

fn split_fields(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
