# Jade CLI cheat sheet

Global: `--db <path>`, `--json`, `--format plain|csv|json|ndjson`, `--pretty`,
`--view compact|full`, `--fields id,title,due_at` (dotted paths allowed),
`--no-truncate`, `-v` / `--version`.

- JSON is **compact single-line by default**; add `--pretty` to indent.
- `--view compact` (default) flattens objects (e.g. task tags are strings, wiki
  hits flatten `page` + `absolute_path`); `--view full` emits full domain objects.
- Errors with `--json` go to **stderr** as `{"error":"…"}` and exit 1.
- IDs accept unique **short hex prefixes** (≥4 chars, case/hyphen-insensitive).
- Rich help: `jade help`, `jade <topic…> help`; machine schema: `jade schema`
  or `jade help --json`.
- Prefer a **local** DB. Do not use `--db /mnt/c/...` to share the Windows Jade
  file from WSL — use `jade sync` instead.

## Tasks

```text
jade tasks list [--status …] [--tag …] [--query "milk|bread"] [--due today|this-week|overdue|upcoming]
                [--due-before <when>] [--due-after <when>] [--sort due|status|title|updated|created]
                [--desc] [--limit n] [--offset n] [--count] [--ids-only] [--long]
jade tasks get --id <id> [--json]
jade tasks add "<title>" [--due today|tomorrow|next-monday|first-monday-next-month|RFC3339|…]
               [--stdin | -d "<desc>"] [-t tag] [--repeat "0 9 * * 1-5"] [--json]
jade tasks update --id <id>[,<id>…] [--title …] [--status inactive|active|complete]
                  [--due …] [--stdin | -d …] [--add-tag name] [--remove-tag name]
                  [--tag name… | --clear-tags] [--repeat cron|none] [--dry-run] [--json]
jade tasks delete --id <id>[,<id>…] [--dry-run] [--json]
jade tasks history [--id <id>] [--limit n] [--offset n] [--type created|updated|deleted]
                   [--after-seq n] [--origin <value>] [--full] [--latest-seq] [--json]
jade tasks latest-seq [--json]
```

- New tasks start `inactive`; `--due` defaults to today at configured `end_of_day`.
- `tasks list --tag` is **OR** across tags; `--query` terms joined by `|` are **OR**.
- `--tag` replaces all tags; `--add-tag` / `--remove-tag` are incremental;
  `--clear-tags` removes all. Batch `--id` accepts repeated or comma-separated ids.
- Completing a recurring task spawns the next occurrence; JSON includes `"spawned"`
  (object for one task, inside each array item for batches).
- History compact omits `payload.task`; use `--full` or `--view full` to include it.
- Delete is a tombstone (`deleted_at`); `--dry-run` resolves/validates only.

## Tags

```text
jade tags list [--limit n] [--offset n] [--count] [--ids-only] [--view compact|full]
jade tags add <name>        # alias: jade tags ensure <name>
jade tags delete --id <id>[,<id>…] [--dry-run] [--json]
```

`tags list` includes `task_count`. `tags delete` reports `affected_tasks`.

## Settings

```text
jade settings get [--show-secrets] [--json]
jade settings set-end-of-day <HH:MM> [--json]
jade settings set-syncthing [--address <url>] [--api-key <key> | --api-key-env VAR | --api-key-stdin | --clear-api-key]
jade settings set-lanes [--inactive true|false] [--active true|false] [--complete true|false]
```

Secrets (Syncthing API key, peer sync token) are masked as `***` unless
`--show-secrets` is passed.

## Wiki

```text
jade wiki roots [--limit n] [--offset n] [--count] [--ids-only]
jade wiki roots add <path> [--label name] [--json]        # reports reindex stats/issues
jade wiki roots remove --id <id> [--json]                 # {"deleted":true,"id":"…"}
jade wiki list [--root <id>] [--tag name]… [--sort date|title|path|mtime] [--desc]
               [--limit n] [--offset n] [--count] [--ids-only] [--abs-path]
jade wiki search <query> [--root <id>] [--tag name]… [--sort score|date|title|path|mtime]
                 [--desc] [--limit n] [--offset n] [--count] [--ids-only] [--abs-path]
jade wiki get --id <id> [--json]
jade wiki read --id <id> [--body-only | --front-matter-only] [--json]
jade wiki create --root <id> --path <rel_path> [--title …] [--tag name]… [--body … | --stdin] [--json]
jade wiki write --id <id> [--content … | --stdin] [--no-ensure-front-matter] [--json]
jade wiki reindex [--root <id>] [--json]
jade wiki repair --root <id> --path <rel_path> [--dry-run] [--json]
jade wiki repair --all-repairable [--root <id>] [--dry-run] [--json]
jade wiki backlinks --id <id> [--json]
jade wiki topics [--root <id>] [--limit n] [--offset n] [--count]
jade wiki syncthing --root <id> [--json]
```

- `wiki list` / `wiki search --tag` are **AND** across tags (page must have all).
- `wiki search` defaults to `--limit 20`; use `--limit 0` for unlimited.
- JSON page/hit/content outputs include `absolute_path`; compact search hits
  flatten page fields (`id`, `root_id`, `title`, `rel_path`, tags, score…).
- Wiki files are the source of truth; Jade indexes metadata/search caches.

## Peer sync (tasks only)

```text
jade sync init [--name "laptop"] [--json]
jade sync status [--show-token] [--json]
jade sync config [--enabled true|false] [--bind <addr>] [--token <secret> | --token-env VAR | --token-stdin | --generate-token] [--show-token]
jade sync token [--json]
jade sync pair <url> --token <secret> | --token-env VAR | --token-stdin [--show-token] [--json]
jade sync unpair --id <peer-id> [--dry-run] [--json]
jade sync now [--json]
jade sync serve [--bind 0.0.0.0:7421] [--token … | --token-env VAR | --token-stdin]
```

LAN or Tailscale. Tokens are masked unless `--show-token` (or config
`--generate-token`) is used. Desktop: **⋯ → Peer sync**. See `docs/sync.md`.

## Update

```text
jade update --check
jade update --check --json
jade update [-y|--yes]
```

Detects AUR / `.deb` / CLI script / AppImage / Windows and updates that channel.
Unknown installs can opt into `scripts/install-cli.sh` with confirmation.

## Discovery

```text
jade schema [--pretty]     # clap-derived command/flag tree + conventions
jade help --json [--pretty]
jade help | jade tasks help | jade tasks update tags help
```

## Dev shortcuts (this repo)

```text
just cli help
just cli tasks list --json
cargo run -p jade-cli -- tasks list --json
```
