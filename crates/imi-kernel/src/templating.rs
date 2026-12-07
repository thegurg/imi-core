//! Fuzztag-lite parameter templating (idea borrowed from Yakit's Fuzztag,
//! reimplemented from scratch — no AGPL code used).
//!
//! Supported tags:
//! - `{{int(1-10)}}` — every integer in the inclusive range
//! - `{{list(a,b,c)}}` — explicit alternatives
//! - `{{file(path)}}` — one value per line of a file
//! - `{{env:VAR}}` — an environment variable value
//!
//! Multiple tags in one string produce the Cartesian product of alternatives.

use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::path::Path;

const MAX_EXPANSIONS: usize = 1000;

/// Expand all tags in a string into concrete values.
pub fn expand(input: &str) -> Result<Vec<String>> {
    let mut values = vec![input.to_string()];

    while let Some((start, end, tag)) = find_tag(&values[0]) {
        let alternatives = resolve_tag(tag)?;
        let mut next = Vec::with_capacity(values.len().saturating_mul(alternatives.len()));
        for value in &values {
            for alt in &alternatives {
                next.push(format!("{}{}{}", &value[..start], alt, &value[end..]));
            }
        }
        if next.len() > MAX_EXPANSIONS {
            bail!("template expands to too many values (limit {MAX_EXPANSIONS})");
        }
        values = next;
    }

    Ok(values)
}

/// Find the first `{{...}}` tag in a string, returning byte offsets.
fn find_tag(input: &str) -> Option<(usize, usize, &str)> {
    let start = input.find("{{")?;
    let rest = &input[start + 2..];
    let end_rel = rest.find("}}")?;
    let end = start + 2 + end_rel + 2;
    Some((start, end, &rest[..end_rel]))
}

fn resolve_tag(tag: &str) -> Result<Vec<String>> {
    let tag = tag.trim();
    if let Some(inner) = tag.strip_prefix("int(").and_then(|s| s.strip_suffix(')')) {
        let (a, b) = inner
            .split_once('-')
            .ok_or_else(|| anyhow::anyhow!("invalid int tag: {{{{{}}}}}", tag))?;
        let a: i64 = a.trim().parse()?;
        let b: i64 = b.trim().parse()?;
        if a > b || b - a > MAX_EXPANSIONS as i64 {
            bail!("invalid int range: {a}-{b}");
        }
        return Ok((a..=b).map(|n| n.to_string()).collect());
    }
    if let Some(inner) = tag.strip_prefix("list(").and_then(|s| s.strip_suffix(')')) {
        return Ok(inner.split(',').map(|s| s.trim().to_string()).collect());
    }
    if let Some(inner) = tag.strip_prefix("file(").and_then(|s| s.strip_suffix(')')) {
        let path = Path::new(inner.trim());
        let content = std::fs::read_to_string(path)?;
        return Ok(content
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(MAX_EXPANSIONS)
            .collect());
    }
    if let Some(var) = tag.strip_prefix("env:") {
        return Ok(vec![std::env::var(var.trim()).unwrap_or_default()]);
    }
    bail!("unknown template tag: {{{{{}}}}}", tag)
}

/// Expand a map of config values, returning all combinations.
pub fn expand_config(config: &BTreeMap<String, String>) -> Result<Vec<BTreeMap<String, String>>> {
    let mut result = vec![BTreeMap::new()];
    for (key, value) in config {
        let alternatives = expand(value)?;
        let mut next = Vec::new();
        for combo in &result {
            for alt in &alternatives {
                let mut combo = combo.clone();
                combo.insert(key.clone(), alt.clone());
                next.push(combo);
            }
        }
        result = next;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_int_range() {
        assert_eq!(expand("{{int(1-3)}}").unwrap(), vec!["1", "2", "3"]);
    }

    #[test]
    fn expands_list_and_env() {
        std::env::set_var("IMI_TEST_VAR", "hello");
        assert_eq!(expand("{{list(a,b)}}").unwrap(), vec!["a", "b"]);
        assert_eq!(expand("{{env:IMI_TEST_VAR}}").unwrap(), vec!["hello"]);
    }

    #[test]
    fn expands_cartesian_product() {
        let out = expand("{{int(1-2)}}-{{list(x,y)}}").unwrap();
        assert_eq!(out, vec!["1-x", "1-y", "2-x", "2-y"]);
    }

    #[test]
    fn plain_string_is_single_value() {
        assert_eq!(
            expand("https://example.com").unwrap(),
            vec!["https://example.com"]
        );
    }
}
