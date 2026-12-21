mod backlinks;
mod create;
mod get;
mod helpers;
mod list;
mod read;
mod reindex;
mod repair;
mod roots;
mod search;
mod syncthing;
mod topics;
mod write;

use std::path::PathBuf;

use clap::{Args, Subcommand, ValueEnum};

use crate::db::open_cli_db;
use crate::output::{Globals, ListFormat};

#[derive(Debug, Subcommand)]
pub enum WikiCommand {
    /// List, add, or remove configured wiki roots
    Roots(RootsArgs),
    /// List indexed wiki pages
    List(ListArgs),
    /// Search indexed wiki pages by title, path, tags, or body
    Search(SearchArgs),
    /// Show metadata for a wiki page
    Get(GetArgs),
    /// Read the markdown content of a wiki page
    Read(ReadArgs),
    /// Create a new wiki page
    Create(CreateArgs),
    /// Replace the content of an existing wiki page
    Write(WriteArgs),
    /// Reindex one root or all roots
    Reindex(ReindexArgs),
    /// Repair Jade front matter in one file or all repairable files
    Repair(RepairArgs),
    /// List pages that link to a wiki page
    Backlinks(BacklinksArgs),
    /// Aggregate unique tags across indexed wiki pages
    Topics(TopicsArgs),
    /// Show Syncthing status for a wiki root
    Syncthing(SyncthingArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PageSort {
    Date,
    Title,
    Path,
    Mtime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SearchSort {
    Score,
    Date,
    Title,
    Path,
    Mtime,
}

#[derive(Debug, Args)]
pub struct RootsArgs {
    #[command(subcommand)]
    pub command: Option<RootsCommand>,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,

    /// Maximum roots to show (0 = unlimited)
    #[arg(long)]
    pub limit: Option<usize>,

    /// Number of roots to skip
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Print only the count of matching roots
    #[arg(long)]
    pub count: bool,

    /// Print only root ids
    #[arg(long = "ids-only")]
    pub ids_only: bool,
}

#[derive(Debug, Subcommand)]
pub enum RootsCommand {
    /// Add a wiki root directory and index it
    Add(RootsAddArgs),
    /// Remove a wiki root (soft-delete)
    Remove(RootsRemoveArgs),
}

#[derive(Debug, Args)]
pub struct RootsAddArgs {
    /// Absolute or relative path to the wiki folder
    pub path: PathBuf,

    /// Optional display label
    #[arg(long)]
    pub label: Option<String>,
}

#[derive(Debug, Args)]
pub struct RootsRemoveArgs {
    /// Wiki root id (UUID or short prefix)
    #[arg(long)]
    pub id: String,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    /// Filter to a single root id (UUID or short prefix)
    #[arg(long)]
    pub root: Option<String>,

    /// Filter by tag (repeatable, case-insensitive)
    #[arg(long = "tag", short = 't')]
    pub tags: Vec<String>,

    /// Sort order
    #[arg(long, value_enum, default_value = "date")]
    pub sort: PageSort,

    /// Sort descending
    #[arg(long)]
    pub desc: bool,

    /// Maximum pages to show (0 = unlimited)
    #[arg(long)]
    pub limit: Option<usize>,

    /// Number of pages to skip
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Print only the count of matching pages
    #[arg(long)]
    pub count: bool,

    /// Print only page ids
    #[arg(long = "ids-only")]
    pub ids_only: bool,

    /// Show absolute paths in plain/CSV output
    #[arg(long = "abs-path")]
    pub abs_path: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct SearchArgs {
    /// Search query (may be empty to list recent pages)
    pub query: String,

    /// Filter to a single root id (UUID or short prefix)
    #[arg(long)]
    pub root: Option<String>,

    /// Filter by tag (repeatable, case-insensitive)
    #[arg(long = "tag", short = 't')]
    pub tags: Vec<String>,

    /// Sort order
    #[arg(long, value_enum, default_value = "score")]
    pub sort: SearchSort,

    /// Sort descending
    #[arg(long)]
    pub desc: bool,

    /// Maximum hits to show (default 20; 0 = unlimited)
    #[arg(long, default_value_t = 20)]
    pub limit: usize,

    /// Number of hits to skip
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Print only the count of matching hits
    #[arg(long)]
    pub count: bool,

    /// Print only page ids
    #[arg(long = "ids-only")]
    pub ids_only: bool,

    /// Show absolute paths in plain/CSV output
    #[arg(long = "abs-path")]
    pub abs_path: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct GetArgs {
    /// Wiki page id (UUID or short prefix)
    #[arg(long)]
    pub id: String,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct ReadArgs {
    /// Wiki page id (UUID or short prefix)
    #[arg(long)]
    pub id: String,

    /// Print only the markdown body
    #[arg(long, conflicts_with = "front_matter_only")]
    pub body_only: bool,

    /// Print only the parsed front matter
    #[arg(long = "front-matter-only", conflicts_with = "body_only")]
    pub front_matter_only: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct CreateArgs {
    /// Root id (UUID or short prefix)
    #[arg(long)]
    pub root: String,

    /// Relative path under the root (e.g. notes/hello.md)
    #[arg(long)]
    pub path: String,

    /// Page title (defaults to the file stem)
    #[arg(long)]
    pub title: Option<String>,

    /// Tag name (repeatable)
    #[arg(long = "tag", short = 't')]
    pub tags: Vec<String>,

    /// Initial markdown body
    #[arg(long, conflicts_with = "stdin")]
    pub body: Option<String>,

    /// Read markdown body from stdin
    #[arg(long, conflicts_with = "body")]
    pub stdin: bool,

    /// Output format: plain or json-like
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct WriteArgs {
    /// Wiki page id (UUID or short prefix)
    #[arg(long)]
    pub id: String,

    /// Full markdown content (may include front matter)
    #[arg(long, conflicts_with = "stdin")]
    pub content: Option<String>,

    /// Read full markdown content from stdin
    #[arg(long, conflicts_with = "content")]
    pub stdin: bool,

    /// Do not inject/ensure Jade identity front matter
    #[arg(long = "no-ensure-front-matter")]
    pub no_ensure_front_matter: bool,

    /// Output format: plain or json-like
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct ReindexArgs {
    /// Limit reindexing to one root id (UUID or short prefix); omit for all
    #[arg(long)]
    pub root: Option<String>,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct RepairArgs {
    /// Root id (UUID or short prefix) for a single-file repair or to scope --all-repairable
    #[arg(long)]
    pub root: Option<String>,

    /// Relative path of the file to repair (requires --root)
    #[arg(long, conflicts_with = "all_repairable")]
    pub path: Option<String>,

    /// Repair every repairable issue across all roots (or --root)
    #[arg(long = "all-repairable")]
    pub all_repairable: bool,

    /// Report what would be repaired without writing files
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct BacklinksArgs {
    /// Wiki page id (UUID or short prefix)
    #[arg(long)]
    pub id: String,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct TopicsArgs {
    /// Filter to a single root id (UUID or short prefix)
    #[arg(long)]
    pub root: Option<String>,

    /// Maximum topics to show (0 = unlimited)
    #[arg(long)]
    pub limit: Option<usize>,

    /// Number of topics to skip
    #[arg(long, default_value_t = 0)]
    pub offset: usize,

    /// Print only the count of topics
    #[arg(long)]
    pub count: bool,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

#[derive(Debug, Args)]
pub struct SyncthingArgs {
    /// Root id (UUID or short prefix)
    #[arg(long)]
    pub root: String,

    /// Output format: plain, csv, json, or ndjson
    #[arg(long, value_enum)]
    pub format: Option<ListFormat>,
}

pub fn run(command: WikiCommand, globals: &Globals) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    match command {
        WikiCommand::Roots(args) => roots::run(&db, args, globals),
        WikiCommand::List(args) => list::run(&db, args, globals),
        WikiCommand::Search(args) => search::run(&db, args, globals),
        WikiCommand::Get(args) => get::run(&db, args, globals),
        WikiCommand::Read(args) => read::run(&db, args, globals),
        WikiCommand::Create(args) => create::run(&db, args, globals),
        WikiCommand::Write(args) => write::run(&db, args, globals),
        WikiCommand::Reindex(args) => reindex::run(&db, args, globals),
        WikiCommand::Repair(args) => repair::run(&db, args, globals),
        WikiCommand::Backlinks(args) => backlinks::run(&db, args, globals),
        WikiCommand::Topics(args) => topics::run(&db, args, globals),
        WikiCommand::Syncthing(args) => syncthing::run(&db, args, globals),
    }
}
