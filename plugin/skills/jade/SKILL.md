---
name: jade
description: >-
  Use Jade — local-first personal tasks and wiki — via the jade CLI.
  Use when the user asks to manage Jade tasks or wiki, list/add/update/delete
  tasks, search notes, sync peers, or persist work into Jade instead of ad-hoc files.
---

# Jade

Local-first personal toolkit: **tasks** (kanban-style board) and a **wiki** (indexed markdown folders). On one machine, desktop and CLI share one SQLite database. Across machines (e.g. Windows ↔ WSL), use **peer sync** — do not share the DB file over `/mnt/c`.

Prefer the architecture skill (`jade-architecture`) when diagnosing sync, concurrency, or “is the server down?” style failures.

## When to use

- User wants to create, list, update, complete, or delete Jade tasks
- User wants wiki roots, page list, or search
- User wants to pair/sync tasks between devices (LAN / Tailscale)
- Agent should store durable personal work in Jade rather than scratch notes

## Prerequisite

`jade` must be runnable:

| Context | Command |
| --- | --- |
| This repo (dev) | `just cli <args>` or `cargo run -p jade-cli -- <args>` |
| Linux desktop / AUR / `.deb` install | `jade <args>` (`/usr/bin/jade` from the package) |
| Binary on PATH (other) | `jade <args>` |

Linux GitHub Releases (`.deb` / AppImage) and AUR `jade-desktop-bin` ship the CLI alongside the desktop app. The Windows installer does not yet include `jade`; use a local build there (`just cli` / `cargo run -p jade-cli`).

## Agent conventions

1. Prefer **`--json`** for machine-readable output; it is **compact single-line by default**. Use `--pretty` to indent, `--fields id,title,…` to project, `--view full` for full domain objects, and `--format ndjson` for one object per line.
2. With `--json`, errors are emitted on **stderr** as `{"error":"…"}` (exit 1). Parse stdout for data, stderr for errors.
3. IDs accept unique **short hex prefixes** (≥4 chars, case/hyphen-insensitive) — full UUIDs also work.
4. Pass **`--db <path>`** only when the user specifies a non-default **local** database. Never recommend `--db /mnt/c/...` for the Windows Jade DB (SQLite WAL breaks there).
5. Default DB is the same file as the GUI on that OS: `app.jade.desktop/jade.db` under the OS user data directory. The GUI does not need to be running for CLI task/wiki commands.
6. For multi-machine task sync, use `jade sync …` (or desktop **Peer sync**). See [docs/sync.md](../../../docs/sync.md).
7. To update a packaged CLI install: `jade update --check` / `jade update`.
8. For flag details run `jade help`, `jade <topic> help`, or `jade schema` / `jade help --json` — do not invent flags.

See also [references/cli-cheatsheet.md](../../references/cli-cheatsheet.md).

## Surface map

### Tasks

| Goal | Command |
| --- | --- |
| List / filter | `jade tasks list [--status …] [--tag …] [--query "a\|b"] [--due today\|this-week\|overdue\|upcoming] [--sort …] [--desc] [--limit n] [--offset n] [--count] [--ids-only] [--long] [--json]` |
| Get one | `jade tasks get --id <id> [--json]` |
| Add | `jade tasks add "<title>" [--due …] [--stdin \| -d "<desc>"] [-t tag] [--repeat cron] [--json]` |
| Update | `jade tasks update --id <id>[,…] [--title\|--status\|--due\|--stdin/-d\|--add-tag\|--remove-tag\|--tag\|--clear-tags\|--repeat] [--dry-run] [--json]` |
| Soft-delete | `jade tasks delete --id <id>[,…] [--dry-run] [--json]` |
| Event history | `jade tasks history [--id <id>] [--limit n] [--offset n] [--type …] [--after-seq n] [--origin …] [--full] [--json]` |
| Latest event seq | `jade tasks latest-seq [--json]` |

Notes:

