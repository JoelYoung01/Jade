mod topics;

use clap::{Command, CommandFactory};

/// Print rich help for a topic path such as `["tasks", "update", "status"]`.
/// An empty path shows the root overview.
pub fn print_topic(path: &[String]) -> anyhow::Result<()> {
    let key = path
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    let page = topics::lookup(&key).ok_or_else(|| unknown_topic_error(&key))?;
    println!("{page}");
    Ok(())
}

fn unknown_topic_error(key: &str) -> anyhow::Error {
    let display = if key.is_empty() { "(root)" } else { key };
    let mut msg = format!("unknown help topic '{display}'");
    let suggestions = topics::suggest(key);
    if !suggestions.is_empty() {
        msg.push_str("\n\nMatching topics:");
        for topic in suggestions {
            msg.push_str(&format!("\n  jade {topic} help"));
        }
    }
    msg.push_str("\n\nTry: jade help\n     jade tasks help\n     jade tasks update status help");
    anyhow::anyhow!(msg)
}

/// If `args` (without program name) requests rich help, return the topic path.
///
/// Recognizes:
/// - `help [path…]`
/// - `… help` (trailing help at any depth)
pub fn extract_help_path(args: &[String]) -> Option<Vec<String>> {
    if args.is_empty() {
        return None;
    }

    let tokens = non_flag_tokens(args);
    if tokens.is_empty() {
        return None;
    }

    if tokens[0] == "help" {
        return Some(tokens[1..].to_vec());
    }

    if let Some(idx) = tokens.iter().position(|t| t == "help") {
        return Some(tokens[..idx].to_vec());
    }

    None
}

fn non_flag_tokens(args: &[String]) -> Vec<String> {
    let root = crate::Cli::command();
    let mut commands: Vec<&Command> = vec![&root];
    let mut out = Vec::new();
    let mut skip_next = false;

    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        // POSIX end-of-options: skip and keep scanning (do not drop later tokens).
        // `just cli -- help` / `cargo run … -- -- help` otherwise hides `help`.
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') {
            if flag_takes_value(&commands, arg) {
                skip_next = true;
            }
            continue;
        }
        out.push(arg.clone());
        if let Some(current) = commands.last().copied() {
            if let Some(next) = current.find_subcommand(arg.as_str()) {
                commands.push(next);
            }
        }
    }
    out
}

/// Whether `flag` (with optional `=value` or attached short value) consumes the
/// following argument, based on the clap command tree at the current subcommand path.
fn flag_takes_value(commands: &[&Command], flag: &str) -> bool {
    // `--name=value`: value already attached, do not consume next token.
    if let Some(long) = flag.strip_prefix("--") {
        let name = long.split_once('=').map_or(long, |(n, _)| n);
        if long.contains('=') {
            return false;
        }
        return find_long_arg(commands, name).is_some_and(|arg| arg.get_action().takes_values());
    }

    if let Some(rest) = flag.strip_prefix('-') {
        let Some(short) = rest.chars().next() else {
            return false;
        };
        let Some(arg) = find_short_arg(commands, short) else {
            return false;
        };
        if !arg.get_action().takes_values() {
            return false;
        }
        // `-dvalue`: attached value, do not consume the next token.
        return rest.chars().count() == 1;
    }

    false
}

fn find_long_arg<'a>(commands: &[&'a Command], name: &str) -> Option<&'a clap::Arg> {
    commands
        .iter()
        .rev()
        .flat_map(|c| c.get_arguments())
        .find(|arg| {
            arg.get_long() == Some(name)
                || arg
                    .get_all_aliases()
                    .is_some_and(|aliases| aliases.iter().any(|alias| *alias == name))
        })
}

fn find_short_arg<'a>(commands: &[&'a Command], short: char) -> Option<&'a clap::Arg> {
    commands
        .iter()
        .rev()
        .flat_map(|c| c.get_arguments())
        .find(|arg| {
            arg.get_short() == Some(short)
                || arg
                    .get_all_short_aliases()
                    .is_some_and(|aliases| aliases.contains(&short))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_help_path() {
        let args = vec![
            "tasks".into(),
            "update".into(),
            "status".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["tasks".into(), "update".into(), "status".into()])
        );
    }

    #[test]
    fn leading_help_path() {
        let args = vec!["help".into(), "tasks".into(), "add".into()];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["tasks".into(), "add".into()])
        );
    }

    #[test]
    fn help_ignores_flags() {
        let args = vec![
            "--db".into(),
            "x.db".into(),
            "tasks".into(),
            "list".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["tasks".into(), "list".into()])
        );
    }

    #[test]
    fn help_after_end_of_options() {
        let args = vec!["--".into(), "help".into()];
        assert_eq!(extract_help_path(&args), Some(vec![]));

        let args = vec!["--".into(), "tasks".into(), "add".into(), "help".into()];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["tasks".into(), "add".into()])
        );
    }

    #[test]
    fn clap_introspection_handles_sync_flags() {
        let args = vec![
            "sync".into(),
            "serve".into(),
            "--token".into(),
            "abc".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["sync".into(), "serve".into()])
        );

        let args = vec![
            "sync".into(),
            "init".into(),
            "--name".into(),
            "laptop".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["sync".into(), "init".into()])
        );
    }

    #[test]
    fn clap_introspection_handles_equals_and_attached_values() {
        let args = vec![
            "sync".into(),
            "init".into(),
            "--name=laptop".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["sync".into(), "init".into()])
        );

        let args = vec![
            "--db=x.db".into(),
            "tasks".into(),
            "list".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["tasks".into(), "list".into()])
        );

        let args = vec![
            "tasks".into(),
            "add".into(),
            "-dnotes".into(),
            "help".into(),
        ];
        assert_eq!(
            extract_help_path(&args),
            Some(vec!["tasks".into(), "add".into()])
        );
    }

    #[test]
    fn unknown_topic_suggests_matching_topics() {
        let page = topics::lookup("tasks lits");
        assert!(page.is_none());
        let suggestions = topics::suggest("tasks lits");
        assert!(suggestions.iter().any(|topic| topic.starts_with("tasks ")));
        let suggestions = topics::suggest("wiki roo");
        assert!(suggestions.contains(&"wiki roots"));
    }
}
