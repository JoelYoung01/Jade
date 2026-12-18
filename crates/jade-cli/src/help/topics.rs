pub fn lookup(key: &str) -> Option<&'static str> {
    match key {
        "" => Some(ROOT),
        "update" => Some(UPDATE),
        "tasks" => Some(TASKS),
        "tasks list" => Some(TASKS_LIST),
        "tasks add" => Some(TASKS_ADD),
        "tasks update" => Some(TASKS_UPDATE),
        "tasks update status" => Some(TASKS_UPDATE_STATUS),
        "tasks update due" => Some(TASKS_UPDATE_DUE),
        "tasks update title" => Some(TASKS_UPDATE_TITLE),
        "tasks update description" => Some(TASKS_UPDATE_DESCRIPTION),
        "tasks update tags" => Some(TASKS_UPDATE_TAGS),
        "tasks delete" => Some(TASKS_DELETE),
        "tasks history" => Some(TASKS_HISTORY),
        "wiki" => Some(WIKI),
        "wiki roots" => Some(WIKI_ROOTS),
        "wiki list" => Some(WIKI_LIST),
        "wiki search" => Some(WIKI_SEARCH),
        _ => None,
    }
}

const ROOT: &str = "\
Jade — local-first personal toolkit (CLI)

USAGE
  jade <feature> <verb> [options]
  jade help [topic…]
  jade <topic…> help

FEATURES
  tasks    Task tracking CRUD
  wiki     Filesystem markdown wiki index
  sync     LAN peer sync for tasks
  update   Check / install Jade updates for this install

GLOBAL OPTIONS
  --db <path>   Use a specific SQLite database (default: app data dir)
  --json        Machine-readable JSON output where applicable
  -v, --version Print version and exit
  -h, --help    Clap help for the current command
  help          Rich topic help (this system)

EXAMPLES
  jade tasks list
  jade tasks add \"Buy milk\" --due tomorrow --tag errands
  jade tasks update --id <uuid> --status active
  jade tasks delete --id <uuid>
  jade tasks history --id <uuid>
  jade wiki roots
  jade wiki roots add ./notes
  jade wiki list
  jade wiki search \"recipes\"
  jade sync status
  jade update --check

HELP TOPICS
  jade help
  jade update help
  jade tasks help
  jade tasks add help
  jade tasks update help
  jade tasks update status help
  jade tasks update due help
  jade tasks update title help
  jade tasks update description help
  jade tasks update tags help
  jade tasks delete help
  jade tasks history help
  jade wiki help
  jade wiki roots help
  jade wiki list help
  jade wiki search help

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
  list      List non-deleted tasks (ordered by due date)
  add       Create a new task
  update    Partially update an existing task
  delete    Soft-delete a task
  history   Show the task event log (newest first)

EXAMPLES
  jade tasks list
  jade tasks add \"Ship CLI\" --due next-monday
  jade tasks update --id <uuid> --status complete
  jade tasks delete --id <uuid>
  jade tasks history --id <uuid>

See also: jade tasks list help | add help | update help | delete help | history help
";

const TASKS_LIST: &str = "\
jade tasks list — list tasks

PURPOSE
  Print all non-deleted tasks ordered by due_at ascending.

USAGE
  jade tasks list [--format <plain|csv|json>] [--db <path>]

OPTIONS
  --format <plain|csv|json>   Output format (default: plain)
  --json                      Same as --format json (global flag)
  --db <path>                 Override database path

OUTPUT
  plain   Table columns: ID, STATUS, DUE, TITLE, REPEAT, TAGS
  csv     Header + rows: id,status,due_at,title,description,repeat_cron,tags
          (tags joined with ';')
  json    Pretty-printed JSON array of tasks

EXAMPLES
  jade tasks list
  jade tasks list --format csv
  jade tasks list --format json
  jade tasks list --db ./tmp/jade.db

COMMON ERRORS
  (none typical) — empty DB prints \"(no tasks)\" in plain mode
";

const TASKS_ADD: &str = "\
jade tasks add — create a task

PURPOSE
  Insert a new task. New tasks always start as status=inactive.

USAGE
  jade tasks add <title> [options]

ARGUMENTS
  <title>       Required task title (non-empty after trim)