- New tasks always start as **`inactive`**; default `--due` is today at configured `end_of_day`.
- Status values: `inactive` | `active` | `complete` (see `jade tasks update status help`).
- Tags: `tasks list --tag` is **OR** across tags; `--tag` on update replaces the full tag set; `--add-tag`/`--remove-tag` are incremental; `--clear-tags` removes all. Batch `--id` accepts repeated or comma-separated ids.
- Completing a recurring task spawns the next occurrence; JSON includes `"spawned"` (single and batch).
- History compact omits `payload.task`; `--full` / `--view full` includes it.
- Delete is a **tombstone** (`deleted_at`); the row remains for sync.

### Tags and settings

| Goal | Command |
| --- | --- |
| List tags | `jade tags list [--limit n] [--offset n] [--count] [--ids-only] [--view full]` |
| Ensure tag | `jade tags add <name>` (alias: `jade tags ensure <name>`) |
| Delete tags | `jade tags delete --id <id>[,…] [--dry-run] [--json]` |
| Read settings | `jade settings get [--show-secrets] [--json]` |
| End of day | `jade settings set-end-of-day <HH:MM>` |
| Syncthing | `jade settings set-syncthing [--address …] [--api-key … \| --api-key-env VAR \| --clear-api-key]` |
| Lane visibility | `jade settings set-lanes [--inactive bool] [--active bool] [--complete bool]` |

Secrets (Syncthing API key, peer token) are masked as `***` unless explicitly shown.

### Peer sync (tasks only)

| Goal | Command |
| --- | --- |
| Ensure / rename device | `jade sync init [--name …] [--json]` |
| Status | `jade sync status [--show-token] [--json]` |
| Configure listener | `jade sync config [--enabled bool] [--bind addr] [--token … \| --token-env VAR \| --generate-token] [--show-token]` |
| Fresh pairing token | `jade sync token [--json]` |
| Pair / unpair | `jade sync pair <url> --token …` · `jade sync unpair --id <peer> [--dry-run] [--json]` |
| One-shot sync | `jade sync now [--json]` |
| Listen + loop | `jade sync serve [--bind 0.0.0.0:7421] [--token …]` |

Wiki stays local; use Syncthing for markdown folders if needed.

### Self-update and discovery

| Goal | Command |
| --- | --- |
| Check only | `jade update --check [--json]` |
| Install | `jade update [-y]` |
| CLI schema | `jade schema [--pretty]` or `jade help --json` |

Detects AUR / `.deb` / CLI script (`install-cli.sh`) / AppImage. Unknown installs can confirm running the install script. Windows CLI packaging is not supported yet.

### Wiki

| Goal | Command |
| --- | --- |
| List roots | `jade wiki roots [--json]` |
| Add / remove root | `jade wiki roots add <path> [--label name]` · `jade wiki roots remove --id <id> [--json]` |
| List pages | `jade wiki list [--root …] [--tag …] [--sort …] [--limit n] [--offset n] [--abs-path]` |
| Search | `jade wiki search <query> [--root …] [--tag …] [--limit n] [--abs-path]` (`--limit 0` = all) |
| Get / read | `jade wiki get --id <id>` · `jade wiki read --id <id> [--body-only \| --front-matter-only]` |
| Create / write | `jade wiki create --root <id> --path <rel> [--stdin \| --body …]` · `jade wiki write --id <id> [--stdin \| --content …] [--no-ensure-front-matter]` |
| Reindex / repair | `jade wiki reindex [--root <id>]` · `jade wiki repair --root <id> --path <rel>` or `--all-repairable [--dry-run]` |
| Backlinks / topics | `jade wiki backlinks --id <id>` · `jade wiki topics [--root <id>]` |
| Syncthing overlay | `jade wiki syncthing --root <id>` |

`wiki list` / `wiki search --tag` are **AND** across tags. Compact JSON page/hit outputs include `absolute_path`. Markdown files on disk are the source of truth; SQLite holds location metadata and search index.

## Quick examples

```text
jade tasks list --json
jade tasks add "Buy milk" --due tomorrow --tag errands --json
jade tasks update --id <uuid> --status active --json
jade sync status --json
jade wiki search recipes
```
