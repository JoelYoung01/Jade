use jade_core::generate_token;

use crate::output::{emit_csv_rows, emit_json, emit_ndjson, Globals, ListFormat};

pub fn run(globals: &Globals) -> anyhow::Result<()> {
    let token = generate_token();
    match globals.effective_format(None) {
        ListFormat::Plain => println!("{token}"),
        ListFormat::Json => emit_json(&serde_json::json!({ "token": token }), globals)?,
        ListFormat::Ndjson => {
            let value = serde_json::json!({ "token": token });
            emit_ndjson(std::slice::from_ref(&value), globals)?;
        }
        ListFormat::Csv => emit_csv_rows(&["token"], &[vec![token]]),
    }
    Ok(())
}
