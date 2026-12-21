//! Machine-readable CLI schema (`jade schema` / `jade help --json`).

use clap::{ArgAction, CommandFactory};
use serde_json::{json, Map, Value};

use crate::output::{emit_json_value, Globals};

pub fn run(globals: &Globals) -> anyhow::Result<()> {
    let command = crate::Cli::command();
    let schema = json!({
        "schema_version": 1,
        "name": command.get_name(),
        "version": env!("CARGO_PKG_VERSION"),
        "about": styled(command.get_about()),
        "long_about": styled(command.get_long_about()),
        "args": args_to_value(&command),
        "subcommands": command
            .get_subcommands()
            .map(command_to_value)
            .collect::<Vec<_>>(),
        "conventions": conventions(),
    });
    emit_json_value(&schema, globals.pretty)
}

fn command_to_value(command: &clap::Command) -> Value {
    let subcommands: Vec<Value> = command.get_subcommands().map(command_to_value).collect();
    let mut map = Map::new();
    map.insert("name".into(), json!(command.get_name()));
    map.insert("about".into(), json!(styled(command.get_about())));
    map.insert("long_about".into(), json!(styled(command.get_long_about())));
    map.insert("args".into(), json!(args_to_value(command)));
    if !subcommands.is_empty() {
        map.insert("subcommands".into(), Value::Array(subcommands));
    }
    Value::Object(map)
}

fn args_to_value(command: &clap::Command) -> Vec<Value> {
    command.get_arguments().map(arg_to_value).collect()
}

fn arg_to_value(arg: &clap::Arg) -> Value {
    let action = arg.get_action();
    let multiple = matches!(action, ArgAction::Append);
    let value_names: Vec<String> = arg
        .get_value_names()
        .map(|names| names.iter().map(ToString::to_string).collect())
        .unwrap_or_default();
    let value_name = value_names.first().cloned();
    let default_values: Vec<String> = arg
        .get_default_values()
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    let possible_values: Vec<String> = arg
        .get_possible_values()
        .iter()
        .map(|v| v.get_name().to_owned())
        .collect();
    let short = arg.get_short().map(|c| c.to_string()).unwrap_or_default();

    json!({
        "name": arg.get_id().as_str(),
        "long": arg.get_long(),
        "short": if short.is_empty() { Value::Null } else { json!(short) },
        "value_name": value_name,
        "required": arg.is_required_set(),
        "global": arg.is_global_set(),
        "multiple": multiple,
        "action": format!("{action:?}"),
        "default_values": default_values,
        "possible_values": possible_values,
        "help": styled(arg.get_help()),
    })
}

fn styled(value: Option<&clap::builder::StyledStr>) -> Option<String> {
    value.map(ToString::to_string)
}

fn conventions() -> Value {
    json!({
        "default_json_view": "compact",
        "formats": ["plain", "csv", "json", "ndjson"],
        "short_id_prefixes": true,
        "error_json_format": { "error": "<message>" },
        "id_prefixes": {
            "min_length": 4,
            "case_insensitive": true,
            "hyphen_insensitive": true,
            "ambiguous_lists_up_to": 5
        }
    })
}
