use serde_json::{Value, json};

use crate::commands::{CommandOutput, CommandResult, GlobalOptions};
use crate::config::{ConfigInspection, inspect_runtime, load_runtime, sanitized_file_config};
use crate::error::ProcessExit;

pub fn show(options: &GlobalOptions) -> CommandResult {
    let runtime = load_runtime(&options.path_overrides(), options.api_base_url.as_deref())?;
    let data = present_config(&ConfigInspection {
        paths: runtime.paths.clone(),
        file_exists: runtime.file_exists,
        env_exists: runtime.env_exists,
        file_config: runtime.file_config.clone(),
        parse_error: None,
        settings: runtime.settings.clone(),
        api_key_value: runtime.api_key_value.clone(),
    });

    Ok(CommandOutput::new("config.show", data))
}

pub fn validate(options: &GlobalOptions) -> CommandResult {
    let inspection = inspect_runtime(&options.path_overrides(), options.api_base_url.as_deref());
    let mut warnings = Vec::new();
    if !inspection.file_exists {
        warnings.push("config file is optional and currently absent".to_owned());
    }
    if !inspection.env_exists {
        warnings.push(
            "env file is missing; grn is relying on process environment or config only".to_owned(),
        );
    }
    if !inspection.settings.api_key.present {
        warnings.push("GRN_API_KEY is missing; Granola API commands will be blocked".to_owned());
    }
    if inspection.parse_error.is_some() {
        warnings.push("config file contains invalid TOML".to_owned());
    }

    let data = json!({
        "valid": inspection.parse_error.is_none(),
        "warnings": warnings,
        "config": present_config(&inspection),
    });

    let exit_status = if inspection.parse_error.is_some() {
        ProcessExit::Failure
    } else {
        ProcessExit::Success
    };

    Ok(CommandOutput::new("config.validate", data).with_exit_status(exit_status))
}

fn present_config(inspection: &ConfigInspection) -> Value {
    json!({
        "paths": inspection.paths,
        "configFileExists": inspection.file_exists,
        "envFileExists": inspection.env_exists,
        "granola": {
            "apiBaseUrl": inspection.settings.api_base_url,
            "requestTimeoutMs": inspection.settings.request_timeout_ms,
            "defaultPageSize": inspection.settings.default_page_size,
            "apiKey": inspection.settings.api_key,
        },
        "defaults": {
            "pageSize": inspection.settings.default_page_size,
        },
        "fileConfig": sanitized_file_config(inspection.file_config.as_ref()),
    })
}
