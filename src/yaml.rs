//! Safe YAML loading: size cap and no anchors/aliases.
//!
//! yaml-rust2 expands aliases by cloning nodes, so a few hundred bytes of
//! nested aliases can allocate gigabytes ("billion laughs"). Pubspecs and
//! lockfiles never need aliases, so they are refused before loading.

use anyhow::{Result, bail};
use yaml_rust2::Yaml;
use yaml_rust2::parser::{Event, Parser};

/// Largest YAML document accepted (pubspec.lock of big apps is ~100 KB).
pub const MAX_YAML_BYTES: usize = 4 * 1024 * 1024;

/// Loads one YAML document, refusing oversized input and anchors or aliases.
pub fn load(text: &str) -> Result<Yaml> {
    if text.len() > MAX_YAML_BYTES {
        bail!("YAML file is too large ({} bytes, limit {})", text.len(), MAX_YAML_BYTES);
    }
    let mut parser = Parser::new_from_str(text);
    loop {
        match parser.next_token() {
            Ok((Event::Alias(_), mark)) => {
                bail!("YAML aliases are not supported (line {})", mark.line());
            }
            Ok((Event::StreamEnd, _)) => break,
            Ok(_) => {}
            Err(e) => bail!("invalid YAML: {e}"),
        }
    }
    let mut docs = yaml_rust2::YamlLoader::load_from_str(text).map_err(|e| anyhow::anyhow!("invalid YAML: {e}"))?;
    if docs.is_empty() {
        return Ok(Yaml::Null);
    }
    Ok(docs.swap_remove(0))
}

/// String value of a key in a mapping.
pub fn str_of<'a>(y: &'a Yaml, key: &str) -> Option<&'a str> {
    y[key].as_str()
}

/// Scalar rendered as a string (versions can be parsed as numbers: `1.0`).
pub fn scalar_string(y: &Yaml) -> Option<String> {
    match y {
        Yaml::String(s) => Some(s.clone()),
        Yaml::Real(s) => Some(s.clone()),
        Yaml::Integer(i) => Some(i.to_string()),
        Yaml::Boolean(b) => Some(b.to_string()),
        _ => None,
    }
}

/// True for the boolean `true` or the string "true".
pub fn is_true(y: &Yaml) -> bool {
    matches!(y, Yaml::Boolean(true)) || matches!(y.as_str(), Some("true"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_simple_map() {
        let y = load("name: foo\nversion: 1.0\n").unwrap();
        assert_eq!(str_of(&y, "name"), Some("foo"));
        assert_eq!(scalar_string(&y["version"]).as_deref(), Some("1.0"));
    }

    #[test]
    fn refuses_aliases() {
        let bomb = "a: &a [x, x]\nb: &b [*a, *a]\nc: [*b, *b]\n";
        let err = load(bomb).unwrap_err().to_string();
        assert!(err.contains("aliases"), "{err}");
    }

    #[test]
    fn refuses_huge_input() {
        let big = "a: ".to_string() + &"x".repeat(MAX_YAML_BYTES + 1);
        assert!(load(&big).is_err());
    }

    #[test]
    fn empty_document_is_null() {
        assert!(load("").unwrap().is_null());
    }
}
