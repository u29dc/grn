use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvValueSource {
    Process,
    EnvFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEnvVar {
    pub key: String,
    pub value: String,
    pub source: EnvValueSource,
}

pub fn resolve_env_var(keys: &[&str], env_file: &Path) -> Option<ResolvedEnvVar> {
    for key in keys {
        if let Ok(value) = std::env::var(key)
            && !value.is_empty()
        {
            return Some(ResolvedEnvVar {
                key: (*key).to_owned(),
                value,
                source: EnvValueSource::Process,
            });
        }
    }

    let env_values = load_env_file(env_file);
    for key in keys {
        if let Some(value) = env_values.get(*key)
            && !value.is_empty()
        {
            return Some(ResolvedEnvVar {
                key: (*key).to_owned(),
                value: value.clone(),
                source: EnvValueSource::EnvFile,
            });
        }
    }

    None
}

fn load_env_file(path: &Path) -> HashMap<String, String> {
    let Ok(content) = fs::read_to_string(path) else {
        return HashMap::new();
    };

    content
        .lines()
        .filter_map(parse_env_line)
        .collect::<HashMap<_, _>>()
}

fn parse_env_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let (key, value) = trimmed.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }

    Some((key.to_owned(), unquote(value.trim()).to_owned()))
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|inner| inner.strip_suffix('\''))
        })
        .unwrap_or(value)
}
