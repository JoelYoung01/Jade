use jade_core::sync_all_peers;

use crate::db::open_cli_db;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};

pub fn run(globals: &Globals) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    let report = sync_all_peers(&db)?;

    match globals.effective_format(None) {
        ListFormat::Json => emit_json(&report, globals)?,
        ListFormat::Ndjson => emit_ndjson(&report.peers, globals)?,
        ListFormat::Csv => {
            let headers = ["peer_device_id", "pulled", "pushed", "skipped", "error"];
            let rows: Vec<Vec<String>> = report
                .peers
                .iter()
                .map(|p| {
                    vec![
                        p.peer_device_id.clone(),
                        p.pulled.to_string(),
                        p.pushed.to_string(),
                        p.skipped.to_string(),
                        p.error.clone().unwrap_or_default(),
                    ]
                })
                .collect();
            emit_csv_rows(&headers, &rows);
        }
        ListFormat::Plain => {
            if report.peers.is_empty() {
                println!("no peers configured (jade sync pair <url> --token …)");
            } else {
                for p in &report.peers {
                    match &p.error {
                        Some(err) => println!("{} ERROR {err}", p.peer_device_id),
                        None => println!(
                            "{} pulled={} skipped={} pushed={}",
                            p.peer_device_id, p.pulled, p.skipped, p.pushed
                        ),
                    }
                }
            }
        }
    }
    Ok(())
}
