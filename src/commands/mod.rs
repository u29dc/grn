pub mod config;
pub mod folders;
pub mod health;
pub mod notes;
pub mod tools;

use std::path::PathBuf;

use chrono::{DateTime, NaiveDate};
use serde_json::Value;

use crate::config::{PathOverrides, RuntimeContext, load_runtime};
use crate::error::{CommandError, ProcessExit};
use crate::granola_api::GranolaClient;

pub type CommandResult = Result<CommandOutput, CommandError>;

#[derive(Debug, Clone, Default)]
pub struct CommandMeta {
    pub count: Option<usize>,
    pub total: Option<usize>,
    pub has_more: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub tool: &'static str,
    pub data: Value,
    pub meta: CommandMeta,
    pub exit_status: ProcessExit,
}

#[derive(Debug, Clone, Default)]
pub struct GlobalOptions {
    pub home: Option<PathBuf>,
    pub config_file: Option<PathBuf>,
    pub env_file: Option<PathBuf>,
    pub api_base_url: Option<String>,
}

impl CommandOutput {
    #[must_use]
    pub fn new(tool: &'static str, data: Value) -> Self {
        Self {
            tool,
            data,
            meta: CommandMeta::default(),
            exit_status: ProcessExit::Success,
        }
    }

    #[must_use]
    pub fn with_count(mut self, count: usize) -> Self {
        self.meta.count = Some(count);
        self
    }

    #[must_use]
    pub fn with_total(mut self, total: usize) -> Self {
        self.meta.total = Some(total);
        self
    }

    #[must_use]
    pub fn with_has_more(mut self, has_more: bool) -> Self {
        self.meta.has_more = Some(has_more);
        self
    }

    #[must_use]
    pub const fn with_exit_status(mut self, exit_status: ProcessExit) -> Self {
        self.exit_status = exit_status;
        self
    }
}

impl GlobalOptions {
    #[must_use]
    pub fn path_overrides(&self) -> PathOverrides {
        PathOverrides {
            home: self.home.clone(),
            config_file: self.config_file.clone(),
            env_file: self.env_file.clone(),
        }
    }
}

pub fn runtime(options: &GlobalOptions) -> Result<RuntimeContext, CommandError> {
    load_runtime(&options.path_overrides(), options.api_base_url.as_deref())
}

pub fn build_client(runtime: &RuntimeContext) -> Result<GranolaClient, CommandError> {
    let Some(api_key) = runtime.api_key_value.clone() else {
        return Err(CommandError::blocked(
            "token_missing",
            "Granola API key is not configured",
            format!(
                "Set GRN_API_KEY in the shell or in `{}`",
                runtime.paths.env_file.display()
            ),
        ));
    };

    GranolaClient::new(
        runtime.settings.api_base_url.clone(),
        api_key,
        runtime.settings.request_timeout_ms,
    )
}

pub fn resolve_page_size(
    value: Option<usize>,
    default_value: usize,
) -> Result<usize, CommandError> {
    let page_size = value.unwrap_or(default_value);
    if (1..=30).contains(&page_size) {
        Ok(page_size)
    } else {
        Err(CommandError::failure(
            "invalid_page_size",
            format!("page_size must be between 1 and 30, got {page_size}"),
            "Use --page-size with a value from 1 through 30",
        ))
    }
}

pub fn validate_note_id(note_id: &str) -> Result<(), CommandError> {
    if valid_granola_id(note_id, "not_") {
        Ok(())
    } else {
        Err(CommandError::failure(
            "invalid_note_id",
            format!("note id `{note_id}` is invalid"),
            "Use the `not_` id returned by `grn notes list`",
        ))
    }
}

pub fn validate_folder_id(folder_id: &str) -> Result<(), CommandError> {
    if valid_granola_id(folder_id, "fol_") {
        Ok(())
    } else {
        Err(CommandError::failure(
            "invalid_folder_id",
            format!("folder id `{folder_id}` is invalid"),
            "Use the `fol_` id returned by `grn folders list`",
        ))
    }
}

pub fn validate_date_filter(label: &str, value: Option<&str>) -> Result<(), CommandError> {
    let Some(value) = value else {
        return Ok(());
    };

    if NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok()
        || DateTime::parse_from_rfc3339(value).is_ok()
    {
        return Ok(());
    }

    Err(CommandError::failure(
        "invalid_date",
        format!("{label} must be YYYY-MM-DD or RFC3339, got `{value}`"),
        "Use a date like 2026-01-27 or a timestamp like 2026-01-27T15:30:00Z",
    ))
}

fn valid_granola_id(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|suffix| {
        suffix.len() == 14 && suffix.chars().all(|char| char.is_ascii_alphanumeric())
    })
}
