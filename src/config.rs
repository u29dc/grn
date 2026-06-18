use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::env::{EnvValueSource, ResolvedEnvVar, resolve_env_var};
use crate::error::CommandError;

const DEFAULT_API_BASE_URL: &str = "https://public-api.granola.ai";
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const DEFAULT_PAGE_SIZE: usize = 10;

#[derive(Debug, Clone, Default)]
pub struct PathOverrides {
    pub home: Option<PathBuf>,
    pub config_file: Option<PathBuf>,
    pub env_file: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrnPaths {
    pub home: PathBuf,
    pub config_file: PathBuf,
    pub env_file: PathBuf,
    pub temp_dir: PathBuf,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileConfig {
    #[serde(alias = "api_base_url")]
    pub api_base_url: Option<String>,
    #[serde(alias = "request_timeout_ms")]
    pub request_timeout_ms: Option<u64>,
    #[serde(alias = "default_page_size")]
    pub default_page_size: Option<usize>,
    pub auth: AuthConfig,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AuthConfig {
    #[serde(alias = "api_key")]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretInfo {
    pub present: bool,
    pub key: Option<String>,
    pub source: Option<String>,
    pub masked: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSettings {
    pub api_base_url: String,
    pub request_timeout_ms: u64,
    pub default_page_size: usize,
    pub api_key: SecretInfo,
}

#[derive(Debug, Clone)]
pub struct RuntimeContext {
    pub paths: GrnPaths,
    pub file_exists: bool,
    pub env_exists: bool,
    pub file_config: Option<FileConfig>,
    pub settings: ResolvedSettings,
    pub api_key_value: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConfigInspection {
    pub paths: GrnPaths,
    pub file_exists: bool,
    pub env_exists: bool,
    pub file_config: Option<FileConfig>,
    pub parse_error: Option<String>,
    pub settings: ResolvedSettings,
    pub api_key_value: Option<String>,
}

pub fn inspect_runtime(overrides: &PathOverrides, api_base_url: Option<&str>) -> ConfigInspection {
    let paths = resolve_paths(overrides);
    let file_exists = paths.config_file.exists();
    let env_exists = paths.env_file.exists();

    let (file_config, parse_error) = match load_file_config(&paths.config_file) {
        Ok(config) => (config, None),
        Err(error) => (None, Some(error)),
    };

    let api_key = resolve_env_var(&["GRN_API_KEY"], &paths.env_file);
    let config_key = file_config
        .as_ref()
        .and_then(|config| non_empty(config.auth.api_key.clone()));
    let api_key_info = api_key.as_ref().map_or_else(
        || {
            config_key
                .as_ref()
                .map_or_else(SecretInfo::missing, |value| {
                    SecretInfo::from_config("auth.api_key", value)
                })
        },
        SecretInfo::from_env_var,
    );
    let api_key_value = api_key.map(|value| value.value).or(config_key);

    let api_base = api_base_url
        .map(ToOwned::to_owned)
        .or_else(|| resolve_env_var(&["GRN_API_BASE_URL"], &paths.env_file).map(|item| item.value))
        .or_else(|| {
            file_config
                .as_ref()
                .and_then(|config| non_empty(config.api_base_url.clone()))
        })
        .unwrap_or_else(|| DEFAULT_API_BASE_URL.to_owned());

    let timeout_ms = resolve_env_var(&["GRN_REQUEST_TIMEOUT_MS"], &paths.env_file)
        .and_then(|item| item.value.parse::<u64>().ok())
        .or_else(|| {
            file_config
                .as_ref()
                .and_then(|config| config.request_timeout_ms)
        })
        .unwrap_or(DEFAULT_TIMEOUT_MS);

    let default_page_size = resolve_env_var(&["GRN_DEFAULT_PAGE_SIZE"], &paths.env_file)
        .and_then(|item| item.value.parse::<usize>().ok())
        .or_else(|| {
            file_config
                .as_ref()
                .and_then(|config| config.default_page_size)
        })
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, 30);

    ConfigInspection {
        paths,
        file_exists,
        env_exists,
        file_config,
        parse_error,
        settings: ResolvedSettings {
            api_base_url: api_base,
            request_timeout_ms: timeout_ms,
            default_page_size,
            api_key: api_key_info,
        },
        api_key_value,
    }
}

pub fn load_runtime(
    overrides: &PathOverrides,
    api_base_url: Option<&str>,
) -> Result<RuntimeContext, CommandError> {
    let inspection = inspect_runtime(overrides, api_base_url);
    if let Some(error) = inspection.parse_error {
        return Err(CommandError::blocked(
            "config_parse_error",
            format!("failed to parse config file: {error}"),
            format!(
                "Fix TOML syntax in `{}` or pass --config-file",
                inspection.paths.config_file.display()
            ),
        ));
    }

    Ok(RuntimeContext {
        paths: inspection.paths,
        file_exists: inspection.file_exists,
        env_exists: inspection.env_exists,
        file_config: inspection.file_config,
        settings: inspection.settings,
        api_key_value: inspection.api_key_value,
    })
}

pub fn resolve_paths(overrides: &PathOverrides) -> GrnPaths {
    let home = overrides
        .home
        .clone()
        .map(make_absolute)
        .unwrap_or_else(default_home);
    let config_file = overrides
        .config_file
        .clone()
        .map(make_absolute)
        .unwrap_or_else(|| home.join("grn.config.toml"));
    let env_file = overrides
        .env_file
        .clone()
        .map(make_absolute)
        .unwrap_or_else(|| home.join(".env"));
    let temp_dir = home.join("tmp");

    GrnPaths {
        home,
        config_file,
        env_file,
        temp_dir,
    }
}

pub fn sanitized_file_config(config: Option<&FileConfig>) -> serde_json::Value {
    let Some(config) = config else {
        return serde_json::Value::Null;
    };

    let api_key = config
        .auth
        .api_key
        .as_ref()
        .and_then(|value| {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| SecretInfo::from_config("auth.api_key", trimmed))
        })
        .unwrap_or_else(SecretInfo::missing);

    serde_json::json!({
        "apiBaseUrl": config.api_base_url,
        "requestTimeoutMs": config.request_timeout_ms,
        "defaultPageSize": config.default_page_size,
        "auth": {
            "apiKey": api_key,
        }
    })
}

fn load_file_config(path: &Path) -> Result<Option<FileConfig>, String> {
    match fs::read_to_string(path) {
        Ok(content) => toml::from_str::<FileConfig>(&content)
            .map(Some)
            .map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn default_home() -> PathBuf {
    if let Some(path) = std::env::var_os("GRN_HOME") {
        return PathBuf::from(path);
    }
    if let Some(path) = std::env::var_os("TOOLS_HOME") {
        return PathBuf::from(path).join("grn");
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".tools")
        .join("grn")
}

fn make_absolute(path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        return path;
    }

    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(path)
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.and_then(|item| {
        let trimmed = item.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    })
}

impl SecretInfo {
    #[must_use]
    pub fn missing() -> Self {
        Self {
            present: false,
            key: None,
            source: None,
            masked: None,
        }
    }

    #[must_use]
    pub fn from_env_var(resolved: &ResolvedEnvVar) -> Self {
        Self {
            present: true,
            key: Some(resolved.key.clone()),
            source: Some(match resolved.source {
                EnvValueSource::Process => "process".to_owned(),
                EnvValueSource::EnvFile => "envFile".to_owned(),
            }),
            masked: Some(mask_secret(&resolved.value)),
        }
    }

    #[must_use]
    pub fn from_config(key: &str, value: &str) -> Self {
        Self {
            present: true,
            key: Some(key.to_owned()),
            source: Some("configFile".to_owned()),
            masked: Some(mask_secret(value)),
        }
    }
}

fn mask_secret(value: &str) -> String {
    let chars = value.chars().collect::<Vec<_>>();
    if chars.len() <= 8 {
        return "****".to_owned();
    }

    let prefix = chars.iter().take(4).collect::<String>();
    let suffix = chars
        .iter()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<String>();
    format!("{prefix}...{suffix}")
}
