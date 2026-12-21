use std::fs;
use std::path::Path;

use assert_cmd::Command;
use chrono::{DateTime, Utc};
use jade_core::{end_of_day_today, first_monday_next_month, push_to_today, EndOfDay};
use predicates::prelude::*;
use serde_json::{json, Value};
use tempfile::TempDir;

fn jade() -> Command {
    Command::cargo_bin("jade").expect("jade binary")
}

fn temp_db() -> (TempDir, String) {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("test.db");
    (dir, path.to_string_lossy().into_owned())
}

fn jade_json(db: &str, args: &[&str]) -> Value {
    let output = jade()
        .args(["--db", db, "--json"])
        .args(args)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    serde_json::from_slice(&output).expect("valid JSON on stdout")
}

fn run_with_stdin(db: &str, args: &[&str], stdin: &str) -> Value {
    let output = jade()
        .args(["--db", db, "--json"])
        .args(args)
        .write_stdin(stdin)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    serde_json::from_slice(&output).expect("valid JSON on stdout")
}

fn add_task(db: &str, title: &str, extra: &[&str]) -> Value {
    let mut cmd = jade();
    cmd.args(["--db", db, "--json", "tasks", "add", title]);
    cmd.args(extra);
    let output = cmd.assert().success().get_output().stdout.clone();
    serde_json::from_slice(&output).expect("task JSON")
}

fn task_id(task: &Value) -> String {
    task["id"].as_str().expect("task id").to_owned()
}

fn parse_due_at(task: &Value) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(task["due_at"].as_str().expect("due_at"))
        .expect("RFC3339 due_at")
        .with_timezone(&Utc)
}

fn write_file(dir: &Path, rel_path: &str, content: &str) {
    let path = dir.join(rel_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(path, content).expect("write file");
}

fn add_wiki_root(db: &str, path: &Path, label: &str) -> Value {
    let path = path.to_string_lossy().into_owned();
    jade_json(db, &["wiki", "roots", "add", &path, "--label", label])
}

fn titles(values: &Value) -> Vec<String> {
    values
        .as_array()
        .expect("array")
        .iter()
        .map(|value| value["title"].as_str().expect("title").to_owned())
        .collect()
}

fn seed_peer(db: &str, peer_id: &str, base_url: &str, token: &str) {
    let db = jade_core::open_db(db).expect("open db");
    let now = Utc::now().to_rfc3339();
    db.connection()
        .execute_batch(&format!(
            "INSERT INTO sync_peers (
                peer_device_id, base_url, token, last_pulled_seq, last_push_ack,
                enabled, last_sync_at, last_error, created_at, updated_at
            ) VALUES (
                '{peer_id}', '{base_url}', '{token}', 0, 0,
                1, NULL, NULL, '{now}', '{now}'
            );"
        ))
        .expect("seed peer");
}