OPTIONS
  -d, --description <text>   Optional description
  --due <value>              Due datetime (default: next whole local hour)
  -t, --tag <name>           Tag name (repeatable)
  --repeat <cron>            5-field POSIX cron (e.g. \"0 9 * * 1-5\")
  --json                     Print created task as JSON
  --db <path>                Override database path

DUE VALUES
  tomorrow                   Tomorrow, keeping a rounded time-of-day
  next-monday                Following Monday (skips today if Monday)
  <RFC3339>                  e.g. 2026-07-21T15:00:00-05:00
  YYYY-MM-DDTHH:MM[:SS]      Interpreted as local time
  YYYY-MM-DD                 Local noon on that date

EXAMPLES
  jade tasks add \"Buy milk\"
  jade tasks add \"Buy milk\" --due tomorrow --tag errands
  jade tasks add \"Review PR\" -d \"Check tests\" --due 2026-07-22T09:00
  jade tasks add \"Standup\" --due 2026-07-22T09:00 --repeat \"0 9 * * 1-5\"

COMMON ERRORS
  title is required          Empty / whitespace-only title
  invalid due date …         Unrecognized --due value
  invalid cron schedule …    Bad --repeat expression
";

const TASKS_UPDATE: &str = "\
jade tasks update — partial update

PURPOSE
  Change one or more fields on one or more existing tasks in a single command.
  At least one field flag is required.

USAGE
  jade tasks update --id <uuid>[,<uuid>…] [field options]

OPTIONS
  --id <uuid>                Required task id; repeat or comma-separate for batch
  --title <text>             Replace title
  -d, --description <text>   Replace description (empty string clears it)
  --status <value>           inactive | active | complete
  --due <value>              tomorrow | next-monday | absolute datetime
  -t, --tag <name>           Replace tags with the given tag(s); repeatable
  --clear-tags               Remove all tags (cannot be combined with --tag)
  --repeat <cron|none>       5-field cron, or none to clear
  --json                     Print updated task as JSON (array when batching)
  --db <path>                Override database path

FIELD HELP
  jade tasks update status help
  jade tasks update due help
  jade tasks update title help
  jade tasks update description help
  jade tasks update tags help

EXAMPLES
  jade tasks update --id <uuid> --status active
  jade tasks update --id <uuid> --due next-monday --title \"Buy oat milk\"
  jade tasks update --id <uuid> --description \"\"
  jade tasks update --id <uuid> --tag errands --tag urgent
  jade tasks update --id <uuid> --clear-tags
  jade tasks update --id <uuid> --repeat \"0 9 * * *\"
  jade tasks update --id <uuid> --repeat none
  jade tasks update --id <uuid1> --id <uuid2> --status active

COMMON ERRORS
  no fields to update        No field flags provided
  task not found: …          Unknown or already-deleted id
  title is required          --title was empty/whitespace
  invalid status: …          Bad --status value
  invalid cron schedule …    Bad --repeat expression
";

const TASKS_UPDATE_STATUS: &str = "\
jade tasks update --status — change task status

PURPOSE
  Move a task between the Inactive / Active / Complete lanes.

USAGE
  jade tasks update --id <uuid> --status <value>

ALLOWED VALUES
  inactive    Backlog / not started
  active      Currently in progress
  complete    Finished

STRUCTURE
  --status expects exactly one of the values above (snake_case, lowercase).
  It can be combined with other update flags in the same invocation.

EXAMPLES
  jade tasks update --id 11111111-1111-1111-1111-111111111111 --status active
  jade tasks update --id <uuid> --status complete --json

COMMON ERRORS
  invalid status: foo        Value not in the allowed set
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_DUE: &str = "\
jade tasks update --due — reschedule a task

PURPOSE
  Change when a task is due. Presets set the calendar date relative to today
  (keeping the task's local time-of-day). Absolute values replace due_at outright.

USAGE
  jade tasks update --id <uuid> --due <value>

ALLOWED VALUES
  tomorrow                   Tomorrow (relative to today), keep local time-of-day
  next-monday                Next Monday after today (if today is Monday, jump a week)
  <RFC3339>                  Absolute instant, e.g. 2026-07-21T15:00:00Z
  YYYY-MM-DDTHH:MM[:SS]      Absolute local datetime
  YYYY-MM-DD                 Absolute local date at noon

EXAMPLES
  jade tasks update --id <uuid> --due tomorrow
  jade tasks update --id <uuid> --due next-monday
  jade tasks update --id <uuid> --due 2026-08-01T12:00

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
  jade tasks update --id <uuid> --title <text>

EXAMPLES
  jade tasks update --id <uuid> --title \"Buy oat milk\"

COMMON ERRORS
  title is required          Empty / whitespace-only title
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_DESCRIPTION: &str = "\
jade tasks update --description — set or clear description

PURPOSE
  Replace the optional description. Pass an empty string to clear it.

USAGE
  jade tasks update --id <uuid> --description <text>
  jade tasks update --id <uuid> -d <text>

EXAMPLES
  jade tasks update --id <uuid> --description \"Check dairy aisle\"
  jade tasks update --id <uuid> --description \"\"

COMMON ERRORS
  task not found: …          Unknown or deleted id
";

const TASKS_UPDATE_TAGS: &str = "\
jade tasks update --tag / --clear-tags — edit tags

PURPOSE
  Replace a task's tags with the given names, creating tags as needed.
  Pass --clear-tags to remove all tags without adding new ones.

USAGE
  jade tasks update --id <uuid> --tag <name> [--tag <name> …]
  jade tasks update --id <uuid> --clear-tags

NOTES
  --tag replaces the full tag set (it does not append to existing tags).
  --clear-tags cannot be combined with --tag.
  Both flags may be combined with other update fields and batch --id values.

EXAMPLES
  jade tasks update --id <uuid> --tag errands
  jade tasks update --id <uuid> -t errands -t urgent
  jade tasks update --id <uuid> --clear-tags
  jade tasks update --id <uuid1> --id <uuid2> --tag shared

COMMON ERRORS
  cannot be used with '--tag'   --clear-tags and --tag both provided
  task not found: …             Unknown or deleted id
";

const TASKS_DELETE: &str = "\
jade tasks delete — soft-delete a task

PURPOSE
  Tombstone a task (sets deleted_at). It disappears from list and the board
  but remains in the database for future sync.

USAGE
  jade tasks delete --id <uuid> [--json] [--db <path>]

OPTIONS
  --id <uuid>     Required task id
  --json          Print {\"deleted\":true,\"id\":\"…\"}
  --db <path>     Override database path

EXAMPLES
  jade tasks delete --id <uuid>
  jade tasks delete --id <uuid> --json

COMMON ERRORS
  task not found: …          Unknown id or already deleted
";

const TASKS_HISTORY: &str = "\
jade tasks history — task event log

PURPOSE
  Show append-only events for task mutations (created, updated, deleted),
  newest first. Useful for auditing status changes and other edits.

USAGE
  jade tasks history [--id <uuid>] [--limit <n>] [--json] [--db <path>]

OPTIONS
  --id <uuid>     Filter to a single task (omit for all tasks)
  --limit <n>     Max events to return (default: 50)
  --json          Pretty-printed JSON array of events
  --db <path>     Override database path

OUTPUT (default)
  Table columns: WHEN, TASK, TYPE, CHANGES
  Updated events summarize field changes as field: old -> new.

EXAMPLES
  jade tasks history
  jade tasks history --id <uuid>
  jade tasks history --id <uuid> --limit 10 --json

NOTES
  Events are written for creates, updates (including status / due / tags /
  repeat), deletes, and recurring spawn creates (payload includes spawned_from).
  Each event has a monotonic seq (replication cursor), an origin (default
  local), and a full task snapshot under payload.task for sync/UI apply.
  Updated events nest field diffs under payload.changes.
";

const WIKI: &str = "\
jade wiki — filesystem markdown wiki

PURPOSE
  Index one or more local folders of markdown files. Files (with YAML front
  matter) are the source of truth; Jade stores location metadata + a search
  cache in SQLite.

USAGE
  jade wiki <verb> [options]

VERBS
  roots     List / add / remove wiki root folders
  list      List indexed pages
  search    Search pages by title, path, or tags

EXAMPLES
  jade wiki roots add ~/Notes/wiki
  jade wiki list
  jade wiki search recipes

NOTES
  Syncthing is optional and not required. Prefer pointing at the wiki
  subdirectory you care about, even if it lives inside a larger sync share.
";

const WIKI_ROOTS: &str = "\
jade wiki roots — manage wiki root folders

USAGE
  jade wiki roots [--format plain|csv|json]
  jade wiki roots add <path> [--label <name>]
  jade wiki roots remove --id <uuid>

EXAMPLES
  jade wiki roots
  jade wiki roots add ./notes --label Notes
  jade wiki roots remove --id <uuid>
";

const WIKI_LIST: &str = "\
jade wiki list — list indexed wiki pages

USAGE
  jade wiki list [--root <uuid>] [--format plain|csv|json]

EXAMPLES
  jade wiki list
  jade wiki list --root <uuid> --json
";

const WIKI_SEARCH: &str = "\
jade wiki search — search indexed wiki pages

USAGE
  jade wiki search <query> [--format plain|csv|json]

EXAMPLES
  jade wiki search \"project ideas\"
  jade wiki search recipes --json
";
