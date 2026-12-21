//! Resolve full UUIDs or unambiguous short hex prefixes against a list of items.

use anyhow::{anyhow, Result};
use uuid::Uuid;

/// Resolve `input` to a UUID from `items` (id, human label).
///
/// - Full UUIDs match exactly (and error with `{kind} not found` if absent).
/// - Otherwise a hyphen-insensitive hex prefix of at least 4 characters matches
///   the normalized UUID strings.
pub fn resolve_id<I, S>(input: &str, items: I, kind: &str) -> Result<Uuid>
where
    I: IntoIterator<Item = (Uuid, S)>,
    S: AsRef<str>,
{
    let items: Vec<(Uuid, String)> = items
        .into_iter()
        .map(|(id, label)| (id, label.as_ref().to_owned()))
        .collect();
    let trimmed = input.trim();

    if let Ok(uuid) = Uuid::parse_str(trimmed) {
        if items.iter().any(|(id, _)| *id == uuid) {
            return Ok(uuid);
        }
        return Err(anyhow!("{kind} not found: {input}"));
    }

    let normalized = trimmed.to_ascii_lowercase().replace('-', "");
    if normalized.is_empty() {
        return Err(anyhow!("{kind} id is required"));
    }
    if !normalized.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(anyhow!(
            "invalid {kind} id '{input}' (expected a UUID or at least 4 hex characters)"
        ));
    }
    if normalized.len() < 4 {
        return Err(anyhow!(
            "{kind} id prefix '{input}' is too short (use at least 4 hex characters)"
        ));
    }

    let matches: Vec<&(Uuid, String)> = items
        .iter()
        .filter(|(id, _)| id.to_string().replace('-', "").starts_with(&normalized))
        .collect();

    match matches.as_slice() {
        [] => Err(anyhow!("{kind} not found: {input}")),
        [(id, _)] => Ok(*id),
        _ => {
            let mut parts: Vec<String> = matches
                .iter()
                .take(5)
                .map(|(id, label)| {
                    let raw = id.to_string();
                    let short_id = &raw[..8];
                    if label.is_empty() {
                        short_id.to_owned()
                    } else {
                        format!("{short_id} ({label})")
                    }
                })
                .collect();
            if matches.len() > 5 {
                parts.push(format!("… (+{} more)", matches.len() - 5));
            }
            Err(anyhow!(
                "ambiguous {kind} id prefix '{input}' matches: {}",
                parts.join(", ")
            ))
        }
    }
}

/// Split a comma-separated list of ids, trimming whitespace and dropping empties.
#[cfg(test)]
#[must_use]
pub fn parse_id_list(input: &str) -> Vec<String> {
    input
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixtures() -> Vec<(Uuid, String)> {
        vec![
            (
                Uuid::parse_str("11111111-1111-1111-1111-111111111111").unwrap(),
                "Alpha".into(),
            ),
            (
                Uuid::parse_str("11112222-2222-2222-2222-222222222222").unwrap(),
                "Beta".into(),
            ),
            (
                Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap(),
                "Gamma".into(),
            ),
        ]
    }

    #[test]
    fn resolves_exact_and_unique_prefix() {
        let items = fixtures();
        let exact = Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap();
        assert_eq!(
            resolve_id(&exact.to_string(), items.clone(), "task").unwrap(),
            exact
        );
        assert_eq!(
            resolve_id("3333", items.clone(), "task").unwrap(),
            exact,
            "short prefix"
        );
        assert_eq!(
            resolve_id("11112222", items.clone(), "task").unwrap(),
            Uuid::parse_str("11112222-2222-2222-2222-222222222222").unwrap()
        );
    }

    #[test]
    fn errors_for_ambiguous_missing_and_invalid() {
        let items = fixtures();
        let err = resolve_id("1111", items.clone(), "task").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("ambiguous task id prefix '1111' matches:"));
        assert!(msg.contains("11111111 (Alpha)"));
        assert!(msg.contains("11112222 (Beta)"));

        let err = resolve_id(
            "00000000-0000-0000-0000-000000000000",
            items.clone(),
            "task",
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "task not found: 00000000-0000-0000-0000-000000000000"
        );
        assert!(resolve_id("zzzz", items.clone(), "task").is_err());
        assert!(resolve_id("ab", items, "task").is_err());
    }

    #[test]
    fn parses_comma_lists() {
        assert_eq!(parse_id_list(" abc, def ,, "), vec!["abc", "def"]);
    }
}
