pub fn lookup(key: &str) -> Option<&'static str> {
    match key {
        "" => Some(ROOT),
        "update" => Some(UPDATE),
        "tasks" => Some(TASKS),
        "tasks list" => Some(TASKS_LIST),
        "tasks add" => Some(TASKS_ADD),
        "tasks get" => Some(TASKS_GET),
        "tasks latest-seq" => Some(TASKS_LATEST_SEQ),
        "tasks update" => Some(TASKS_UPDATE),
        "tasks update status" => Some(TASKS_UPDATE_STATUS),
        "tasks update due" => Some(TASKS_UPDATE_DUE),
        "tasks update title" => Some(TASKS_UPDATE_TITLE),
        "tasks update description" => Some(TASKS_UPDATE_DESCRIPTION),
        "tasks update tags" => Some(TASKS_UPDATE_TAGS),
        "tasks update repeat" => Some(TASKS_UPDATE_REPEAT),
        "tasks delete" => Some(TASKS_DELETE),
        "tasks history" => Some(TASKS_HISTORY),
        "wiki" => Some(WIKI),
        "wiki roots" => Some(WIKI_ROOTS),
        "wiki roots add" => Some(WIKI_ROOTS_ADD),
        "wiki roots remove" => Some(WIKI_ROOTS_REMOVE),
        "wiki list" => Some(WIKI_LIST),
        "wiki search" => Some(WIKI_SEARCH),
        "wiki get" => Some(WIKI_GET),
        "wiki read" => Some(WIKI_READ),
        "wiki create" => Some(WIKI_CREATE),
        "wiki write" => Some(WIKI_WRITE),
        "wiki reindex" => Some(WIKI_REINDEX),
        "wiki repair" => Some(WIKI_REPAIR),
        "wiki backlinks" => Some(WIKI_BACKLINKS),
        "wiki topics" => Some(WIKI_TOPICS),
        "wiki syncthing" => Some(WIKI_SYNCTHING),
        "sync" => Some(SYNC),
        "sync init" => Some(SYNC_INIT),
        "sync status" => Some(SYNC_STATUS),
        "sync config" => Some(SYNC_CONFIG),
        "sync token" => Some(SYNC_TOKEN),
        "sync pair" => Some(SYNC_PAIR),
        "sync unpair" => Some(SYNC_UNPAIR),
        "sync now" => Some(SYNC_NOW),
        "sync serve" => Some(SYNC_SERVE),
        "tags" => Some(TAGS),
        "tags list" => Some(TAGS_LIST),
        "tags add" => Some(TAGS_ADD),
        "tags delete" => Some(TAGS_DELETE),
        "settings" => Some(SETTINGS),
        "settings get" => Some(SETTINGS_GET),
        "settings set-end-of-day" => Some(SETTINGS_SET_END_OF_DAY),
        "settings set-syncthing" => Some(SETTINGS_SET_SYNCTHING),
        "settings set-lanes" => Some(SETTINGS_SET_LANES),
        "schema" => Some(SCHEMA),
        _ => None,
    }
}

const KEYS: &[&str] = &[
    "",
    "update",
    "tasks",
    "tasks list",
    "tasks add",
    "tasks get",
    "tasks latest-seq",
    "tasks update",
    "tasks update status",
    "tasks update due",
    "tasks update title",
    "tasks update description",
    "tasks update tags",
    "tasks update repeat",
    "tasks delete",
    "tasks history",
    "wiki",
    "wiki roots",
    "wiki roots add",
    "wiki roots remove",
    "wiki list",
    "wiki search",
    "wiki get",
    "wiki read",
    "wiki create",
    "wiki write",
    "wiki reindex",
    "wiki repair",
    "wiki backlinks",
    "wiki topics",
    "wiki syncthing",
    "sync",
    "sync init",
    "sync status",
    "sync config",
    "sync token",
    "sync pair",
    "sync unpair",
    "sync now",
    "sync serve",
    "tags",
    "tags list",
    "tags add",
    "tags delete",
    "settings",
    "settings get",
    "settings set-end-of-day",
    "settings set-syncthing",
    "settings set-lanes",
    "schema",
];

#[must_use]
pub fn keys() -> &'static [&'static str] {
    KEYS
}

/// Suggest matching topic keys for an unknown help topic (prefix and sibling matches).
#[must_use]
pub fn suggest(key: &str) -> Vec<&'static str> {
    let needle = key.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let parent = needle.rsplit_once(' ').map(|(parent, _)| parent);
    let mut out: Vec<&'static str> = Vec::new();
    for &topic in keys() {
        if topic.is_empty() {
            continue;
        }
        let prefix_match = topic.starts_with(&needle) || needle.starts_with(topic);
        let sibling_match = parent.is_some_and(|p| {
            topic.starts_with(p)
                && topic.as_bytes().get(p.len()) == Some(&b' ')
                && !topic[p.len() + 1..].contains(' ')
        });
        if (prefix_match || sibling_match) && !out.contains(&topic) {
            out.push(topic);
        }
    }
    out.truncate(12);
    out
}

const ROOT: &str = "\
Jade — local-first personal toolkit (CLI)

USAGE
  jade <feature> <verb> [options]
  jade help [topic…]
  jade <topic…> help
  jade schema | jade help --json

FEATURES
  tasks      Task tracking CRUD, event history, short-ID prefixes
  tags       Tag list / add / delete
  wiki       Filesystem markdown wiki index, search, editing
  sync       LAN peer sync for tasks
  settings   Read/update GUI-shared settings
  update     Check / install Jade updates for this install
  schema     Machine-readable CLI command/flag schema (clap)

GLOBAL OPTIONS
  --db <path>              SQLite database path (default: app data dir)
  --json                   JSON output (same as --format json)
  --format <fmt>           plain | csv | json | ndjson (default: plain)
  --pretty                 Pretty-print JSON output
  --view <compact|full>    JSON detail level (default: compact)
  --fields <a,b.c>         Keep only these JSON fields (dotted paths allowed)
  --no-truncate            Do not truncate long text in human-readable output
  -v, --version            Print version and exit
  -h, --help               Clap help for the current command
  help                     Rich topic help (this system)

