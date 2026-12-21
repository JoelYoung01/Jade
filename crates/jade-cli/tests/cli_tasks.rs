use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

fn jade() -> Command {
    Command::cargo_bin("jade").expect("jade binary")
}

fn temp_db() -> (TempDir, String) {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("test.db");
    (dir, path.to_string_lossy().into_owned())
}

#[test]
fn help_root_and_nested_topics() {
    jade()
        .arg("help")
        .assert()
        .success()
        .stdout(predicate::str::contains("FEATURES"));

    jade()
        .args(["tasks", "update", "status", "help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ALLOWED VALUES"))
        .stdout(predicate::str::contains("inactive"));

    jade()
        .args(["help", "tasks", "add"])
        .assert()
        .success()
        .stdout(predicate::str::contains("jade tasks add"));
}

#[test]
fn crud_round_trip() {
    let (_dir, db) = temp_db();

    let add = jade()
        .args([
            "--db",
            &db,
            "--json",
            "tasks",
            "add",
            "Buy milk",
            "--due",
            "2026-07-22T09:00:00Z",
            "--tag",
            "errands",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Buy milk"))
        .stdout(predicate::str::contains("inactive"))
        .get_output()
        .stdout
        .clone();

    let add_json: serde_json::Value = serde_json::from_slice(&add).expect("add json");
    let id = add_json["id"].as_str().expect("id");

    jade()
        .args(["--db", &db, "tasks", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Buy milk"));

    jade()
        .args([
            "--db",
            &db,
            "--json",
            "tasks",
            "update",
            "--id",
            id,
            "--status",
            "active",
            "--title",
            "Buy oat milk",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Buy oat milk"))
        .stdout(predicate::str::contains("active"));

    jade()
        .args(["--db", &db, "tasks", "delete", "--id", id])
        .assert()
        .success()
        .stdout(predicate::str::contains("Deleted"));

    jade()
        .args(["--db", &db, "tasks", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("(no tasks)"));
}

#[test]
fn list_format_plain_csv_json() {
    let (_dir, db) = temp_db();

    jade()
        .args([
            "--db",
            &db,
            "tasks",
            "add",
            "Format me",
            "--due",
            "2026-07-22T09:00:00Z",
            "--tag",
            "errands",
            "-d",
            "needs milk",
        ])
        .assert()
        .success();

    jade()
        .args(["--db", &db, "tasks", "list", "--format", "plain"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Format me"))
        .stdout(predicate::str::contains("STATUS"));

    let csv = jade()
        .args(["--db", &db, "tasks", "list", "--format", "csv"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with(
            "id,status,due_at,title,description,repeat_cron,tags",
        ))
        .stdout(predicate::str::contains("Format me"))
        .stdout(predicate::str::contains("needs milk"))
        .stdout(predicate::str::contains("errands"))
        .get_output()
        .stdout
        .clone();
    let csv_text = String::from_utf8(csv).expect("utf8");
    assert_eq!(csv_text.lines().count(), 2);

    let json = jade()
        .args(["--db", &db, "tasks", "list", "--format", "json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"title\":\"Format me\""))
        .stdout(predicate::str::contains("\"tags\":[\"errands\"]"))
        .get_output()
        .stdout
        .clone();
    let tasks: serde_json::Value = serde_json::from_slice(&json).expect("list json");
    let arr = tasks.as_array().expect("array");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["title"], "Format me");
    assert_eq!(arr[0]["tags"], serde_json::json!(["errands"]));

    // Global --json still works as a shorthand for list JSON output (compact).
    jade()
        .args(["--db", &db, "--json", "tasks", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"title\":\"Format me\""))
        .stdout(predicate::str::contains("\"tags\":[\"errands\"]"));

    // --pretty indents JSON.
    jade()
        .args(["--db", &db, "--json", "--pretty", "tasks", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"title\": \"Format me\""));

    // --view full emits nested tag objects.
    let full = jade()
        .args(["--db", &db, "--json", "--view", "full", "tasks", "list"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let full_json: serde_json::Value = serde_json::from_slice(&full).expect("list full json");
    assert_eq!(full_json[0]["tags"][0]["name"], "errands");
    assert!(full_json[0]["tags"][0]["id"].is_string());
}

#[test]
fn history_shows_create_and_update() {
    let (_dir, db) = temp_db();

    let add = jade()
        .args([
            "--db",
            &db,
            "--json",
            "tasks",
            "add",
            "History me",
            "--due",
            "2026-07-22T09:00:00Z",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let add_json: serde_json::Value = serde_json::from_slice(&add).expect("add json");
    let id = add_json["id"].as_str().expect("id");

    jade()
        .args([
            "--db", &db, "tasks", "update", "--id", id, "--status", "active",
        ])
        .assert()
        .success();

    jade()
        .args(["--db", &db, "tasks", "history", "--id", id])
        .assert()
        .success()
        .stdout(predicate::str::contains("updated"))
        .stdout(predicate::str::contains("created"))
        .stdout(predicate::str::contains("status: inactive -> active"));

    let history = jade()
        .args(["--db", &db, "--json", "tasks", "history", "--id", id])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let events: serde_json::Value = serde_json::from_slice(&history).expect("history json");
    let arr = events.as_array().expect("array");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["event_type"], "updated");
    assert_eq!(arr[1]["event_type"], "created");
}

#[test]
fn update_requires_field() {
    let (_dir, db) = temp_db();

    let add = jade()
        .args(["--db", &db, "--json", "tasks", "add", "Keep"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let add_json: serde_json::Value = serde_json::from_slice(&add).expect("add json");
    let id = add_json["id"].as_str().expect("id");

    jade()
        .args(["--db", &db, "tasks", "update", "--id", id])
        .assert()
        .failure()
        .stderr(predicate::str::contains("no fields to update"));
}

#[test]
fn update_tags_replaces_and_clears() {
    let (_dir, db) = temp_db();

    let add = jade()
        .args([
            "--db", &db, "--json", "tasks", "add", "Tag me", "--tag", "old",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let add_json: serde_json::Value = serde_json::from_slice(&add).expect("add json");
    let id = add_json["id"].as_str().expect("id");

    let updated = jade()
        .args([
            "--db", &db, "--json", "tasks", "update", "--id", id, "--tag", "errands", "--tag",
            "urgent",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let updated_json: serde_json::Value = serde_json::from_slice(&updated).expect("update json");
    assert_eq!(
        updated_json["tags"],
        serde_json::json!(["errands", "urgent"])
    );

    let updated_full = jade()
        .args([
            "--db", &db, "--json", "--view", "full", "tasks", "update", "--id", id, "--tag",
            "errands", "--tag", "urgent",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let updated_full_json: serde_json::Value =
        serde_json::from_slice(&updated_full).expect("update full json");
    let tags: Vec<_> = updated_full_json["tags"]
        .as_array()
        .expect("tags array")
        .iter()
        .map(|tag| tag["name"].as_str().expect("tag name"))
        .collect();
    assert_eq!(tags, vec!["errands", "urgent"]);

    let cleared = jade()
        .args([
            "--db",
            &db,
            "--json",
            "tasks",
            "update",
            "--id",
            id,
            "--clear-tags",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let cleared_json: serde_json::Value = serde_json::from_slice(&cleared).expect("clear json");
    assert_eq!(cleared_json["tags"], serde_json::json!([]));

    jade()
        .args([
            "--db",
            &db,
            "tasks",
            "update",
            "--id",
            id,
            "--tag",
            "x",
            "--clear-tags",
        ])
        .assert()
        .failure();
}

#[test]
fn update_batches_multiple_ids() {
    let (_dir, db) = temp_db();

    let mut ids = Vec::new();
    for title in ["First", "Second"] {
        let add = jade()
            .args(["--db", &db, "--json", "tasks", "add", title])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let add_json: serde_json::Value = serde_json::from_slice(&add).expect("add json");
        ids.push(add_json["id"].as_str().expect("id").to_owned());
    }

    let batch = jade()
        .args([
            "--db", &db, "--json", "tasks", "update", "--id", &ids[0], "--id", &ids[1], "--status",
            "active", "--tag", "batch",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let batch_json: serde_json::Value = serde_json::from_slice(&batch).expect("batch json");
    let arr = batch_json.as_array().expect("batch array");
    assert_eq!(arr.len(), 2);
    for task in arr {
        assert_eq!(task["status"], "active");
        assert_eq!(task["tags"][0], "batch");
    }

    // Comma-separated ids work too.
    jade()
        .args([
            "--db",
            &db,
            "tasks",
            "update",
            "--id",
            &format!("{},{}", ids[0], ids[1]),
            "--status",
            "complete",
        ])
        .assert()
        .success();

    jade()
        .args(["--db", &db, "tasks", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("complete"));

    // Missing id aborts the whole batch before any task is mutated.
    let before = jade()
        .args(["--db", &db, "--json", "tasks", "list"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    jade()
        .args([
            "--db",
            &db,
            "tasks",
            "update",
            "--id",
            &ids[0],
            "--id",
            "00000000-0000-0000-0000-000000000000",
            "--title",
            "Should not apply",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("task not found"));
    let after = jade()
        .args(["--db", &db, "--json", "tasks", "list"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(before, after);
}

#[test]
fn help_topic_update_tags() {
    jade()
        .args(["tasks", "update", "tags", "help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--clear-tags"));
}

#[test]
fn wiki_roots_list_search() {
    let wiki_dir = TempDir::new().expect("wiki dir");
    let note = wiki_dir.path().join("hello.md");
    std::fs::write(
        &note,
        "---\ntitle: Hello Wiki\ntags:\n  - demo\n---\n# Hello Wiki\n\nBody.\n",
    )
    .expect("write note");

    let (_dir, db) = temp_db();
    let path = wiki_dir.path().to_string_lossy().into_owned();

    jade()
        .args([
            "--db", &db, "wiki", "roots", "add", &path, "--label", "Demo",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Demo"));

    jade()
        .args(["--db", &db, "wiki", "list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Hello Wiki"));

    jade()
        .args(["--db", &db, "wiki", "search", "Hello"])
        .assert()
        .success()
        .stdout(predicate::str::contains("hello.md"));

    jade()
        .args(["wiki", "help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("filesystem markdown wiki"));
}