#[test]
fn json_errors_schema_and_help_json() {
    let (_dir, db) = temp_db();

    let missing = jade()
        .args([
            "--db",
            &db,
            "--json",
            "tasks",
            "get",
            "--id",
            "00000000-0000-0000-0000-000000000000",
        ])
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    let missing_text = String::from_utf8_lossy(&missing);
    assert!(missing_text.starts_with("{\"error\":\""));
    let err: Value = serde_json::from_slice(&missing).expect("JSON error on stderr");
    assert!(err["error"]
        .as_str()
        .expect("error message")
        .contains("task not found"));

    let parse_err = jade()
        .args(["--db", &db, "--json", "tasks", "add"])
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    let err: Value = serde_json::from_slice(&parse_err).expect("JSON clap error on stderr");
    assert!(!err["error"].as_str().expect("error message").is_empty());

    for args in [vec!["schema"], vec!["help", "--json"]] {
        let out = jade()
            .args(["--db", &db])
            .args(&args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let schema: Value = serde_json::from_slice(&out).expect("schema JSON");
        assert_eq!(schema["schema_version"], 1);
        assert_eq!(schema["conventions"]["default_json_view"], "compact");
        let names: Vec<&str> = schema["subcommands"]
            .as_array()
            .expect("subcommands")
            .iter()
            .filter_map(|command| command["name"].as_str())
            .collect();
        for feature in [
            "tasks", "tags", "wiki", "sync", "settings", "update", "schema",
        ] {
            assert!(names.contains(&feature), "schema missing feature {feature}");
        }
    }
}

#[test]
fn help_topics_document_surface() {
    let cases: &[(&[&str], &str)] = &[
        (&["sync", "help"], "LAN peer sync"),
        (&["tasks", "update", "repeat", "help"], "--repeat"),
        (&["wiki", "roots", "add", "help"], "reindex"),
        (&["tags", "help"], "jade tags — tag management"),
        (&["settings", "help"], "jade settings — read and update"),
        (&["schema", "help"], "jade schema — machine-readable"),
    ];
    for (args, expected) in cases {
        jade()
            .args(*args)
            .assert()
            .success()
            .stdout(predicate::str::contains(*expected));
    }

    let add_help = jade()
        .args(["tasks", "add", "help"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let add_help = String::from_utf8(add_help).expect("utf8 help");
    assert!(add_help.contains("end_of_day"));
    assert!(add_help.contains("today at end_of_day"));
    assert!(!add_help.contains("default: next whole local hour"));
}

#[test]
fn tasks_get_short_id_and_untruncated_text() {
    let (_dir, db) = temp_db();
    let long_title = "This is a deliberately long task title that exceeds forty characters easily";
    let long_desc = "This is a deliberately long task description that also exceeds the default preview width and should never be truncated when fetched.";

    let added = add_task(
        &db,
        long_title,
        &["-d", long_desc, "--due", "2026-07-22T09:00:00Z"],
    );
    let id = task_id(&added);
    let short = &id[..8];

    let got = jade_json(&db, &["tasks", "get", "--id", short]);
    assert_eq!(got["id"], id);
    assert_eq!(got["title"], long_title);
    assert_eq!(got["description"], long_desc);

    let plain = jade()
        .args(["--db", &db, "tasks", "get", "--id", short])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).expect("utf8");
    assert!(plain.contains(long_title));
    assert!(plain.contains(long_desc));
}

#[test]
fn tasks_list_filters_and_sort() {
    let (_dir, db) = temp_db();

    let t1 = add_task(
        &db,
        "Milk overdue",
        &["--due", "2000-01-01T12:00:00Z", "--tag", "alpha"],
    );
    let t2 = add_task(
        &db,
        "Bread future",
        &["--due", "2099-01-01T12:00:00Z", "--tag", "beta"],
    );
    let t3 = add_task(
        &db,
        "Milk active",
        &["--due", "2099-06-01T12:00:00Z", "--tag", "alpha"],
    );
    let t4 = add_task(
        &db,
        "Complete bread",
        &["--due", "2099-12-01T12:00:00Z", "--tag", "gamma"],
    );
    let t3_id = task_id(&t3);
    let t4_id = task_id(&t4);
    jade_json(
        &db,
        &["tasks", "update", "--id", &t3_id[..8], "--status", "active"],
    );
    jade_json(
        &db,
        &[
            "tasks",
            "update",
            "--id",
            &t4_id[..8],
            "--status",
            "complete",
        ],
    );
    let _ = (t1, t2);

    let active = jade_json(&db, &["tasks", "list", "--status", "active"]);
    assert_eq!(titles(&active), vec!["Milk active"]);

    let complete = jade_json(&db, &["tasks", "list", "--status", "complete"]);
    assert_eq!(titles(&complete), vec!["Complete bread"]);

    let inactive = jade_json(&db, &["tasks", "list", "--status", "inactive"]);
    assert_eq!(titles(&inactive), vec!["Milk overdue", "Bread future"]);

    let tagged = jade_json(&db, &["tasks", "list", "--tag", "alpha", "--tag", "beta"]);
    let tagged_titles = titles(&tagged);
    assert_eq!(tagged_titles.len(), 3);
    assert!(!tagged_titles.contains(&"Complete bread".to_owned()));

    let queried = jade_json(&db, &["tasks", "list", "--query", "milk|bread"]);
    assert_eq!(queried.as_array().expect("array").len(), 4);
    let queried_milk = jade_json(&db, &["tasks", "list", "--query", "MILK"]);
    assert_eq!(titles(&queried_milk), vec!["Milk overdue", "Milk active"]);

    let overdue = jade_json(&db, &["tasks", "list", "--due", "overdue"]);
    assert_eq!(titles(&overdue), vec!["Milk overdue"]);
    let upcoming = jade_json(&db, &["tasks", "list", "--due", "upcoming"]);
    assert_eq!(upcoming.as_array().expect("array").len(), 3);
    assert!(!titles(&upcoming).contains(&"Milk overdue".to_owned()));

    let sorted = jade_json(&db, &["tasks", "list", "--sort", "title"]);
    assert_eq!(
        titles(&sorted),
        vec![
            "Bread future",
            "Complete bread",
            "Milk active",
            "Milk overdue"
        ]
    );
    let sorted_desc = jade_json(&db, &["tasks", "list", "--sort", "title", "--desc"]);
    assert_eq!(
        titles(&sorted_desc),
        vec![
            "Milk overdue",
            "Milk active",
            "Complete bread",
            "Bread future"
        ]
    );
}

#[test]
fn tasks_list_paging_and_output_modes() {
    let (_dir, db) = temp_db();
    let one = add_task(
        &db,
        "One",
        &[
            "--due",
            "2026-01-01T12:00:00Z",
            "-d",
            "first detail line\nsecond detail line",
        ],
    );
    let two = add_task(&db, "Two", &["--due", "2026-02-01T12:00:00Z"]);
    let three = add_task(&db, "Three", &["--due", "2026-03-01T12:00:00Z"]);

    let paged = jade()
        .args(["--db", &db, "--json", "tasks", "list", "--limit", "1"])
        .assert()
        .success()
        .get_output()
        .clone();
    let page: Value = serde_json::from_slice(&paged.stdout).expect("json");
    assert_eq!(page.as_array().expect("array").len(), 1);
    assert_eq!(page[0]["title"], "One");
    let stderr = String::from_utf8_lossy(&paged.stderr);
    assert!(stderr.contains("showing 1-1 of 3"));
    assert!(stderr.contains("pass --limit/--offset"));

    let page2 = jade()
        .args([
            "--db", &db, "--json", "tasks", "list", "--limit", "1", "--offset", "1",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    let page2_json: Value = serde_json::from_slice(&page2.stdout).expect("json");
    assert_eq!(page2_json[0]["title"], "Two");
    assert!(String::from_utf8_lossy(&page2.stderr).contains("showing 2-2 of 3"));

    let count_plain = jade()
        .args(["--db", &db, "tasks", "list", "--count"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(count_plain).unwrap().trim(), "3");
    let count_json = jade_json(&db, &["tasks", "list", "--count"]);
    assert_eq!(count_json["count"], 3);

    let ids = jade_json(&db, &["tasks", "list", "--ids-only"]);
    let ids_arr = ids.as_array().expect("ids array");
    assert_eq!(ids_arr.len(), 3);
    let expected_ids = [task_id(&one), task_id(&two), task_id(&three)];
    for expected in &expected_ids {
        assert!(ids_arr.iter().any(|value| value == expected));
    }

    let projected = jade_json(&db, &["--fields", "id,title", "tasks", "list"]);
    let proj_arr = projected.as_array().expect("array");
    assert_eq!(proj_arr.len(), 3);
    for task in proj_arr {
        assert!(task.get("id").is_some());
        assert!(task.get("title").is_some());
        assert!(task.get("status").is_none());
        assert!(task.get("tags").is_none());
    }

    let ndjson = jade()
        .args(["--db", &db, "tasks", "list", "--format", "ndjson"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let ndjson_text = String::from_utf8(ndjson).expect("utf8");
    let lines: Vec<&str> = ndjson_text.lines().collect();
    assert_eq!(lines.len(), 3);
    for line in lines {
        let value: Value = serde_json::from_str(line).expect("ndjson line");
        assert!(value["title"].is_string());
    }

    let long = jade()
        .args(["--db", &db, "tasks", "list", "--long"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let long_text = String::from_utf8(long).expect("utf8");
    assert!(long_text.contains("first detail line"));
    assert!(long_text.contains("second detail line"));
}

#[test]
fn tasks_add_stdin_and_end_of_day_default() {
    let (_dir, db) = temp_db();

    let settings = jade_json(&db, &["settings", "set-end-of-day", "17:45"]);
    assert_eq!(settings["end_of_day"]["hour"], 17);
    assert_eq!(settings["end_of_day"]["minute"], 45);

    let task = run_with_stdin(
        &db,
        &["tasks", "add", "From stdin", "--stdin"],
        "line one\nline two\n",
    );
    assert_eq!(task["description"], "line one\nline two");
    let due = parse_due_at(&task);
    let expected = end_of_day_today(EndOfDay {
        hour: 17,
        minute: 45,
    });
    assert_eq!(due, expected);
}

#[test]
fn tasks_update_tags_dry_run_and_due_presets() {
    let (_dir, db) = temp_db();
    let added = add_task(
        &db,
        "Tagged",
        &[
            "--due",
            "2026-01-15T09:30:00Z",
            "--tag",
            "alpha",
            "--tag",
            "beta",
        ],
    );
    let id = task_id(&added);
    let short = &id[..8];

    let updated = jade_json(
        &db,
        &[
            "tasks",
            "update",
            "--id",
            short,
            "--add-tag",
            "Gamma",
            "--remove-tag",
            "ALPHA",
        ],
    );
    let tags = updated["tags"].as_array().expect("tags array");
    assert_eq!(tags.len(), 2);
    assert!(tags
        .iter()
        .any(|tag| tag.as_str().unwrap().eq_ignore_ascii_case("beta")));
    assert!(tags
        .iter()
        .any(|tag| tag.as_str().unwrap().eq_ignore_ascii_case("gamma")));

    let before = jade_json(&db, &["tasks", "get", "--id", short]);
    let dry = jade_json(
        &db,
        &[
            "tasks",
            "update",
            "--id",
            short,
            "--title",
            "Preview title",
            "--status",
            "complete",
            "--add-tag",
            "preview",
            "--dry-run",
        ],
    );
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["changes"]["title"]["old"], "Tagged");
    assert_eq!(dry["changes"]["title"]["new"], "Preview title");
    assert_eq!(dry["changes"]["status"]["old"], "inactive");
    assert_eq!(dry["changes"]["status"]["new"], "complete");
    assert!(dry["changes"]["tags"]["new"]
        .as_array()
        .expect("tags change")
        .iter()
        .any(|tag| tag == "preview"));
    let after = jade_json(&db, &["tasks", "get", "--id", short]);
    assert_eq!(before, after);

    let current_due = parse_due_at(&after);
    let today = jade_json(&db, &["tasks", "update", "--id", short, "--due", "today"]);
    let today_due = parse_due_at(&today);
    assert_eq!(today_due, push_to_today(current_due));

    let next_month = jade_json(
        &db,
        &[
            "tasks",
            "update",
            "--id",
            short,
            "--due",
            "first-monday-next-month",
        ],
    );
    let next_month_due = parse_due_at(&next_month);
    assert_eq!(next_month_due, first_monday_next_month(today_due));
}

#[test]
fn tasks_complete_recurring_spawns_single_and_batch() {
    let (_dir, db) = temp_db();

    let r1 = add_task(
        &db,
        "Recurring One",
        &["--due", "2026-07-22T09:00:00Z", "--repeat", "0 9 * * *"],
    );
    let id1 = task_id(&r1);
    let single = jade_json(
        &db,
        &["tasks", "update", "--id", &id1[..8], "--status", "complete"],
    );
    assert_eq!(single["status"], "complete");
    let spawned = single.get("spawned").expect("spawned object");
    assert_eq!(spawned["title"], "Recurring One");
    assert_eq!(spawned["status"], "inactive");
    assert_eq!(spawned["repeat_cron"], "0 9 * * *");
    assert_ne!(spawned["id"], id1);

    let a = add_task(
        &db,
        "Recurring A",
        &["--due", "2026-07-22T09:00:00Z", "--repeat", "0 9 * * *"],
    );
    let b = add_task(
        &db,
        "Recurring B",
        &["--due", "2026-07-22T10:00:00Z", "--repeat", "0 9 * * *"],
    );
    let a_id = task_id(&a);
    let b_id = task_id(&b);
    let batch = jade_json(
        &db,
        &[
            "tasks",
            "update",
            "--id",
            &a_id[..8],
            "--id",
            &b_id[..8],
            "--status",
            "complete",
        ],
    );
    let arr = batch.as_array().expect("batch array");
    assert_eq!(arr.len(), 2);
    for item in arr {
        assert_eq!(item["status"], "complete");
        let spawned = item.get("spawned").expect("spawned object");
        assert_eq!(spawned["status"], "inactive");
        assert!(spawned["id"].is_string());
    }
}

#[test]
fn tasks_delete_batch_dry_run_and_prefix() {
    let (_dir, db) = temp_db();
    let t1 = add_task(&db, "Delete One", &[]);
    let t2 = add_task(&db, "Delete Two", &[]);
    let id1 = task_id(&t1);
    let id2 = task_id(&t2);
    let short1 = &id1[..8];
    let short2 = &id2[..8];

    let dry = jade_json(&db, &["tasks", "delete", "--id", short1, "--dry-run"]);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["deleted"], false);
    assert_eq!(dry["id"], id1);
    jade_json(&db, &["tasks", "get", "--id", short1]);

    let combined = format!("{short1},{short2}");
    let deleted = jade_json(&db, &["tasks", "delete", "--id", &combined]);
    let arr = deleted.as_array().expect("batch delete array");
    assert_eq!(arr.len(), 2);
    assert!(arr.iter().any(|v| v["id"] == id1 && v["deleted"] == true));
    assert!(arr.iter().any(|v| v["id"] == id2 && v["deleted"] == true));

    let list = jade_json(&db, &["tasks", "list"]);
    assert_eq!(list, json!([]));
}

#[test]
fn tasks_history_views_filters_and_latest_seq() {
    let (_dir, db) = temp_db();

    let t1 = add_task(&db, "History task", &["--due", "2026-07-22T09:00:00Z"]);
    let id1 = task_id(&t1);
    let short1 = id1[..8].to_owned();
    jade_json(
        &db,
        &[
            "tasks",
            "update",
            "--id",
            &short1,
            "--status",
            "active",
            "--title",
            "History task updated",
        ],
    );
    let t2 = add_task(&db, "Deleted task", &["--due", "2026-07-22T10:00:00Z"]);
    let id2 = task_id(&t2);
    jade_json(&db, &["tasks", "delete", "--id", &id2[..8]]);

    let compact = jade_json(&db, &["tasks", "history", "--id", &short1]);
    let events = compact.as_array().expect("history array");
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["event_type"], "updated");
    assert_eq!(events[1]["event_type"], "created");
    for event in events {
        assert!(event["payload"].get("task").is_none());
    }
    assert_eq!(events[0]["payload"]["changes"]["status"]["new"], "active");

    let full = jade_json(&db, &["tasks", "history", "--id", &short1, "--full"]);
    for event in full.as_array().expect("full history") {
        assert!(event["payload"]["task"].is_object());
    }
    assert_eq!(full[0]["payload"]["task"]["title"], "History task updated");

    let view_full = jade_json(
        &db,
        &["tasks", "history", "--id", &short1, "--view", "full"],
    );
    assert!(view_full[0]["payload"]["task"].is_object());

    let created_only = jade_json(&db, &["tasks", "history", "--type", "created"]);
    let created_arr = created_only.as_array().expect("created events");
    assert_eq!(created_arr.len(), 2);
    assert!(created_arr
        .iter()
        .all(|event| event["event_type"] == "created"));

    let typed = jade_json(&db, &["tasks", "history", "--type", "created,deleted"]);
    assert_eq!(typed.as_array().expect("typed events").len(), 3);

    let all_full = jade_json(&db, &["tasks", "history", "--full"]);
    let origin = all_full[0]["origin"]
        .as_str()
        .expect("event origin")
        .to_owned();
    let by_origin = jade_json(&db, &["tasks", "history", "--origin", &origin]);
    assert_eq!(by_origin.as_array().expect("origin events").len(), 4);
    let no_origin = jade_json(&db, &["tasks", "history", "--origin", "no-such-origin"]);
    assert_eq!(no_origin.as_array().expect("origin events").len(), 0);

    let after_zero = jade_json(&db, &["tasks", "history", "--after-seq", "0"]);
    let seqs: Vec<i64> = after_zero
        .as_array()
        .expect("after-seq events")
        .iter()
        .map(|event| event["seq"].as_i64().expect("seq"))
        .collect();
    assert_eq!(seqs, vec![1, 2, 3, 4]);

    let after_two = jade_json(&db, &["tasks", "history", "--after-seq", "2"]);
    let seqs_after_two: Vec<i64> = after_two
        .as_array()
        .expect("after-seq events")
        .iter()
        .map(|event| event["seq"].as_i64().expect("seq"))
        .collect();
    assert_eq!(seqs_after_two, vec![3, 4]);

    let offset = jade_json(&db, &["tasks", "history", "--limit", "1", "--offset", "1"]);
    let offset_arr = offset.as_array().expect("offset events");
    assert_eq!(offset_arr.len(), 1);
    assert_eq!(offset_arr[0]["seq"], 3);

    let latest_json = jade_json(&db, &["tasks", "latest-seq"]);
    assert_eq!(latest_json["latest_seq"], 4);
    let latest_plain = jade()
        .args(["--db", &db, "tasks", "latest-seq"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8(latest_plain).unwrap().trim(), "4");
}

#[test]
fn tags_commands() {
    let (_dir, db) = temp_db();
    add_task(&db, "Tag count 1", &["--tag", "shared", "--tag", "lonely"]);
    add_task(&db, "Tag count 2", &["--tag", "shared"]);

    let list = jade_json(&db, &["tags", "list"]);
    let arr = list.as_array().expect("tags array");
    assert_eq!(arr.len(), 2);
    let lonely = arr
        .iter()
        .find(|tag| tag["name"] == "lonely")
        .expect("lonely tag");
    assert_eq!(lonely["task_count"], 1);
    assert!(lonely.get("created_at").is_none());
    let shared = arr
        .iter()
        .find(|tag| tag["name"] == "shared")
        .expect("shared tag");
    assert_eq!(shared["task_count"], 2);
    let shared_id = shared["id"].as_str().expect("shared id").to_owned();
    let lonely_id = lonely["id"].as_str().expect("lonely id").to_owned();

    let full = jade_json(&db, &["tags", "list", "--view", "full"]);
    for tag in full.as_array().expect("full tags") {
        assert!(tag["created_at"].is_string());
        assert!(tag["updated_at"].is_string());
    }

    let paged = jade()
        .args(["--db", &db, "--json", "tags", "list", "--limit", "1"])
        .assert()
        .success()
        .get_output()
        .clone();
    let page: Value = serde_json::from_slice(&paged.stdout).expect("tag page");
    assert_eq!(page.as_array().expect("array").len(), 1);
    assert_eq!(page[0]["name"], "lonely");
    assert!(String::from_utf8_lossy(&paged.stderr).contains("showing 1-1 of 2"));
    let page2 = jade_json(&db, &["tags", "list", "--limit", "1", "--offset", "1"]);
    assert_eq!(page2[0]["name"], "shared");

    let added = jade_json(&db, &["tags", "add", "urgent"]);
    assert_eq!(added["name"], "urgent");
    assert_eq!(added["task_count"], 0);
    let added_id = added["id"].as_str().expect("urgent id").to_owned();
    let ensured = jade_json(&db, &["tags", "ensure", "URGENT"]);
    assert_eq!(ensured["id"], added_id);
    assert_eq!(ensured["name"], "urgent");

    let dry = jade_json(
        &db,
        &["tags", "delete", "--id", &lonely_id[..8], "--dry-run"],
    );
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["deleted"], false);
    assert_eq!(dry["name"], "lonely");
    assert_eq!(dry["affected_tasks"], 1);

    let batch_arg = format!("{},{}", &shared_id[..8], &lonely_id[..8]);
    let deleted = jade_json(&db, &["tags", "delete", "--id", &batch_arg]);
    let deleted_arr = deleted.as_array().expect("batch delete");
    assert_eq!(deleted_arr.len(), 2);
    let deleted_shared = deleted_arr
        .iter()
        .find(|tag| tag["name"] == "shared")
        .expect("deleted shared");
    assert_eq!(deleted_shared["deleted"], true);
    assert_eq!(deleted_shared["affected_tasks"], 2);
    let deleted_lonely = deleted_arr
        .iter()
        .find(|tag| tag["name"] == "lonely")
        .expect("deleted lonely");
    assert_eq!(deleted_lonely["deleted"], true);
    assert_eq!(deleted_lonely["affected_tasks"], 1);

    let remaining = jade_json(&db, &["tags", "list"]);
    let remaining = remaining.as_array().expect("remaining tags");
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0]["name"], "urgent");
}

#[test]
fn settings_commands() {
    let (_dir, db) = temp_db();

    let eod = jade_json(&db, &["settings", "set-end-of-day", "17:30"]);
    assert_eq!(eod["end_of_day"], json!({"hour": 17, "minute": 30}));

    let address = jade_json(
        &db,
        &[
            "settings",
            "set-syncthing",
            "--address",
            "http://10.0.0.5:8384",
        ],
    );
    assert_eq!(address["syncthing"]["address"], "http://10.0.0.5:8384");
    assert_eq!(address["syncthing"]["api_key_set"], false);

    let env_out = jade()
        .env("JADE_TEST_ST_KEY", "st-secret")
        .args([
            "--db",
            &db,
            "--json",
            "settings",
            "set-syncthing",
            "--api-key-env",
            "JADE_TEST_ST_KEY",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let env_settings: Value = serde_json::from_slice(&env_out).expect("settings json");
    assert_eq!(env_settings["syncthing"]["api_key_set"], true);
    assert_eq!(env_settings["syncthing"]["api_key"], "***");

    let peer_cfg = jade_json(&db, &["sync", "config", "--token", "peer-secret"]);
    assert_eq!(peer_cfg["token_set"], true);
    assert!(peer_cfg.get("token").is_none());

    let masked = jade_json(&db, &["settings", "get"]);
    assert_eq!(masked["syncthing"]["address"], "http://10.0.0.5:8384");
    assert_eq!(masked["syncthing"]["api_key"], "***");
    assert_eq!(masked["syncthing"]["api_key_set"], true);
    assert_eq!(masked["peer_sync"]["token"], "***");
    assert_eq!(masked["peer_sync"]["token_set"], true);

    let shown = jade_json(&db, &["settings", "get", "--show-secrets"]);
    assert_eq!(shown["syncthing"]["api_key"], "st-secret");
    assert_eq!(shown["peer_sync"]["token"], "peer-secret");

    let plain = jade()
        .args(["--db", &db, "settings", "get"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).expect("utf8");
    assert!(plain.contains("api_key: ***"));
    assert!(plain.contains("token: ***"));
    assert!(plain.contains("end_of_day: 17:30"));

    let cleared = jade_json(&db, &["settings", "set-syncthing", "--clear-api-key"]);
    assert_eq!(cleared["syncthing"]["api_key_set"], false);
    let shown_after = jade_json(&db, &["settings", "get", "--show-secrets"]);
    assert_eq!(shown_after["syncthing"]["api_key"], "");

    let lanes = jade_json(
        &db,
        &[
            "settings",
            "set-lanes",
            "--inactive",
            "false",
            "--active",
            "true",
            "--complete",
            "true",
        ],
    );
    assert_eq!(
        lanes["lane_visibility"],
        json!({"inactive": false, "active": true, "complete": true})
    );
}

#[test]
fn wiki_roots_add_remove_and_reindex() {
    let (_dir, db) = temp_db();
    let root1 = TempDir::new().expect("root1");
    write_file(
        root1.path(),
        "good.md",
        "---\ntitle: Good\ntags:\n  - ok\n---\n# Good\n\nBody.\n",
    );
    write_file(
        root1.path(),
        "broken.md",
        "---\ntitle: Broken\ntags: not-a-list\n---\n# Broken\n\nBody.\n",
    );
    write_file(
        root1.path(),
        "broken2.md",
        "---\ntags: [bad\n---\n# Broken Two\n\nBody.\n",
    );

    let added = add_wiki_root(&db, root1.path(), "Main");
    let root_id = added["root"]["id"].as_str().expect("root id").to_owned();
    assert_eq!(added["root"]["label"], "Main");
    assert_eq!(added["root"]["enabled"], true);
    assert_eq!(added["reindex"]["scanned"], 3);
    assert_eq!(added["reindex"]["upserted"], 3);
    let issues = added["reindex"]["issues"].as_array().expect("issues");
    assert_eq!(issues.len(), 2);
    assert!(issues
        .iter()
        .any(|issue| issue["rel_path"] == "broken.md" && issue["repairable"] == true));
    assert!(issues
        .iter()
        .any(|issue| issue["rel_path"] == "broken2.md" && issue["repairable"] == true));

    let root2 = TempDir::new().expect("root2");
    write_file(
        root2.path(),
        "broken.md",
        "---\ntitle: Broken\ntags: single\n---\n# Broken\n\nBody.\n",
    );
    let path2 = root2.path().to_string_lossy().into_owned();
    let plain_add = jade()
        .args([
            "--db", &db, "wiki", "roots", "add", &path2, "--label", "Two",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain_add = String::from_utf8(plain_add).expect("utf8");
    assert!(plain_add.contains("added wiki root"));
    assert!(plain_add.contains("reindex: scanned 1, upserted 1, missing 0, issues 1"));
    assert!(plain_add.contains("issue (repairable): broken.md"));
    let root2_id = plain_add
        .lines()
        .next()
        .expect("root add line")
        .split_whitespace()
        .nth(3)
        .expect("root2 id")
        .to_owned();

    let removed = jade_json(&db, &["wiki", "roots", "remove", "--id", &root2_id[..8]]);
    assert_eq!(removed, json!({"deleted": true, "id": root2_id}));
    let roots = jade_json(&db, &["wiki", "roots"]);
    assert_eq!(roots.as_array().expect("roots").len(), 1);

    write_file(
        root1.path(),
        "new.md",
        "---\ntitle: New\n---\n# New\n\nBody.\n",
    );
    let reindexed = jade_json(&db, &["wiki", "reindex", "--root", &root_id[..8]]);
    assert_eq!(reindexed["scanned"], 4);
    assert_eq!(reindexed["upserted"], 4);
    assert_eq!(reindexed["issues"].as_array().expect("issues").len(), 2);
    let reindexed_all = jade_json(&db, &["wiki", "reindex"]);
    assert_eq!(reindexed_all["scanned"], 4);
}

#[test]
fn wiki_repair_dry_run_and_all_repairable() {
    let (_dir, db) = temp_db();
    let root = TempDir::new().expect("root");
    write_file(
        root.path(),
        "good.md",
        "---\ntitle: Good\ntags:\n  - ok\n---\n# Good\n\nBody.\n",
    );
    write_file(
        root.path(),
        "broken_a.md",
        "---\ntitle: Broken A\ntags: not-a-list\n---\n# Broken A\n\nBody A.\n",
    );
    write_file(
        root.path(),
        "broken_b.md",
        "---\ntags: [bad\n---\n# Broken B\n\nBody B.\n",
    );

    let added = add_wiki_root(&db, root.path(), "Repair");
    let root_id = added["root"]["id"].as_str().expect("root id").to_owned();
    let root_short = &root_id[..8];
    let file_a = root.path().join("broken_a.md");
    let before_a = fs::read_to_string(&file_a).expect("read broken_a");

    let dry = jade_json(
        &db,
        &[
            "wiki",
            "repair",
            "--root",
            root_short,
            "--path",
            "broken_a.md",
            "--dry-run",
        ],
    );
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["repaired"], false);
    assert_eq!(dry["repairable"], true);
    assert!(!dry["issues"].as_array().expect("issues").is_empty());
    assert_eq!(
        fs::read_to_string(&file_a).expect("read broken_a"),
        before_a
    );

    let all_dry = jade_json(&db, &["wiki", "repair", "--all-repairable", "--dry-run"]);
    let all_dry_arr = all_dry.as_array().expect("all repairable");
    assert_eq!(all_dry_arr.len(), 2);
    for entry in all_dry_arr {
        assert_eq!(entry["dry_run"], true);
        assert_eq!(entry["repaired"], false);
        assert_eq!(entry["repairable"], true);
    }

    let repaired = jade_json(
        &db,
        &[
            "wiki",
            "repair",
            "--root",
            root_short,
            "--path",
            "broken_a.md",
        ],
    );
    assert_eq!(repaired["repaired"], true);
    assert_eq!(repaired["dry_run"], false);
    let after_a = fs::read_to_string(&file_a).expect("read repaired file");
    assert_ne!(after_a, before_a);
    assert!(after_a.starts_with("---\n"));
    assert!(after_a.contains("not-a-list"));

    let all_real = jade_json(
        &db,
        &["wiki", "repair", "--all-repairable", "--root", root_short],
    );
    let all_real_arr = all_real.as_array().expect("all repaired");
    assert_eq!(all_real_arr.len(), 1);
    assert_eq!(all_real_arr[0]["rel_path"], "broken_b.md");
    assert_eq!(all_real_arr[0]["repaired"], true);

    let stats = jade_json(&db, &["wiki", "reindex"]);
    assert_eq!(stats["issues"].as_array().expect("issues").len(), 0);
}

#[test]
fn wiki_list_filters_sort_paging_and_plain() {
    let (_dir, db) = temp_db();
    let root1 = TempDir::new().expect("root1");
    write_file(
        root1.path(),
        "alpha.md",
        "---\ntitle: Alpha Note\ntags:\n  - recipes\n  - dinner\n---\n# Alpha Note\n\nAlpha body.\n",
    );
    write_file(
        root1.path(),
        "beta.md",
        "---\ntitle: Beta Note\ntags:\n  - recipes\n---\n# Beta Note\n\nBeta body.\n",
    );
    let root2 = TempDir::new().expect("root2");
    write_file(
        root2.path(),
        "roottwo.md",
        "---\ntitle: Root Two\ntags:\n  - other\n---\n# Root Two\n\nOther body.\n",
    );
    add_wiki_root(&db, root1.path(), "One");
    let root2_add = add_wiki_root(&db, root2.path(), "Two");
    let root2_id = root2_add["root"]["id"]
        .as_str()
        .expect("root2 id")
        .to_owned();

    let list = jade_json(&db, &["wiki", "list"]);
    let arr = list.as_array().expect("pages");
    assert_eq!(arr.len(), 3);
    let alpha = arr
        .iter()
        .find(|page| page["title"] == "Alpha Note")
        .expect("alpha page");
    assert_eq!(alpha["rel_path"], "alpha.md");
    let tags = alpha["tags"].as_array().expect("alpha tags");
    assert!(tags.iter().any(|tag| tag == "recipes"));
    assert!(tags.iter().any(|tag| tag == "dinner"));
    assert!(alpha["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .ends_with("alpha.md"));

    let recipes = jade_json(&db, &["wiki", "list", "--tag", "recipes"]);
    assert_eq!(recipes.as_array().expect("recipes pages").len(), 2);
    let both_tags = jade_json(
        &db,
        &["wiki", "list", "--tag", "recipes", "--tag", "dinner"],
    );
    assert_eq!(both_tags.as_array().expect("both tags").len(), 1);
    assert_eq!(both_tags[0]["title"], "Alpha Note");

    let in_root2 = jade_json(&db, &["wiki", "list", "--root", &root2_id[..8]]);
    assert_eq!(in_root2.as_array().expect("root2 pages").len(), 1);
    assert_eq!(in_root2[0]["title"], "Root Two");

    let sorted = jade_json(&db, &["wiki", "list", "--sort", "title"]);
    assert_eq!(titles(&sorted), vec!["Alpha Note", "Beta Note", "Root Two"]);
    let sorted_desc = jade_json(&db, &["wiki", "list", "--sort", "title", "--desc"]);
    assert_eq!(
        titles(&sorted_desc),
        vec!["Root Two", "Beta Note", "Alpha Note"]
    );

    let paged = jade()
        .args([
            "--db", &db, "--json", "wiki", "list", "--sort", "title", "--limit", "1", "--offset",
            "1",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    let page: Value = serde_json::from_slice(&paged.stdout).expect("page");
    assert_eq!(page.as_array().expect("array").len(), 1);
    assert_eq!(page[0]["title"], "Beta Note");
    assert!(String::from_utf8_lossy(&paged.stderr).contains("showing 2-2 of 3"));

    let plain = jade()
        .args(["--db", &db, "wiki", "list", "--abs-path"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).expect("utf8");
    assert!(plain.contains("Alpha Note"));
    assert!(plain.contains("recipes"));
    assert!(plain.contains("dinner"));
    assert!(plain.contains("ABSOLUTE_PATH"));
    let alpha_abs = root1.path().join("alpha.md").to_string_lossy().into_owned();
    assert!(plain.contains(&alpha_abs));
}

#[test]
fn wiki_search_limits_filters_and_shapes() {
    let (_dir, db) = temp_db();
    let root1 = TempDir::new().expect("root1");
    write_file(
        root1.path(),
        "alpha.md",
        "---\ntitle: Alpha Note\ntags:\n  - recipes\n  - dinner\n---\n# Alpha Note\n\nfindme alpha body.\n",
    );
    write_file(
        root1.path(),
        "beta.md",
        "---\ntitle: Beta Note\ntags:\n  - recipes\n---\n# Beta Note\n\nlinks [[Alpha Note]].\n",
    );
    write_file(
        root1.path(),
        "rootone.md",
        "---\ntitle: Root One\n---\n# Root One\n\nfilterterm in root one.\n",
    );
    for index in 1..=25 {
        write_file(
            root1.path(),
            &format!("n{index:02}.md"),
            &format!(
                "---\ntitle: Note {index:02}\ntags:\n  - bulk\n---\n# Note {index:02}\n\nneedlecommon body {index:02}.\n"
            ),
        );
    }
    let root2 = TempDir::new().expect("root2");
    write_file(
        root2.path(),
        "roottwo.md",
        "---\ntitle: Root Two\n---\n# Root Two\n\nfilterterm in root two.\n",
    );
    add_wiki_root(&db, root1.path(), "One");
    let root2_add = add_wiki_root(&db, root2.path(), "Two");
    let root2_id = root2_add["root"]["id"]
        .as_str()
        .expect("root2 id")
        .to_owned();

    let default_search = jade()
        .args(["--db", &db, "--json", "wiki", "search", "needlecommon"])
        .assert()
        .success()
        .get_output()
        .clone();
    let default_arr: Value = serde_json::from_slice(&default_search.stdout).expect("search json");
    assert_eq!(default_arr.as_array().expect("hits").len(), 20);
    let stderr = String::from_utf8_lossy(&default_search.stderr);
    assert!(stderr.contains("showing 1-20 of 25"));
    assert!(stderr.contains("--limit/--offset"));

    let unlimited = jade_json(&db, &["wiki", "search", "needlecommon", "--limit", "0"]);
    assert_eq!(unlimited.as_array().expect("hits").len(), 25);

    let both_roots = jade_json(&db, &["wiki", "search", "filterterm"]);
    assert_eq!(both_roots.as_array().expect("hits").len(), 2);
    let one_root = jade_json(
        &db,
        &["wiki", "search", "filterterm", "--root", &root2_id[..8]],
    );
    assert_eq!(one_root.as_array().expect("hits").len(), 1);
    assert_eq!(one_root[0]["title"], "Root Two");

    let tagged = jade_json(&db, &["wiki", "search", "Note", "--tag", "recipes"]);
    assert_eq!(tagged.as_array().expect("hits").len(), 2);
    let tagged_both = jade_json(
        &db,
        &[
            "wiki", "search", "Note", "--tag", "recipes", "--tag", "dinner",
        ],
    );
    assert_eq!(tagged_both.as_array().expect("hits").len(), 1);
    assert_eq!(tagged_both[0]["title"], "Alpha Note");

    let pages = jade_json(&db, &["wiki", "list"]);
    let alpha_id = pages
        .as_array()
        .expect("pages")
        .iter()
        .find(|page| page["title"] == "Alpha Note")
        .expect("alpha")["id"]
        .as_str()
        .expect("alpha id")
        .to_owned();

    let plain = jade()
        .args(["--db", &db, "wiki", "search", "findme"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plain = String::from_utf8(plain).expect("utf8");
    assert!(plain.contains(&format!("id: {alpha_id}")));

    let compact = jade_json(&db, &["wiki", "search", "findme"]);
    let hit = &compact.as_array().expect("hits")[0];
    assert!(hit.get("page").is_none());
    assert_eq!(hit["id"], alpha_id);
    assert_eq!(hit["title"], "Alpha Note");
    assert!(hit["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .ends_with("alpha.md"));

    let full = jade_json(&db, &["wiki", "search", "findme", "--view", "full"]);
    assert_eq!(full[0]["page"]["id"], alpha_id);
}

#[test]
fn wiki_get_read_create_write_backlinks_topics_syncthing() {
    let (_dir, db) = temp_db();
    let root = TempDir::new().expect("root");
    fs::create_dir(root.path().join(".stfolder")).expect("stfolder marker");
    write_file(
        root.path(),
        "alpha.md",
        "---\ntitle: Alpha Note\ntags:\n  - recipes\n  - dinner\n---\n# Alpha Note\n\nAlpha body findme.\n",
    );
    write_file(
        root.path(),
        "beta.md",
        "---\ntitle: Beta Note\ntags:\n  - recipes\n---\n# Beta Note\n\nLinks to [[Alpha Note]].\n",
    );
    let added = add_wiki_root(&db, root.path(), "Main");
    let root_id = added["root"]["id"].as_str().expect("root id").to_owned();
    let root_short = &root_id[..8];

    let pages = jade_json(&db, &["wiki", "list"]);
    let page_arr = pages.as_array().expect("pages");
    let alpha = page_arr
        .iter()
        .find(|page| page["title"] == "Alpha Note")
        .expect("alpha");
    let alpha_id = alpha["id"].as_str().expect("alpha id").to_owned();
    let alpha_short = alpha_id[..8].to_owned();
    let beta_id = page_arr
        .iter()
        .find(|page| page["title"] == "Beta Note")
        .expect("beta")["id"]
        .as_str()
        .expect("beta id")
        .to_owned();

    let topics = jade_json(&db, &["wiki", "topics"]);
    let topics_arr = topics.as_array().expect("topics");
    let recipes = topics_arr
        .iter()
        .find(|topic| topic["name"] == "recipes")
        .expect("recipes topic");
    assert_eq!(recipes["count"], 2);
    let dinner = topics_arr
        .iter()
        .find(|topic| topic["name"] == "dinner")
        .expect("dinner topic");
    assert_eq!(dinner["count"], 1);

    let got = jade_json(&db, &["wiki", "get", "--id", &alpha_short]);
    assert_eq!(got["id"], alpha_id);
    assert_eq!(got["title"], "Alpha Note");
    assert!(got["tags"]
        .as_array()
        .expect("tags")
        .iter()
        .any(|tag| tag == "recipes"));
    let alpha_abs = got["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .to_owned();
    assert!(alpha_abs.ends_with("alpha.md"));
    let got_plain = jade()
        .args(["--db", &db, "wiki", "get", "--id", &alpha_short])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let got_plain = String::from_utf8(got_plain).expect("utf8");
    assert!(got_plain.contains("Alpha Note"));
    assert!(got_plain.contains(&format!("absolute_path: {alpha_abs}")));

    let body_only = jade()
        .args([
            "--db",
            &db,
            "wiki",
            "read",
            "--id",
            &alpha_short,
            "--body-only",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let body_only = String::from_utf8(body_only).expect("utf8");
    assert!(body_only.contains("Alpha body findme"));
    assert!(!body_only.contains("title: Alpha Note"));

    let fm_only = jade()
        .args([
            "--db",
            &db,
            "wiki",
            "read",
            "--id",
            &alpha_short,
            "--front-matter-only",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let fm_only = String::from_utf8(fm_only).expect("utf8");
    assert!(fm_only.contains("title: Alpha Note"));
    assert!(fm_only.contains("recipes"));
    assert!(!fm_only.contains("Alpha body findme"));

    let body_json = jade_json(&db, &["wiki", "read", "--id", &alpha_short, "--body-only"]);
    assert!(body_json["body"]
        .as_str()
        .expect("body")
        .contains("Alpha body findme"));
    let fm_json = jade_json(
        &db,
        &["wiki", "read", "--id", &alpha_short, "--front-matter-only"],
    );
    assert_eq!(fm_json["front_matter"]["title"], "Alpha Note");

    let backlinks = jade_json(&db, &["wiki", "backlinks", "--id", &alpha_short]);
    let backlink_arr = backlinks.as_array().expect("backlinks");
    assert_eq!(backlink_arr.len(), 1);
    assert_eq!(backlink_arr[0]["id"], beta_id);
    assert_eq!(backlink_arr[0]["title"], "Beta Note");
    assert!(backlink_arr[0]["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .ends_with("beta.md"));
    let backlinks_plain = jade()
        .args(["--db", &db, "wiki", "backlinks", "--id", &alpha_short])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8(backlinks_plain)
        .unwrap()
        .contains("Beta Note"));

    let created = run_with_stdin(
        &db,
        &[
            "wiki",
            "create",
            "--root",
            root_short,
            "--path",
            "notes/created.md",
            "--title",
            "Created Note",
            "--tag",
            "idea",
            "--tag",
            "fresh",
            "--stdin",
        ],
        "# Created Body\n\ncreated text\n",
    );
    let created_id = created["id"].as_str().expect("created id").to_owned();
    assert_eq!(created["title"], "Created Note");
    let created_tags = created["tags"].as_array().expect("created tags");
    assert!(created_tags.iter().any(|tag| tag == "idea"));
    assert!(created_tags.iter().any(|tag| tag == "fresh"));
    assert!(created["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .ends_with("created.md"));
    let created_file = root.path().join("notes/created.md");
    assert!(created_file.is_file());
    let created_body = jade()
        .args([
            "--db",
            &db,
            "wiki",
            "read",
            "--id",
            &created_id[..8],
            "--body-only",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let created_body = String::from_utf8(created_body).expect("utf8");
    assert!(created_body.contains("# Created Body"));
    assert!(created_body.contains("created text"));

    let written = run_with_stdin(
        &db,
        &["wiki", "write", "--id", &created_id[..8], "--stdin"],
        "# Updated\n\nnew body text\n",
    );
    assert!(written["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .ends_with("created.md"));
    let updated_file = fs::read_to_string(&created_file).expect("read updated");
    assert!(updated_file.starts_with("---\n"));
    assert!(updated_file.contains("id:"));
    assert!(updated_file.contains("title: Updated"));
    assert!(updated_file.contains("new body text"));

    let raw = "plain raw content without front matter\n";
    let written_raw = run_with_stdin(
        &db,
        &[
            "wiki",
            "write",
            "--id",
            &created_id[..8],
            "--stdin",
            "--no-ensure-front-matter",
        ],
        raw,
    );
    assert!(written_raw["absolute_path"]
        .as_str()
        .expect("absolute_path")
        .ends_with("created.md"));
    assert_eq!(fs::read_to_string(&created_file).expect("read raw"), raw);

    let syncthing = jade_json(&db, &["wiki", "syncthing", "--root", root_short]);
    assert_eq!(syncthing["markerDetected"], true);
    assert_eq!(syncthing["underSyncthing"], true);
    let syncthing_plain = jade()
        .args(["--db", &db, "wiki", "syncthing", "--root", root_short])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let syncthing_plain = String::from_utf8(syncthing_plain).expect("utf8");
    assert!(syncthing_plain.contains("marker_detected: true"));
    assert!(syncthing_plain.contains("under_syncthing: true"));
}

#[test]
fn sync_init_config_status_token_and_unpair() {
    let (_dir, db) = temp_db();

    let first = jade_json(&db, &["sync", "init", "--name", "laptop"]);
    assert_eq!(first["display_name"], "laptop");
    let device_id = first["device_id"].as_str().expect("device id").to_owned();
    let renamed = jade_json(&db, &["sync", "init", "--name", "renamed"]);
    assert_eq!(renamed["display_name"], "renamed");
    assert_eq!(renamed["device_id"], device_id);
    let kept = jade_json(&db, &["sync", "init"]);
    assert_eq!(kept["display_name"], "renamed");

    let cfg_out = jade()
        .env("JADE_TEST_SYNC_TOKEN", "env-secret")
        .args([
            "--db",
            &db,
            "--json",
            "sync",
            "config",
            "--enabled",
            "true",
            "--bind",
            "0.0.0.0:7421",
            "--token-env",
            "JADE_TEST_SYNC_TOKEN",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let cfg: Value = serde_json::from_slice(&cfg_out).expect("config json");
    assert_eq!(cfg["enabled"], true);
    assert_eq!(cfg["bind"], "0.0.0.0:7421");
    assert_eq!(cfg["token_set"], true);
    assert!(cfg.get("token").is_none());

    let generated_cfg = jade_json(&db, &["sync", "config", "--generate-token"]);
    assert_eq!(generated_cfg["token_set"], true);
    let generated = generated_cfg["token"]
        .as_str()
        .expect("generated token")
        .to_owned();
    assert!(!generated.is_empty());

    let status = jade_json(&db, &["sync", "status"]);
    assert_eq!(status["device"]["display_name"], "renamed");
    assert_eq!(status["settings"]["enabled"], true);
    assert_eq!(status["settings"]["bind"], "0.0.0.0:7421");
    assert_eq!(status["settings"]["token_set"], true);
    assert!(status["settings"].get("token").is_none());
    let status_show = jade_json(&db, &["sync", "status", "--show-token"]);
    assert_eq!(status_show["settings"]["token"], generated);

    let peer_id = "22222222-2222-2222-2222-222222222222";
    seed_peer(&db, peer_id, "http://192.168.1.50:7421", "peer-secret");
    let status_with_peer = jade_json(&db, &["sync", "status"]);
    let peers = status_with_peer["peers"].as_array().expect("peers");
    assert_eq!(peers.len(), 1);
    assert_eq!(peers[0]["peer_device_id"], peer_id);
    assert_eq!(peers[0]["token_set"], true);
    assert!(peers[0].get("token").is_none());
    let status_with_peer_show = jade_json(&db, &["sync", "status", "--show-token"]);
    assert_eq!(status_with_peer_show["peers"][0]["token"], "peer-secret");

    let dry = jade_json(&db, &["sync", "unpair", "--id", "22222222", "--dry-run"]);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["deleted"], false);
    assert_eq!(dry["id"], peer_id);
    let still_there = jade_json(&db, &["sync", "status"]);
    assert_eq!(still_there["peers"].as_array().expect("peers").len(), 1);

    let unpaired = jade_json(&db, &["sync", "unpair", "--id", "22222222"]);
    assert_eq!(unpaired["deleted"], true);
    assert_eq!(unpaired["id"], peer_id);

    let missing = jade()
        .args([
            "--db",
            &db,
            "--json",
            "sync",
            "unpair",
            "--id",
            "00000000-0000-0000-0000-000000000000",
        ])
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    let missing: Value = serde_json::from_slice(&missing).expect("peer error json");
    assert!(missing["error"]
        .as_str()
        .expect("error message")
        .contains("peer not found"));

    let token_json = jade_json(&db, &["sync", "token"]);
    assert!(token_json["token"].as_str().expect("token").len() >= 16);
    let token_plain = jade()
        .args(["--db", &db, "sync", "token"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(!String::from_utf8(token_plain).unwrap().trim().is_empty());
}
