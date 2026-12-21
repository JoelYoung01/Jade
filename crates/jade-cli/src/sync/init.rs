use jade_core::{ensure_device, set_device_name};

use crate::db::open_cli_db;
use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};

pub fn run(globals: &Globals, name: Option<&str>) -> anyhow::Result<()> {
    let db = open_cli_db(globals.db.clone())?;
    let device = match name {
        Some(name) => set_device_name(&db, name)?,
        None => ensure_device(&db, None)?,
    };

    match globals.effective_format(None) {
        ListFormat::Json => emit_json(&device, globals)?,
        ListFormat::Ndjson => emit_ndjson(std::slice::from_ref(&device), globals)?,
        ListFormat::Csv => emit_csv_rows(
            &["device_id", "display_name", "created_at"],
            &[vec![
                device.device_id.to_string(),
                device.display_name.clone(),
                device.created_at.to_rfc3339(),
            ]],
        ),
        ListFormat::Plain => {
            println!("device_id={}", device.device_id);
            if !device.display_name.is_empty() {
                println!("display_name={}", device.display_name);
            }
        }
    }
    Ok(())
}