OUTPUT CONVENTIONS
  JSON is compact single-line by default; add --pretty for indentation.
  --view full emits full domain objects (compact = core fields + tag names).
  Errors in JSON mode go to stderr as {\"error\":\"…\"} with exit status 1.
  IDs accept unique short hex prefixes (≥4 chars, case/hyphen insensitive).

EXAMPLES
  jade tasks list --status active --due this-week
  jade tasks add \"Buy milk\" --due tomorrow --tag errands
  jade tasks update --id <id> --status active
  jade tasks get --id <id>
  jade tasks delete --id <id>
  jade tasks history --id <id>
  jade wiki roots add ./notes
  jade wiki list
  jade wiki search \"recipes\"
  jade sync status
  jade update --check

HELP TOPICS
  jade help
  jade update help
  jade tasks help
  jade tasks list help
  jade tasks add help
  jade tasks get help
  jade tasks latest-seq help
  jade tasks update help
  jade tasks update status help
  jade tasks update due help
  jade tasks update title help
  jade tasks update description help
  jade tasks update tags help
  jade tasks update repeat help
  jade tasks delete help
  jade tasks history help
  jade wiki help
  jade wiki roots help
  jade wiki roots add help
  jade wiki roots remove help
  jade wiki list help
  jade wiki search help
  jade wiki get help
  jade wiki read help
  jade wiki create help
  jade wiki write help
  jade wiki reindex help
  jade wiki repair help
  jade wiki backlinks help
  jade wiki topics help
  jade wiki syncthing help
  jade sync help
  jade sync init help
  jade sync status help
  jade sync config help
  jade sync token help
  jade sync pair help
  jade sync unpair help
  jade sync now help
  jade sync serve help
  jade tags help
  jade tags list help
  jade tags add help
  jade tags delete help
  jade settings help
  jade settings get help
  jade settings set-end-of-day help
  jade settings set-syncthing help
  jade settings set-lanes help
  jade schema help

NOTES
  The GUI does not need to be running. The CLI opens the same SQLite file
  as the desktop app (app.jade.desktop/jade.db under your user data dir).
";

const UPDATE: &str = "\
jade update — check and install Jade updates

PURPOSE
  Detect how this `jade` binary was installed (AUR, .deb, AppImage, …),
  compare against that channel's latest version, and optionally install.

USAGE
  jade update [--check] [--yes|-y] [--json]

OPTIONS
  --check     Report only; do not download or install
  -y, --yes   Skip confirmation (AUR: yay --noconfirm)
  --json      Machine-readable status

OUTPUT
  --json redirects subprocess stdout to stderr and emits one final JSON
  object on stdout.

CHANNELS
  aur         yay -S --needed jade-desktop-bin
  deb         Download GitHub .deb and sudo dpkg -i
  cliScript   Re-extract jade from release .deb (install-cli.sh installs)
  appImage    Download a new AppImage beside the current one
  windows     Not supported for CLI yet (desktop updater / Releases)
  unknown     Prompt to run scripts/install-cli.sh (with confirmation)

EXAMPLES
  jade update --check
  jade update --check --json
  jade update -y

NOTES
  Script installs write PREFIX/share/jade/install-method so updates stay on that channel.
  Prefer a local DB + peer sync across machines; do not share jade.db over /mnt/c.
";

const TASKS: &str = "\
jade tasks — task tracking

USAGE
  jade tasks <verb> [options]
  jade tasks help
  jade tasks <verb> help

VERBS
  list        List tasks with filters, sorting, paging
  get         Show one task
  add         Create a new task
  update      Partially update one or more tasks
  delete      Soft-delete one or more tasks
  history     Show the task event log (newest first)
  latest-seq  Print the latest task-event seq (polling cursor)

FIELD HELP
  jade tasks update status help
  jade tasks update due help
  jade tasks update title help
  jade tasks update description help
  jade tasks update tags help
  jade tasks update repeat help

EXAMPLES
  jade tasks list --status active
  jade tasks add \"Ship CLI\" --due next-monday
  jade tasks get --id <id>
  jade tasks update --id <id> --status complete
  jade tasks delete --id <id>
  jade tasks history --id <id>

NOTES
  --id options accept a UUID or unique short hex prefix (≥4 chars,
  case/hyphen insensitive). See `jade help` for global output flags.
";

const TASKS_LIST: &str = "\
jade tasks list — list tasks

PURPOSE
  Print non-deleted tasks (filtered, sorted, paged) in the chosen format.

USAGE
  jade tasks list [options]

FILTERS
  --status <value>          inactive | active | complete (repeatable, comma-separated)
  --tag <name>              Only tasks with any listed tag (repeatable, case-insensitive)
  --query <terms>           Case-insensitive substring over title/description/tags;
                            terms joined with | are OR'd (e.g. milk|bread)
  --due <bucket>            today | this-week | overdue | upcoming
  --due-before <when>       Only tasks due strictly before <when>
  --due-after <when>        Only tasks due strictly after <when>
                            (<when> accepts date/RFC3339 and due presets)

SORT / PAGE / DISPLAY
  --sort <key>              due (default) | status | title | updated | created
  --desc                    Reverse sort order
  --limit <n>               Maximum tasks to return
  --offset <n>              Number of tasks to skip (default 0)
  --count                   Print only the number of matching tasks
  --ids-only                Print only task UUIDs
  --long                    Show full description lines under each row

FORMAT
  --format plain|csv|json|ndjson   Output format (overrides global --format)
  --json                           Same as --format json
  --view compact|full              JSON detail (default: compact)
  --fields <a,b.c>                 Project JSON fields (dotted paths allowed)
  --pretty                         Indent JSON
  --no-truncate                    Disable text truncation in plain output
  --db <path>                      Override database path

OUTPUT
  plain   ID (short 8-char prefix), STATUS, DUE, TITLE, REPEAT, TAGS;
          description preview lines (full lines with --long)
  csv     id,status,due_at,title,description,repeat_cron,tags
  json    Task array (compact by default; full objects with --view full);
          --count returns {\"count\": n}
  ndjson  One compact task object per line

EXAMPLES
  jade tasks list
  jade tasks list --status active --due this-week
  jade tasks list --tag errands --query milk|bread
  jade tasks list --sort updated --desc --limit 10 --offset 20
  jade tasks list --count --json
  jade tasks list --ids-only
  jade tasks list --long
  jade tasks list --format csv
  jade tasks list --format ndjson --fields id,title,due_at
";

const TASKS_ADD: &str = "\
jade tasks add — create a task

PURPOSE
  Insert a new task. New tasks start as status=inactive.
  --due defaults to today at the configured end_of_day setting
  (see `jade settings get`), not the next whole hour.

USAGE
  jade tasks add <title> [options]

ARGUMENTS
  <title>       Required task title (non-empty after trim)

OPTIONS
  --stdin                    Read the description from stdin (conflicts with -d)
  -d, --description <text>   Optional description (conflicts with --stdin)
  --due <value>              Due value (default: today at end_of_day)
  -t, --tag <name>           Tag name (repeatable)
  --repeat <cron>            5-field POSIX cron (e.g. \"0 9 * * 1-5\")
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json                     Same as --format json (use --view full for all fields)
  --pretty / --fields / --db       Global output flags

DUE VALUES
  today                      Today at configured end_of_day (default 16:00 local)
  tomorrow                   Tomorrow at the next whole local hour
  next-monday                Following Monday at the next whole local hour
                             (skips today if today is Monday)
  first-monday-next-month    First Monday of next month at the next whole local hour
  <RFC3339>                  e.g. 2026-07-21T15:00:00-05:00
  YYYY-MM-DDTHH:MM[:SS]      Interpreted as local time
  YYYY-MM-DD                 Local noon on that date

EXAMPLES
  jade tasks add \"Buy milk\"
  jade tasks add \"Buy milk\" --due tomorrow --tag errands
  jade tasks add \"Review PR\" -d \"Check tests\" --due 2026-07-22T09:00
  jade tasks add \"Standup\" --due today --repeat \"0 9 * * 1-5\"
  printf 'Long notes' | jade tasks add \"Buy milk\" --stdin

COMMON ERRORS
  title is required          Empty / whitespace-only title
  invalid due date …         Unrecognized --due value
  invalid cron schedule …    Bad --repeat expression
";

const TASKS_GET: &str = "\
jade tasks get — show one task

PURPOSE
  Look up a single non-deleted task by id and print all fields.

USAGE
  jade tasks get --id <id> [--json] [--db <path>]

OPTIONS
  --id <id>          Task id (UUID or unique short hex prefix, ≥4 chars)
  --json             Print task as JSON (compact; use --view full for domain object)
  --format plain|csv|json|ndjson   Global output format
  --pretty / --fields / --db       Global output flags

OUTPUT
  plain   Labeled fields: ID, Title, Status, Due, Repeat, Tags, Created,
          Updated, Description
  csv     Standard task row: id,status,due_at,title,description,repeat_cron,tags
  json    Task object

EXAMPLES
  jade tasks get --id 11111111
  jade tasks get --id <uuid> --json --view full

COMMON ERRORS
  task not found: …             Unknown or deleted id
  task id prefix '…' is too short
  ambiguous task id prefix '…' matches: …
";

const TASKS_LATEST_SEQ: &str = "\
jade tasks latest-seq — latest task event cursor

PURPOSE
  Print the highest task_events seq (0 when the log is empty). Useful as a
  replication / sync polling cursor.

USAGE
  jade tasks latest-seq [--json] [--db <path>]

OPTIONS
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json          Emit JSON: {\"latest_seq\": <n>}
  --db <path>     Override database path

OUTPUT
  plain   <seq> number
  csv     Header latest_seq + value
  json    {\"latest_seq\": <n>}
  ndjson  {\"latest_seq\": <n>}

EXAMPLES
  jade tasks latest-seq
  jade tasks latest-seq --json
  jade tasks history --latest-seq
";

const TASKS_UPDATE: &str = "\
jade tasks update — partial update

PURPOSE
  Change one or more fields on one or more existing tasks in a single command.
  At least one field flag is required.

USAGE
  jade tasks update --id <id>[,<id>…] [field options]

OPTIONS
  --id <id>                  Required task id; repeat or comma-separate for batch;
                             UUID or unique short hex prefix (≥4 chars)
  --stdin                    Read new description from stdin (empty/whitespace
                             clears it; conflicts with --description)
  --title <text>             Replace title
  -d, --description <text>   Replace description (empty string clears it)
  --status <value>           inactive | active | complete
  --due <value>              today | tomorrow | next-monday |
                             first-monday-next-month | absolute datetime
  -t, --tag <name>           Replace tags with the given tag(s); repeatable
  --add-tag <name>           Add tags without removing existing ones; repeatable
  --remove-tag <name>        Remove specific tags (case-insensitive); repeatable
  --clear-tags               Remove all tags (conflicts with other tag flags)
  --repeat <cron|none>       5-field cron, or none to clear
  --dry-run                  Validate/preview intended changes without writing
  --json                     Print updated task(s) as JSON (array when batching)
  --db <path>                Override database path

FIELD HELP
  jade tasks update status help
  jade tasks update due help
  jade tasks update title help
  jade tasks update description help
  jade tasks update tags help
  jade tasks update repeat help

EXAMPLES
  jade tasks update --id <id> --status active
  jade tasks update --id <id> --due next-monday --title \"Buy oat milk\"
  jade tasks update --id <id> --description \"\"
  printf 'Long notes' | jade tasks update --id <id> --stdin
  jade tasks update --id <id> --add-tag urgent --remove-tag errands
  jade tasks update --id <id> --tag errands --tag urgent
  jade tasks update --id <id> --clear-tags
  jade tasks update --id <id> --repeat \"0 9 * * *\"
  jade tasks update --id <id> --dry-run --json
  jade tasks update --id <id1> --id <id2> --status active

OUTPUT
  Completing an active recurring task spawns the next occurrence; JSON
  output then includes a \"spawned\" task object alongside the updated task.
  With --dry-run, JSON has dry_run=true and a changes diff {old,new} map.

COMMON ERRORS
  no fields to update        No field flags provided
  task not found: …          Unknown or already-deleted id
  ambiguous task id prefix … Short prefix matches multiple tasks
  title cannot be empty      --title was empty/whitespace
  invalid status: …          Bad --status value
  invalid cron schedule …    Bad --repeat expression
";

const TASKS_UPDATE_STATUS: &str = "\
jade tasks update --status — change task status

PURPOSE
  Move a task between the Inactive / Active / Complete lanes.

USAGE
  jade tasks update --id <id> --status <value>

ALLOWED VALUES
  inactive    Backlog / not started
  active      Currently in progress
  complete    Finished

STRUCTURE
  --status expects exactly one of the values above (snake_case, lowercase).
  It can be combined with other update flags in the same invocation.
  Completing an active recurring task spawns its next occurrence; JSON output
  includes the new task under \"spawned\".

EXAMPLES
  jade tasks update --id 11111111 --status active
  jade tasks update --id <id> --status complete --json

COMMON ERRORS
  invalid status: foo        Value not in the allowed set
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_DUE: &str = "\
jade tasks update --due — reschedule a task

PURPOSE
  Change when a task is due. Presets move the calendar date relative to today
  while keeping the task's local time-of-day. Absolute values replace due_at.

USAGE
  jade tasks update --id <id> --due <value>

ALLOWED VALUES
  today                      Today, keeping the task's local time-of-day
  tomorrow                   Tomorrow, keeping local time-of-day
  next-monday                Next Monday after today (skips today if Monday)
  first-monday-next-month    First Monday of next month
  <RFC3339>                  Absolute instant, e.g. 2026-07-21T15:00:00Z
  YYYY-MM-DDTHH:MM[:SS]      Absolute local datetime
  YYYY-MM-DD                 Absolute local date at noon

EXAMPLES
  jade tasks update --id <id> --due today
  jade tasks update --id <id> --due tomorrow
  jade tasks update --id <id> --due next-monday
  jade tasks update --id <id> --due first-monday-next-month
  jade tasks update --id <id> --due 2026-08-01T12:00

NOTES
  Presets are absolute relative to today (idempotent), matching desktop
  reschedule / quick-select behavior. Time-of-day comes from the current due_at.

COMMON ERRORS
  invalid due date …         Unrecognized format
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_TITLE: &str = "\
jade tasks update --title — rename a task

PURPOSE
  Replace the task title. Must be non-empty after trimming whitespace.

USAGE
  jade tasks update --id <id> --title <text>

EXAMPLES
  jade tasks update --id <id> --title \"Buy oat milk\"

COMMON ERRORS
  title cannot be empty      Empty / whitespace-only title
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_DESCRIPTION: &str = "\
jade tasks update --description — set or clear description

PURPOSE
  Replace the optional description. Pass an empty string to clear it, or
  use --stdin to read a potentially multi-line description from stdin
  (empty/whitespace stdin also clears it). The two flags conflict.

USAGE
  jade tasks update --id <id> [--description <text> | --stdin]
  jade tasks update --id <id> -d <text>

EXAMPLES
  jade tasks update --id <id> --description \"Check dairy aisle\"
  jade tasks update --id <id> --description \"\"
  printf 'Line one\\nLine two' | jade tasks update --id <id> --stdin

COMMON ERRORS
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_TAGS: &str = "\
jade tasks update --tag / --add-tag / --remove-tag / --clear-tags — edit tags

PURPOSE
  Replace, add, or remove tags on one or more tasks, creating tags as needed.

USAGE
  jade tasks update --id <id> --tag <name> [--tag <name> …]
  jade tasks update --id <id> --add-tag <name> [--remove-tag <name> …]
  jade tasks update --id <id> --clear-tags

NOTES
  --tag replaces the full tag set (it does not append to existing tags).
  --add-tag and --remove-tag are incremental, repeatable, case-insensitive,
  and combinable with each other; they conflict with --tag and --clear-tags.
  --clear-tags removes all tags and conflicts with every other tag flag.
  All flags may be combined with other update fields and batch --id values.

EXAMPLES
  jade tasks update --id <id> --tag errands
  jade tasks update --id <id> -t errands -t urgent
  jade tasks update --id <id> --add-tag urgent --remove-tag errands
  jade tasks update --id <id> --clear-tags
  jade tasks update --id <id1> --id <id2> --add-tag shared

COMMON ERRORS
  cannot be used with '--tag'   Conflicting tag flags provided
  task not found: …             Unknown or deleted id
";

const TASKS_UPDATE_REPEAT: &str = "\
jade tasks update --repeat — set or clear recurrence

PURPOSE
  Attach or clear a 5-field POSIX cron repeat schedule on a task.
  Completing an active recurring task spawns the next occurrence.

USAGE
  jade tasks update --id <id> --repeat <cron|none>

ALLOWED VALUES
  <cron>       5-field POSIX cron, e.g. \"0 9 * * 1-5\"
  none         Clear the repeat schedule (one-off task)

EXAMPLES
  jade tasks update --id <id> --repeat \"0 9 * * *\"
  jade tasks update --id <id> --repeat none

COMMON ERRORS
  invalid cron schedule …    Bad cron expression
  task not found: …          Unknown or deleted id
";

const TASKS_DELETE: &str = "\
jade tasks delete — soft-delete tasks

PURPOSE
  Tombstone tasks (set deleted_at). They disappear from list and the board
  but remain in the database for future sync.

USAGE
  jade tasks delete --id <id>[,<id>…] [--dry-run] [--json] [--db <path>]

OPTIONS
  --id <id>          Required; repeat or comma-separate for batch;
                     UUID or unique short hex prefix (≥4 chars)
  --dry-run          Resolve and validate ids without deleting
  --json             JSON output (details below)
  --format plain|csv|json|ndjson   Global output format
  --db <path>        Override database path

OUTPUT (--json)
  Single id: {\"deleted\": true, \"id\": \"…\"}
  Batch:     JSON array of those objects
  With --dry-run: {\"dry_run\": true, \"deleted\": false, \"id\": \"…\"}

EXAMPLES
  jade tasks delete --id 11111111
  jade tasks delete --id <uuid> --json
  jade tasks delete --id <id1>,<id2> --dry-run

COMMON ERRORS
  task not found: …             Unknown id or already deleted
  ambiguous task id prefix …    Prefix matches multiple tasks
";

const TASKS_HISTORY: &str = "\
jade tasks history — task event log

PURPOSE
  Show append-only events for task mutations (created, updated, deleted),
  newest first by default. Useful for auditing status changes and other edits.

USAGE
  jade tasks history [options]

OPTIONS
  --id <id>             Filter to a single task (UUID or unique short prefix;
                        also finds deleted tasks via event snapshots)
  --limit <n>           Max events to return (default: 50)
  --offset <n>          Skip the first N events (default: 0)
  --type <type>         Filter by event type: created | updated | deleted
                        (repeatable, comma-separated)
  --after-seq <n>       Only events with seq > N, oldest first (polling cursor)
  --origin <value>      Exact event origin match (device id or \"local\")
  --full                Include full event payloads (payload.task snapshot)
  --latest-seq          Print only the latest event seq and exit
  --format plain|csv|json|ndjson   Output format (overrides global --format)
  --view compact|full   JSON detail: compact omits payload.task; --view full
                        (or --full) includes payload.task snapshot
  --json                Same as --format json
  --pretty              Indent JSON
  --db <path>           Override database path

OUTPUT
  plain   Table columns: WHEN, TASK, TYPE, CHANGES
          Updated events summarize changes as field: old -> new.
  csv     seq,id,task_id,event_type,origin,created_at,payload
  json    Event array; compact payload omits payload.task; --view full or
          --full includes the full task snapshot
  ndjson  One event object per line

EXAMPLES
  jade tasks history
  jade tasks history --id <id>
  jade tasks history --type updated --limit 10
  jade tasks history --after-seq 100 --format ndjson
  jade tasks history --origin local --json
  jade tasks history --id <id> --json --view full
  jade tasks history --latest-seq --json

NOTES
  Each event has a monotonic seq (replication cursor), an origin (device id
  or historical \"local\"), and payload data. Created events include
  spawned_from when a recurring task spawned them; updated events nest field
  diffs under payload.changes; --after-seq switches to oldest-first order.
";

const WIKI: &str = "\
jade wiki — filesystem markdown wiki

PURPOSE
  Index one or more local folders of markdown files. Files (with YAML front
  matter) are the source of truth; Jade stores location metadata + a search
  cache in SQLite.

USAGE
  jade wiki <verb> [options]
  jade wiki help
  jade wiki <verb> help

VERBS
  roots      List / add / remove wiki root folders
  list       List indexed pages (filter, sort, page)
  search     Search pages by title, path, tags, or body
  get        Show a page's indexed metadata
  read       Print a page's file content
  create     Create a new markdown page in a root
  write      Replace a page's content
  reindex    Rescan roots and update the index
  repair     Canonicalize YAML front matter (single file or --all-repairable)
  backlinks  List pages linking to a page
  topics     List distinct tags/topics across pages
  syncthing  Show optional Syncthing overlay status for a root

OPTIONS (common)
  --format plain|csv|json|ndjson   Output format
  --json                           Same as --format json
  --pretty / --fields / --no-truncate / --view   Global output flags
  list/search --abs-path           Show absolute paths in plain/csv output
  JSON page/content outputs include absolute_path.

EXAMPLES
  jade wiki roots add ~/Notes/wiki
  jade wiki list --root <id>
  jade wiki search recipes --limit 5
  jade wiki get --id <id>
  jade wiki read --id <id>
  printf 'Body' | jade wiki create --root <id> --path notes/new.md --stdin
  jade wiki reindex
  jade wiki repair --all-repairable --dry-run

NOTES
  Syncthing is optional and never required. Prefer pointing at the wiki
  subdirectory you care about, even if it lives inside a larger sync share.
  Root/page ids accept unique short hex prefixes (≥4 chars).
";

const WIKI_ROOTS: &str = "\
jade wiki roots — manage wiki root folders

USAGE
  jade wiki roots [--limit <n>] [--offset <n>] [--count] [--ids-only]
                  [--format plain|csv|json|ndjson]
  jade wiki roots add <path> [--label <name>]
  jade wiki roots remove --id <id>
  jade wiki roots help

SUBCOMMANDS
  add      Register a folder and run the initial reindex
  remove   Soft-delete a root by id (accepts short hex prefixes)

LIST OPTIONS
  --limit <n>     Max roots (0 = unlimited)
  --offset <n>    Roots to skip
  --count         Print only the root count
  --ids-only      Print only root ids
  --format <fmt>  plain | csv | json | ndjson
  --json          Same as --format json

EXAMPLES
  jade wiki roots
  jade wiki roots add ./notes --label Notes
  jade wiki roots remove --id <id> --json

NOTES
  `add` reports initial reindex stats and any front-matter issues.
  `remove --json` returns {\"deleted\": true, \"id\": \"…\"}.
";

const WIKI_ROOTS_ADD: &str = "\
jade wiki roots add — register a wiki folder

PURPOSE
  Add a local folder as a wiki root and immediately reindex its markdown
  files. Reports initial reindex stats (scanned, upserted, missing, issues)
  and any front-matter issues found.

USAGE
  jade wiki roots add <path> [--label <name>] [--json] [--db <path>]

ARGUMENTS
  <path>        Absolute or relative directory path (must exist)

OPTIONS
  --label <name>   Optional display label
  --json           Print {\"root\": {...}, \"reindex\": {...}} JSON
                   including reindex stats/issues (global flag; --format
                   can also be passed before `add`)
  --db <path>      Override database path

OUTPUT
  plain   \"added wiki root <id>  <label>  <path>\" plus reindex stats line
          and one issue line per problem (repairable/unrepairable)
  json    {\"root\": {...}, \"reindex\": {scanned,upserted,missing,issues}}

EXAMPLES
  jade wiki roots add ./notes --label Notes
  jade wiki roots add ~/Notes/wiki --json

COMMON ERRORS
  wiki root already exists …
  wiki root path is not a directory …
";

const WIKI_ROOTS_REMOVE: &str = "\
jade wiki roots remove — soft-delete a wiki root

USAGE
  jade wiki roots remove --id <id> [--json] [--db <path>]

OPTIONS
  --id <id>     Wiki root id (UUID or unique short hex prefix, ≥4 chars)
  --json        Print {\"deleted\": true, \"id\": \"…\"} (global --format can
                also be passed before `remove`)
  --db <path>   Override database path

EXAMPLES
  jade wiki roots remove --id 11111111
  jade wiki roots remove --id <uuid> --json

COMMON ERRORS
  wiki root not found: …
  ambiguous wiki root id prefix …
";

const WIKI_LIST: &str = "\
jade wiki list — list indexed wiki pages

USAGE
  jade wiki list [--root <id>] [--tag <name>]… [--sort <key>] [--desc]
                 [--limit <n>] [--offset <n>] [--count] [--ids-only]
                 [--abs-path] [--format plain|csv|json|ndjson]

OPTIONS
  --root <id>      Filter to a single root (UUID or short prefix)
  --tag, -t <name> Filter by tag (repeatable, case-insensitive; page must have all)
  --sort <key>     date (default) | title | path | mtime
  --desc           Reverse sort order
  --limit <n>      Max pages (0 = unlimited)
  --offset <n>     Pages to skip
  --count          Print only the count
  --ids-only       Print only page ids
  --abs-path       Show absolute path instead of rel_path in plain/csv
  --format <fmt>   plain (default) | csv | json | ndjson
  --json           Same as --format json
  --fields … / --pretty / --no-truncate   Global output flags

OUTPUT
  plain   ID, TITLE, TAGS, REL_PATH (ABSOLUTE_PATH with --abs-path)
  csv     id,root_id,title,rel_path,tags (+ absolute_path with --abs-path)
  json    Compact page objects include id, root_id, title, rel_path, tags,
          absolute_path; --view full emits full WikiPage + absolute_path
  ndjson  One page object per line

EXAMPLES
  jade wiki list
  jade wiki list --root <id> --json
  jade wiki list --tag recipes --sort title
  jade wiki list --abs-path --format csv
  jade wiki list --limit 10 --offset 10
";

const WIKI_SEARCH: &str = "\
jade wiki search — search indexed wiki pages

PURPOSE
  Search page titles, paths, tags, and body text. Exact matches and related
  fields rank first. An empty query lists recent pages.

USAGE
  jade wiki search <query> [--root <id>] [--tag <name>]…
                    [--sort <key>] [--desc] [--limit <n>] [--offset <n>]
                    [--count] [--ids-only] [--abs-path]
                    [--format plain|csv|json|ndjson]

ARGUMENTS
  <query>       Search terms (may be empty to list recent pages)

OPTIONS
  --root <id>      Filter to a single root (UUID or short prefix)
  --tag, -t <name> Filter by tag (repeatable, case-insensitive; page must have all)
  --sort <key>     score (default) | date | title | path | mtime
  --desc           Reverse sort order
  --limit <n>      Max hits (default: --limit 20; use --limit 0 for unlimited)
  --offset <n>     Hits to skip
  --count          Print only the hit count
  --ids-only       Print only page ids
  --abs-path       Show absolute paths in plain/csv output
  --format <fmt>   plain (default) | csv | json | ndjson
  --json           Same as --format json
  --fields … / --pretty / --no-truncate   Global output flags

OUTPUT
  plain   Each hit includes page.id, title, reason, path, and snippet
  csv     score,kind,title,rel_path,reason,snippet (+ absolute_path with --abs-path)
  json    Compact hits: id, root_id, rel_path, absolute_path, title, tags,
          score, kind, reason, snippet. --view full emits full hits with page.
  ndjson  One hit per line

EXAMPLES
  jade wiki search \"project ideas\"
  jade wiki search recipes --limit 5
  jade wiki search recipes --limit 0
  jade wiki search recipes --tag dinner --json --fields id,title,score
";

const WIKI_GET: &str = "\
jade wiki get — show page metadata

PURPOSE
  Show the indexed metadata for one non-deleted page (without reading the
  file body). Plain and JSON output include absolute_path.

USAGE
  jade wiki get --id <id> [--json] [--db <path>]

OPTIONS
  --id <id>       Page id (UUID or unique short hex prefix, ≥4 chars)
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json          Print page object as JSON (includes absolute_path)
  --pretty        Pretty-print JSON
  --db <path>     Override database path

OUTPUT
  plain   Labeled metadata: id, title, root_id, rel_path, absolute_path,
          tags, summary, date_added, mtime, indexed_at, created_at, updated_at
  csv     id,root_id,title,rel_path,absolute_path,tags,summary,date_added
  json    Compact page includes absolute_path; --view full emits full WikiPage
          plus absolute_path

EXAMPLES
  jade wiki get --id 11111111
  jade wiki get --id <uuid> --json

COMMON ERRORS
  wiki page not found: …
  ambiguous wiki page id prefix …
";

const WIKI_READ: &str = "\
jade wiki read — print a wiki page file

PURPOSE
  Read the markdown file from disk and show its content. JSON returns the
  WikiPageContent object including page, absolute_path, content, front_matter,
  body, and front_matter_issues.

USAGE
  jade wiki read --id <id> [--body-only | --front-matter-only]
                 [--json] [--db <path>]

OPTIONS
  --id <id>               Page id (UUID or unique short hex prefix, ≥4 chars)
  --body-only             Print only the parsed markdown body
  --front-matter-only     Print only the parsed front matter
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json                  JSON WikiPageContent (always has absolute_path)
  --pretty                Pretty-print JSON
  --db <path>             Override database path

OUTPUT
  plain   Full file content (or body / front matter with the *-only flags)
  csv     id,title,absolute_path,body (or body / front_matter columns)
  json    {page, absolute_path, content, front_matter, body, front_matter_issues}
          With flags: {\"body\": ...} or {\"front_matter\": ...}

EXAMPLES
  jade wiki read --id <id>
  jade wiki read --id <id> --body-only
  jade wiki read --id <id> --front-matter-only --json
";

const WIKI_CREATE: &str = "\
jade wiki create — create a markdown page

PURPOSE
  Create a new `.md` file under a wiki root with identity front matter
  (id + title), create parent directories as needed, and index it.

USAGE
  jade wiki create --root <id> --path <rel_path> [--title <title>]
                   [--tag <name>]… [--body <text> | --stdin] [--json]

OPTIONS
  --root <id>         Wiki root id (UUID or unique short prefix)
  --path <rel_path>   Relative path under the root; `.md` appended if missing
  --title <title>     Front-matter title (default: file stem)
  --tag, -t <name>    Add front-matter tag (repeatable)
  --body <text>       Inline body text (conflicts with --stdin)
  --stdin             Read body text from stdin (conflicts with --body)
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json              Print page JSON (compact includes absolute_path;
                      --view full returns full WikiPageContent)
  --db <path>         Override database path

OUTPUT
  plain   \"created wiki page <id>\" + title + absolute_path
  json    Page object including id, rel_path, absolute_path, tags, title
          (--view full: WikiPageContent with content/body/front_matter)

EXAMPLES
  jade wiki create --root <id> --path notes/hello.md --title \"Hello\"
  printf 'Body text' | jade wiki create --root <id> --path notes/hello.md --stdin
  jade wiki create --root <id> --path notes/hello --tag idea --json

COMMON ERRORS
  file already exists: …
  rel_path is required
  rel_path must not contain '..'
  wiki root is disabled
";

const WIKI_WRITE: &str = "\
jade wiki write — replace a page's content

PURPOSE
  Overwrite a wiki page's markdown file and reindex it. By default Jade
  ensures identity front matter (`id`, `title`) in the written content.

USAGE
  jade wiki write --id <id> [--content <text> | --stdin]
                  [--no-ensure-front-matter] [--json]

OPTIONS
  --id <id>                 Page id (UUID or unique short hex prefix, ≥4 chars)
  --content <text>          Inline replacement content (conflicts with --stdin)
  --stdin                   Read replacement content from stdin
  --no-ensure-front-matter  Do not inject/ensure id/title front matter
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json                    Print page JSON (compact includes absolute_path;
                            --view full returns full WikiPageContent)
  --db <path>               Override database path

OUTPUT
  plain   \"updated wiki page <id>\" + absolute_path
  json    Page object including absolute_path (--view full: WikiPageContent)

EXAMPLES
  jade wiki write --id <id> --content \"# Updated\\n\\nBody\"
  printf '# Updated\\n' | jade wiki write --id <id> --stdin
  jade wiki write --id <id> --stdin --json

COMMON ERRORS
  one of --content or --stdin is required …
  wiki page not found: …
  failed to read/write …
";

const WIKI_REINDEX: &str = "\
jade wiki reindex — rescan roots and refresh the index

PURPOSE
  Reindex one root or all enabled roots: scans markdown files, upserts page
  metadata/search cache, marks missing files, and reports front-matter issues.

USAGE
  jade wiki reindex [--root <id>] [--json] [--db <path>]

OPTIONS
  --root <id>   Reindex only this root (UUID or short prefix; default: all)
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json        Print stats object JSON
  --db <path>   Override database path

OUTPUT
  plain   scanned/upserted/missing/issues counts plus one issue line per issue
  json    {scanned, upserted, missing, issues: [WikiIndexIssue]}
          Issue fields: root_id, rel_path, absolute_path, kind, field, message,
          line, column, repairable, repair_label
  csv     Issue rows: root_id,rel_path,absolute_path,kind,field,message,line,
          column,repairable,repair_label

EXAMPLES
  jade wiki reindex
  jade wiki reindex --root <id>
  jade wiki reindex --json

COMMON ERRORS
  wiki root missing on disk: …
";

const WIKI_REPAIR: &str = "\
jade wiki repair — canonicalize YAML front matter

PURPOSE
  Rewrite a page's YAML header into Jade's canonical form, coercing known
  mismatches (string tags/references, scalar title, invalid id) or replacing
  unreadable YAML while preserving the body, then reindex. Can repair one
  file or every repairable issue found by reindex.

USAGE
  jade wiki repair --root <id> --path <rel_path> [--dry-run]
  jade wiki repair --all-repairable [--root <id>] [--dry-run]
  (both accept --format plain|csv|json|ndjson)

OPTIONS
  --root <id>         Root id (UUID or short prefix); required with --path,
                      optional scope for --all-repairable
  --path <rel_path>   Relative path of the file under the root
                      (conflicts with --all-repairable)
  --all-repairable    Repair every repairable issue across roots (or --root)
  --dry-run           Report what would/would not be repaired without writing
  --format <fmt>      plain (default) | csv | json | ndjson
  --json              Same as --format json
  --db <path>         Override database path

OUTPUT
  plain   \"would repair <path>: <message>\" / \"nothing to repair in <path>\"
          / \"repaired <path>\" / \"failed to repair <path>: <error>\"
  json    Single repair entry object (or array with --all-repairable) with
          root_id, rel_path, absolute_path, repaired, dry_run, repairable,
          repair_label, message, error, plus page fields
  csv     root_id,rel_path,absolute_path,repaired,dry_run,repairable,
          repair_label,message,error

EXAMPLES
  jade wiki repair --root <id> --path notes/broken.md
  jade wiki repair --root <id> --path notes/broken.md --dry-run --json
  jade wiki repair --all-repairable --dry-run
  jade wiki repair --all-repairable --root <id> --json

COMMON ERRORS
  specify --root <id> --path <rel_path> or --all-repairable
  --root is required with --path
  wiki file not found: …
  wiki root is disabled
";

const WIKI_BACKLINKS: &str = "\
jade wiki backlinks — pages linking to a wiki page

PURPOSE
  List pages whose body links to the given page by rel_path, title, or stem.

USAGE
  jade wiki backlinks --id <id> [--format plain|csv|json|ndjson]

OPTIONS
  --id <id>       Target page id (UUID or unique short hex prefix)
  --format <fmt>  plain (default) | csv | json | ndjson
  --json          Same as --format json
  --pretty / --fields / --no-truncate / --db   Global flags

OUTPUT
  plain   Source page ID, TITLE, REL_PATH, TARGET_RAW, ABSOLUTE_PATH
  csv     id,title,rel_path,target_raw,absolute_path
  json    Compact entries: id, root_id, title, rel_path, target_raw,
          absolute_path; --view full emits {page, target_raw} + absolute_path

EXAMPLES
  jade wiki backlinks --id <id>
  jade wiki backlinks --id <id> --json
";

const WIKI_TOPICS: &str = "\
jade wiki topics — list distinct wiki topics/tags

PURPOSE
  Collect unique tags (topics) across indexed pages with page counts,
  sorted alphabetically.

USAGE
  jade wiki topics [--root <id>] [--limit <n>] [--offset <n>] [--count]
                   [--format plain|csv|json|ndjson]

OPTIONS
  --root <id>     Limit to pages under one root
  --limit <n>     Max topics (0 = unlimited)
  --offset <n>    Topics to skip
  --count         Print only the topic count
  --format <fmt>  plain (default) | csv | json | ndjson
  --json          Same as --format json
  --db <path>     Override database path

OUTPUT
  plain   NAME, COUNT table (\"(no wiki topics)\" when empty)
  csv     name,count
  json    Array of {name, count}

EXAMPLES
  jade wiki topics
  jade wiki topics --root <id> --json
  jade wiki topics --count
";

const WIKI_SYNCTHING: &str = "\
jade wiki syncthing — optional Syncthing status overlay

PURPOSE
  Report whether a wiki root sits under a Syncthing folder. Uses the
  Syncthing address/API key from `jade settings` when configured, and also
  detects `.stfolder` markers without the API. Never required for indexing.

USAGE
  jade wiki syncthing --root <id> [--format plain|csv|json|ndjson]

OPTIONS
  --root <id>     Root id (UUID or short prefix); required
  --format <fmt>  plain (default) | csv | json | ndjson
  --json          Same as --format json
  --db <path>     Override database path

OUTPUT
  plain   root label/path, under_syncthing, marker_detected, folder, error
  csv     under_syncthing,marker_detected,folder_id,folder_label,
          folder_path,folder_paused,error
  json    SyncthingStatus: underSyncthing, markerDetected, folder, error

EXAMPLES
  jade wiki syncthing --root <id>
  jade wiki syncthing --root <id> --json
";

const SYNC: &str = "\
jade sync — LAN peer sync for tasks

PURPOSE
  Synchronize task events between Jade databases over HTTP on a LAN or
  Tailscale. Each node keeps its own SQLite DB; peers exchange append-only
  task events with last-write-wins apply. Wiki and settings are not synced.

USAGE
  jade sync <verb> [options]
  jade sync help
  jade sync <verb> help

VERBS
  init      Ensure this database has a device id (and set display name)
  status    Show device id, settings, peers, and last sync status
  config    Update stored peer-sync settings (enabled, bind, token)
  token     Generate a fresh pairing token (not saved)
  pair      Pair with a remote peer (hello + store peer)
  unpair    Remove a stored peer (accepts --dry-run)
  now       One-shot pull/push against all enabled peers
  serve     Listen for peers and periodically sync

NOTES
  The pairing token grants full read/write of task events on the raw LAN;
  prefer Tailscale or localhost+tunnel over open Wi-Fi.
  Prefer local DBs + peer sync across machines; do not share jade.db over /mnt/c.
  Tokens are masked in output unless --show-token is passed.
  See also: jade sync <verb> help
";

const SYNC_INIT: &str = "\
jade sync init — ensure device identity

PURPOSE
  Ensure this database has a stable sync device id. Optionally set or
  update the device's display name.

USAGE
  jade sync init [--name <display_name>] [--json] [--db <path>]

OPTIONS
  --name <text>   Set/update this device's display name
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json          Print device object {device_id, display_name, created_at}
  --db <path>     Override database path

NOTES
  Safe to re-run; without --name an existing name is kept.

OUTPUT
  plain   device_id=… (and display_name=… when non-empty)
  csv     device_id,display_name,created_at
  json    Device object

EXAMPLES
  jade sync init
  jade sync init --name laptop
  jade sync init --name laptop --json
";

const SYNC_STATUS: &str = "\
jade sync status — show device, settings, and peer sync state

PURPOSE
  Print this device's id, stored listener settings, configured peers, and
  each peer's last pull cursor / sync time / error.

USAGE
  jade sync status [--show-token] [--json] [--db <path>]

OPTIONS
  --show-token  Include raw sync/peer tokens in output (otherwise masked)
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json        Print JSON object with device, settings, peers
  --pretty      Pretty-print JSON
  --db <path>   Override database path

OUTPUT
  plain   device_id, display_name, sync_enabled, bind, token=(set|unset),
          peer rows (peer_device_id, base_url, pulled_seq, last_sync, error)
  json    {\"device\": {...}, \"settings\": {enabled,bind,token_set[,token]},
          \"peers\": [...]} (peers include token_set, masked token unless shown)
  csv     peer rows: peer_device_id,base_url,last_pulled_seq,last_push_ack,
          enabled,last_sync_at,last_error,token_set

EXAMPLES
  jade sync status
  jade sync status --json
  jade sync status --show-token --json
";

const SYNC_CONFIG: &str = "\
jade sync config — update peer-sync listener settings

PURPOSE
  Update stored peer_sync settings (shared with the desktop app): whether
  the desktop listens automatically, bind address, and shared token.
  At least one change flag is required.

USAGE
  jade sync config [--enabled <true|false>] [--bind <addr>]
        [--token <secret> | --token-env <VAR> | --token-stdin | --generate-token]
        [--show-token] [--json] [--db <path>]

OPTIONS
  --enabled <bool>     Enable/disable the sync listener (true or false)
  --bind <addr>        Listener bind address (validated SocketAddr)
  --token <secret>     Shared Bearer token
  --token-env <VAR>    Read shared token from environment variable
  --token-stdin        Read shared token from stdin
  --generate-token     Generate and store a fresh random token
  --show-token         Include raw token in output
  --format / --json / --pretty / --db   Global output flags

NOTES
  Token sources are mutually exclusive. Omitted enabled/bind/token values
  keep their stored values. --generate-token reveals the new token.

OUTPUT
  plain   enabled=…, bind=…, token=(set|unset) (raw with --show-token/--generate-token)
  json    {enabled, bind, token_set[, token]}
  csv     enabled,bind,token_set,token

EXAMPLES
  jade sync config --bind 0.0.0.0:7421 --json
  jade sync config --enabled true
  jade sync config --generate-token --json
  printf 'secret' | jade sync config --token-stdin --show-token

COMMON ERRORS
  no changes specified; use --enabled, --bind, --token, ...
  invalid --bind …: expected socket address
  environment variable … is not set
";

const SYNC_TOKEN: &str = "\
jade sync token — generate a fresh pairing token

PURPOSE
  Generate and print a new random shared Bearer token. This does not save
  the token; use `jade sync config --generate-token` or `--token <secret>`
  to store it, and pass the same token to peers.

USAGE
  jade sync token [--json]

OPTIONS
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json          Print {\"token\": \"…\"}
  --pretty        Pretty-print JSON

OUTPUT
  plain   <token>
  csv     token header + value
  json    {\"token\": \"…\"}

EXAMPLES
  jade sync token
  jade sync token --json
";

const SYNC_PAIR: &str = "\
jade sync pair — pair with a remote peer

PURPOSE
  Call the remote peer's /v1/hello endpoint to verify connectivity/token,
  then store or update the peer (keyed by peer_device_id) in this database.

USAGE
  jade sync pair <url> (--token <secret> | --token-env <VAR> | --token-stdin)
                   [--show-token] [--json] [--db <path>]

ARGUMENTS
  <url>            Base URL, e.g. http://192.168.1.10:7421

OPTIONS
  --token <secret> Required unless using env/stdin token source
  --token-env <VAR> Read shared Bearer token from environment variable
  --token-stdin     Read shared Bearer token from stdin
  --show-token      Include raw peer token in output (otherwise masked)
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json            Print stored peer as JSON (token omitted unless --show-token)
  --db <path>       Override database path

OUTPUT
  plain   paired peer_device_id=…, base_url=…, token_set=true (or token=…)
  json    Peer object: peer_device_id, base_url, last_pulled_seq,
          last_push_ack, enabled, token_set[, token], timestamps

EXAMPLES
  jade sync pair http://192.168.1.10:7421 --token abc123
  jade sync pair http://192.168.1.10:7421 --token-env JADE_SYNC_TOKEN --json

NOTES
  Pairing again with the same peer updates its URL/token (useful when a
  WSL host IP changes). Token sources are mutually exclusive.

COMMON ERRORS
  a token is required: use --token, --token-env, or --token-stdin
  --token must not be empty
  environment variable … is not set
  sync request failed: …
";

const SYNC_UNPAIR: &str = "\
jade sync unpair — remove a stored peer

PURPOSE
  Delete a paired peer from this database so sync no longer contacts it.

USAGE
  jade sync unpair --id <peer-id> [--dry-run] [--json] [--db <path>]

OPTIONS
  --id <peer-id>   Peer device id (UUID or unique short hex prefix, ≥4 chars)
  --dry-run        Validate without removing the peer
  --json           Print JSON result
  --format plain|csv|json|ndjson   Global output format
  --db <path>      Override database path

OUTPUT
  plain   \"Unpaired peer <id>\" (or \"Would unpair peer <id> (dry run)\")
  json    {\"deleted\": true, \"id\": \"…\"}
          With --dry-run: {\"dry_run\": true, \"deleted\": false, \"id\": \"…\"}
  csv     id,deleted,dry_run

EXAMPLES
  jade sync unpair --id 11112222
  jade sync unpair --id <peer-uuid> --dry-run
  jade sync unpair --id <peer-uuid> --json

COMMON ERRORS
  peer not found: …
  ambiguous peer id prefix …
";

const SYNC_NOW: &str = "\
jade sync now — one-shot sync with all peers

PURPOSE
  Pull from and push to every enabled peer once, applying remote events
  with last-write-wins semantics.

USAGE
  jade sync now [--json] [--db <path>]

OPTIONS
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json        Print JSON SyncReport
  --pretty      Pretty-print JSON
  --db <path>   Override database path

OUTPUT
  plain   Per peer: pulled / skipped / pushed counts, or ERROR message
  csv     peer_device_id,pulled,pushed,skipped,error
  json    SyncReport object with peers array
  ndjson  One peer result per line

EXAMPLES
  jade sync now
  jade sync now --json
  jade sync now --format csv

NOTES
  With no peers configured, prints a hint to run `jade sync pair`.
";

const SYNC_SERVE: &str = "\
jade sync serve — listen for peers and sync periodically

PURPOSE
  Start the peer-sync HTTP listener and periodically pull → apply → push
  events. Saves effective bind/token into peer_sync settings.

USAGE
  jade sync serve [--bind <addr>]
                  [--token <secret> | --token-env <VAR> | --token-stdin]
                  [--db <path>]

OPTIONS
  --bind <addr>      Bind address (default: stored config or 0.0.0.0:7421)
  --token <secret>   Shared Bearer token (stored config used if omitted;
                     generated and printed to stderr when none exists)
  --token-env <VAR>  Read shared Bearer token from environment variable
  --token-stdin      Read shared Bearer token from stdin
  --db <path>        Override database path

OUTPUT
  Startup banner, bind address, and token are written to stderr.
  With --json/--format json, emits one readiness JSON line to stdout:
  {\"event\":\"listening\", \"url\":\"http://…\", \"device_id\":\"…\",
   \"token_generated\":bool}
  Stop with Ctrl-C.

EXAMPLES
  jade sync serve
  jade sync serve --bind 0.0.0.0:7421 --token abc123
  jade sync serve --token-env JADE_SYNC_TOKEN --json

NOTES
  Pair from another device with:
    jade sync pair http://<this-host>:7421 --token <token>
";

const TAGS: &str = "\
jade tags — tag management

USAGE
  jade tags <verb> [options]
  jade tags help
  jade tags <verb> help

VERBS
  list      List tags with task counts (paging, count, ids-only)
  add       Create a tag if it does not already exist (alias: ensure)
  delete    Delete one or more tags (accepts --dry-run)

EXAMPLES
  jade tags list
  jade tags add urgent
  jade tags delete --id 11111111

NOTES
  Tag ids accept unique short hex prefixes (≥4 chars).
  Tags are also created automatically by task --tag/--add-tag.
";

const TAGS_LIST: &str = "\
jade tags list — list tags with task counts

USAGE
  jade tags list [--limit <n>] [--offset <n>] [--count] [--ids-only]
                 [--format plain|csv|json|ndjson]

OPTIONS
  --limit <n>     Maximum tags to return (default: all)
  --offset <n>    Number of tags to skip (default: 0)
  --count         Print only the total number of tags
  --ids-only      Print only tag ids
  --format <fmt>  plain (default) | csv | json | ndjson
  --json          Same as --format json
  --view compact|full   JSON detail (full adds created_at/updated_at)
  --fields … / --pretty / --no-truncate   Global output flags
  --db <path>     Override database path

OUTPUT
  plain   ID, NAME, TASKS columns; pagination hint when more remain
  csv     id,name,task_count
  json    Items: {id, name, task_count} (plus timestamps with --view full)
          --count returns {\"count\": n}
  ndjson  One item per line

EXAMPLES
  jade tags list
  jade tags list --limit 10 --offset 10
  jade tags list --count --json
  jade tags list --ids-only
";

const TAGS_ADD: &str = "\
jade tags add — create a tag if missing

PURPOSE
  Ensure a tag exists (case-insensitive match) and report its id, name, and
  task count. Alias: `jade tags ensure <name>`.

USAGE
  jade tags add <name> [--json] [--db <path>]

ARGUMENTS
  <name>        Tag name (non-empty after trim)

OPTIONS
  --format plain|csv|json|ndjson   Output format (default: plain)
  --json        Same as --format json
  --pretty      Pretty-print JSON
  --db <path>   Override database path

EXAMPLES
  jade tags add urgent
  jade tags add urgent --json

COMMON ERRORS
  tag name is required
";

const TAGS_DELETE: &str = "\
jade tags delete — delete one or more tags

PURPOSE
  Permanently delete tags by id. All ids are resolved and validated before
  any deletion occurs.

USAGE
  jade tags delete --id <id>[,<id>…] [--dry-run] [--json] [--db <path>]

OPTIONS
  --id <id>       Required; repeat or comma-separate for batch;
                  UUID or unique short hex prefix (≥4 chars)
  --dry-run       Resolve and report without deleting
  --json          JSON output (object for one, array for batch)
  --format plain|csv|json|ndjson   Output format
  --db <path>     Override database path

OUTPUT (--json)
  Single: {\"deleted\": true, \"id\": \"…\", \"name\": \"…\", \"affected_tasks\": n}
  Batch:  JSON array of those objects
  With --dry-run, deleted is false and dry_run is true.

EXAMPLES
  jade tags delete --id 11111111
  jade tags delete --id <id1>,<id2> --dry-run
  jade tags delete --id <uuid> --json

COMMON ERRORS
  tag not found: …
  ambiguous tag id prefix …
";

const SETTINGS: &str = "\
jade settings — read and update shared settings

PURPOSE
  Read or update the same settings table used by the desktop app
  (lane visibility, Syncthing connection, peer sync, end-of-day time).

USAGE
  jade settings <verb> [options]
  jade settings help
  jade settings <verb> help

VERBS
  get                Show current settings
  set-end-of-day     Set local end-of-day time (HH:MM)
  set-syncthing      Update Syncthing address/API key
  set-lanes          Show/hide task lanes

OPTIONS (common)
  --format plain|csv|json|ndjson   Output format
  --json / --pretty / --fields     Global JSON/output flags
  --db <path>        Override database path

NOTES
  Secrets (syncthing API key, peer token) are masked as *** unless
  `settings get --show-secrets` is passed.
";

const SETTINGS_GET: &str = "\
jade settings get — show current settings

USAGE
  jade settings get [--show-secrets] [--format plain|csv|json|ndjson]

OPTIONS
  --show-secrets   Include raw Syncthing API key and peer sync token
  --format <fmt>   plain (default) | csv | json | ndjson
  --json           Same as --format json
  --pretty / --fields / --db    Global output flags

OUTPUT
  JSON keys: lane_visibility {inactive,active,complete},
  syncthing {address,api_key,api_key_set},
  peer_sync {enabled,bind,token,token_set},
  end_of_day {hour,minute}.
  By default api_key/token show \"***\" when set (empty when unset).

EXAMPLES
  jade settings get
  jade settings get --json
  jade settings get --show-secrets --format json
";

const SETTINGS_SET_END_OF_DAY: &str = "\
jade settings set-end-of-day — set local end-of-day time

PURPOSE
  Set the local clock time treated as end of day. Used by `tasks add --due today`
  and desktop quick-add (default: 16:00).

USAGE
  jade settings set-end-of-day <HH:MM> [--json] [--db <path>]

ARGUMENTS
  <HH:MM>       24-hour local time (e.g. 17:30)

OPTIONS
  --json        Print full settings JSON (secrets masked)
  --db <path>   Override database path

OUTPUT
  plain   Confirmation: \"End of day set to HH:MM\"
  json    Full settings object

EXAMPLES
  jade settings set-end-of-day 17:30
  jade settings set-end-of-day 09:00 --json

COMMON ERRORS
  invalid time '…': expected HH:MM
  hour must be between 0 and 23 / minute must be between 0 and 59
";

const SETTINGS_SET_SYNCTHING: &str = "\
jade settings set-syncthing — update Syncthing connection

PURPOSE
  Set the Syncthing GUI/REST address and/or API key used by the optional
  wiki Syncthing overlay (`jade wiki syncthing`). At least one option is
  required; omitted address keeps the existing value.

USAGE
  jade settings set-syncthing [--address <url>]
        [--api-key <key> | --api-key-env <VAR> | --api-key-stdin | --clear-api-key]
        [--json] [--db <path>]

OPTIONS
  --address <url>       GUI/REST base URL (default http://127.0.0.1:8384)
  --api-key <key>       API key literal
  --api-key-env <VAR>   Read API key from environment variable <VAR>
  --api-key-stdin       Read API key from stdin
  --clear-api-key       Clear the stored API key
  --json                Print full settings JSON (secrets masked)
  --db <path>           Override database path

NOTES
  Key source options are mutually exclusive. Confirmation plain output:
  \"Syncthing settings updated (address: …, API key: set|not set)\".

EXAMPLES
  jade settings set-syncthing --address http://127.0.0.1:8384
  jade settings set-syncthing --api-key-env SYNCTHING_KEY
  printf 'secret' | jade settings set-syncthing --api-key-stdin --json
  jade settings set-syncthing --clear-api-key

COMMON ERRORS
  no syncthing settings to update (provide --address or an API key option)
  environment variable … is not set
";

const SETTINGS_SET_LANES: &str = "\
jade settings set-lanes — show/hide task lanes

PURPOSE
  Update which task status lanes are visible in the desktop board.
  At least one lane flag is required; omitted lanes keep their value.
  Defaults: inactive=true, active=true, complete=false.

USAGE
  jade settings set-lanes [--inactive <true|false>]
                          [--active <true|false>]
                          [--complete <true|false>] [--json] [--db <path>]

OPTIONS
  --inactive <bool>   Show the inactive lane
  --active <bool>     Show the active lane
  --complete <bool>   Show the complete lane
  --json              Print full settings JSON (secrets masked)
  --db <path>         Override database path

OUTPUT
  plain   Confirmation with the resulting lane booleans
  json    Full settings object

EXAMPLES
  jade settings set-lanes --complete true
  jade settings set-lanes --inactive false --active true --json

COMMON ERRORS
  no lane changes specified (provide --inactive, --active, or --complete)
  invalid value … for '--inactive <INACTIVE>': expected true/false
";

const SCHEMA: &str = "\
jade schema — machine-readable CLI schema

PURPOSE
  Print the complete command/flag tree derived from clap, for agents and
  tooling. `jade help --json` is equivalent.

USAGE
  jade schema [--pretty] [--db <path>]
  jade help --json [--pretty]

OUTPUT (JSON)
  {
    \"schema_version\": 1,
    \"name\": \"jade\",
    \"version\": \"…\",
    \"about\": \"…\",
    \"long_about\": \"…\",
    \"args\": [ {name, long, short, value_name, required, global, multiple,
               action, default_values, possible_values, help} ],
    \"subcommands\": [ recursive command objects ],
    \"conventions\": {
      default_json_view, formats, short_id_prefixes, error_json_format,
      id_prefixes {min_length, case_insensitive, hyphen_insensitive,
                   ambiguous_lists_up_to}
    }
  }

OPTIONS
  --pretty     Indent JSON
  --db <path>  Accepted global flag (unused by schema output)

NOTES
  Discovery is from `crate::Cli::command()` (clap), so it always matches
  the compiled CLI surface. JSON errors are emitted on stderr as
  {\"error\":\"…\"}.

EXAMPLES
  jade schema
  jade schema --pretty
  jade help --json
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_registered_keys_resolve() {
        for key in keys() {
            assert!(lookup(key).is_some(), "missing topic for key {key:?}");
        }
    }

    #[test]
    fn lookup_and_keys_cover_the_same_topics() {
        for key in [
            "",
            "sync",
            "sync init",
            "sync serve",
            "tasks get",
            "tasks latest-seq",
            "tasks update repeat",
            "wiki roots add",
            "wiki roots remove",
            "wiki create",
            "wiki write",
            "wiki repair",
            "wiki backlinks",
            "wiki topics",
            "wiki syncthing",
            "tags",
            "tags list",
            "tags add",
            "tags delete",
            "settings",
            "settings get",
            "settings set-end-of-day",
            "settings set-syncthing",
            "settings set-lanes",
            "schema",
        ] {
            assert!(lookup(key).is_some(), "lookup failed for {key:?}");
            assert!(keys().contains(&key), "keys missing {key:?}");
        }
    }

    #[test]
    fn suggest_matches_prefix_and_siblings() {
        assert!(suggest("tasks lits")
            .iter()
            .any(|t| t.starts_with("tasks ")));
        assert!(suggest("wiki roo").contains(&"wiki roots"));
        assert!(suggest("syn").contains(&"sync"));
        assert!(suggest("nonsense").is_empty());
    }

    #[test]
    fn required_topics_contain_key_documentation() {
        assert!(lookup("tasks add").unwrap().contains("end_of_day"));
        assert!(lookup("tasks add")
            .unwrap()
            .contains("first-monday-next-month"));
        assert!(lookup("tasks add").unwrap().contains("--stdin"));
        assert!(lookup("tasks list").unwrap().contains("--query"));
        assert!(lookup("tasks list").unwrap().contains("--sort"));
        assert!(lookup("tasks update").unwrap().contains("spawned"));
        assert!(lookup("tasks update").unwrap().contains("--add-tag"));
        assert!(lookup("tasks update").unwrap().contains("--dry-run"));
        assert!(lookup("tasks delete")
            .unwrap()
            .contains("\"deleted\": true"));
        assert!(lookup("tasks history").unwrap().contains("payload.task"));
        assert!(lookup("tasks history").unwrap().contains("--after-seq"));
        assert!(lookup("wiki roots add").unwrap().contains("reindex"));
        assert!(lookup("wiki roots remove")
            .unwrap()
            .contains("\"deleted\": true"));
        assert!(lookup("wiki search").unwrap().contains("limit 20"));
        assert!(lookup("wiki search").unwrap().contains("page.id"));
        assert!(lookup("wiki create").unwrap().contains("--stdin"));
        assert!(lookup("wiki repair").unwrap().contains("--dry-run"));
        assert!(lookup("wiki repair").unwrap().contains("--all-repairable"));
        assert!(lookup("settings get").unwrap().contains("--show-secrets"));
        assert!(lookup("schema").unwrap().contains("schema_version"));
        assert!(lookup("update").unwrap().contains("subprocess stdout"));
    }
}
