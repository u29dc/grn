use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::commands::{CommandOutput, CommandResult, GlobalOptions};
use crate::config::{inspect_runtime, sanitized_file_config};
use crate::error::{CommandError, ProcessExit};
use crate::granola_api::{GranolaClient, ListFoldersOptions};

#[derive(Debug, Clone, Serialize)]
struct HealthCheck {
    id: String,
    label: String,
    status: String,
    severity: String,
    detail: String,
    fix: Value,
}

#[derive(Debug, Clone, Default)]
struct Summary {
    ok: usize,
    degraded: usize,
    blocking: usize,
}

pub fn run(options: &GlobalOptions) -> CommandResult {
    let inspection = inspect_runtime(&options.path_overrides(), options.api_base_url.as_deref());
    let mut checks = vec![
        check_writable_dir("dir.home", "Directory: home", &inspection.paths.home),
        check_writable_dir("dir.temp", "Directory: temp", &inspection.paths.temp_dir),
        check_presence(
            "config",
            "Configuration File",
            &inspection.paths.config_file,
            inspection.file_exists,
        ),
        check_presence(
            "env",
            "Environment File",
            &inspection.paths.env_file,
            inspection.env_exists,
        ),
        check_api_base_url(&inspection.settings.api_base_url),
        check_token(
            inspection.settings.api_key.present,
            &inspection.paths.env_file,
        ),
    ];

    if let Some(parse_error) = inspection.parse_error.as_deref() {
        checks.push(HealthCheck {
            id: "config.parse".to_owned(),
            label: "Configuration Parse".to_owned(),
            status: "error".to_owned(),
            severity: "blocking".to_owned(),
            detail: parse_error.to_owned(),
            fix: json!([format!(
                "Fix TOML syntax in {}",
                inspection.paths.config_file.display()
            )]),
        });
    }

    if inspection.parse_error.is_none() && inspection.settings.api_key.present {
        let api_key = inspection
            .api_key_value
            .clone()
            .expect("api key should be present");
        match GranolaClient::new(
            inspection.settings.api_base_url.clone(),
            api_key,
            inspection.settings.request_timeout_ms,
        )
        .and_then(|client| {
            client.list_folders(&ListFoldersOptions {
                cursor: None,
                page_size: 1,
            })
        }) {
            Ok(response) => checks.push(HealthCheck {
                id: "api.auth".to_owned(),
                label: "Granola API Authentication".to_owned(),
                status: "ok".to_owned(),
                severity: "info".to_owned(),
                detail: format!(
                    "authenticated; folder probe returned {} item(s)",
                    response.folders.len()
                ),
                fix: Value::Null,
            }),
            Err(error) => checks.push(api_error_check(error)),
        }
    } else if !inspection.settings.api_key.present {
        checks.push(HealthCheck {
            id: "api.auth".to_owned(),
            label: "Granola API Authentication".to_owned(),
            status: "skipped".to_owned(),
            severity: "blocking".to_owned(),
            detail: "skipped because GRN_API_KEY is missing".to_owned(),
            fix: json!([format!(
                "Add GRN_API_KEY to {} or export it in the shell",
                inspection.paths.env_file.display()
            )]),
        });
    }

    let summary = summarize(&checks);
    let status = if summary.blocking > 0 {
        "blocked"
    } else if summary.degraded > 0 {
        "degraded"
    } else {
        "ready"
    };
    let exit_status = if status == "blocked" {
        ProcessExit::Blocked
    } else {
        ProcessExit::Success
    };
    let count = checks.len();

    Ok(CommandOutput::new(
        "health",
        json!({
            "status": status,
            "paths": {
                "home": inspection.paths.home.display().to_string(),
                "config": inspection.paths.config_file.display().to_string(),
                "env": inspection.paths.env_file.display().to_string(),
                "temp": inspection.paths.temp_dir.display().to_string(),
            },
            "checks": checks,
            "summary": {
                "ok": summary.ok,
                "degraded": summary.degraded,
                "blocking": summary.blocking,
            },
            "config": {
                "granola": {
                    "apiBaseUrl": inspection.settings.api_base_url,
                    "requestTimeoutMs": inspection.settings.request_timeout_ms,
                    "defaultPageSize": inspection.settings.default_page_size,
                    "apiKey": inspection.settings.api_key,
                },
                "fileConfig": sanitized_file_config(inspection.file_config.as_ref()),
            }
        }),
    )
    .with_count(count)
    .with_total(count)
    .with_has_more(false)
    .with_exit_status(exit_status))
}

fn check_writable_dir(id: &str, label: &str, path: &Path) -> HealthCheck {
    match fs::create_dir_all(path).and_then(|()| probe_write(path)) {
        Ok(()) => HealthCheck {
            id: id.to_owned(),
            label: label.to_owned(),
            status: "ok".to_owned(),
            severity: "info".to_owned(),
            detail: path.display().to_string(),
            fix: Value::Null,
        },
        Err(error) => HealthCheck {
            id: id.to_owned(),
            label: label.to_owned(),
            status: "error".to_owned(),
            severity: "blocking".to_owned(),
            detail: format!("{} ({error})", path.display()),
            fix: json!([format!("ensure {} exists and is writable", path.display())]),
        },
    }
}

fn check_presence(id: &str, label: &str, path: &Path, exists: bool) -> HealthCheck {
    if exists {
        HealthCheck {
            id: id.to_owned(),
            label: label.to_owned(),
            status: "ok".to_owned(),
            severity: "info".to_owned(),
            detail: path.display().to_string(),
            fix: Value::Null,
        }
    } else {
        HealthCheck {
            id: id.to_owned(),
            label: label.to_owned(),
            status: "missing".to_owned(),
            severity: "info".to_owned(),
            detail: format!("missing {}", path.display()),
            fix: Value::Null,
        }
    }
}

fn check_api_base_url(base_url: &str) -> HealthCheck {
    match reqwest::Url::parse(base_url) {
        Ok(_) => HealthCheck {
            id: "api.base_url".to_owned(),
            label: "Granola API Base URL".to_owned(),
            status: "ok".to_owned(),
            severity: "info".to_owned(),
            detail: base_url.to_owned(),
            fix: Value::Null,
        },
        Err(error) => HealthCheck {
            id: "api.base_url".to_owned(),
            label: "Granola API Base URL".to_owned(),
            status: "error".to_owned(),
            severity: "blocking".to_owned(),
            detail: format!("{base_url} ({error})"),
            fix: json!(["Set GRN_API_BASE_URL to a valid absolute URL"]),
        },
    }
}

fn check_token(present: bool, env_file: &Path) -> HealthCheck {
    if present {
        HealthCheck {
            id: "auth.token".to_owned(),
            label: "API Key".to_owned(),
            status: "ok".to_owned(),
            severity: "info".to_owned(),
            detail: "GRN_API_KEY detected".to_owned(),
            fix: Value::Null,
        }
    } else {
        HealthCheck {
            id: "auth.token".to_owned(),
            label: "API Key".to_owned(),
            status: "missing".to_owned(),
            severity: "blocking".to_owned(),
            detail: "GRN_API_KEY is not configured".to_owned(),
            fix: json!([
                "export GRN_API_KEY=your-token",
                format!("or add GRN_API_KEY to {}", env_file.display())
            ]),
        }
    }
}

fn api_error_check(error: CommandError) -> HealthCheck {
    let severity = if error.code() == "unauthorized" || error.exit_status() == ProcessExit::Blocked
    {
        "blocking"
    } else {
        "degraded"
    };
    let status = if severity == "blocking" {
        "error"
    } else {
        "warning"
    };

    HealthCheck {
        id: "api.auth".to_owned(),
        label: "Granola API Authentication".to_owned(),
        status: status.to_owned(),
        severity: severity.to_owned(),
        detail: error.message().to_owned(),
        fix: json!([error.hint()]),
    }
}

fn summarize(checks: &[HealthCheck]) -> Summary {
    checks
        .iter()
        .fold(Summary::default(), |mut summary, check| {
            match check.severity.as_str() {
                "blocking" => summary.blocking += 1,
                "degraded" => summary.degraded += 1,
                _ if check.status == "ok" => summary.ok += 1,
                _ => {}
            }
            summary
        })
}

fn probe_write(path: &Path) -> std::io::Result<()> {
    let probe = path.join(".grn-write-test");
    {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&probe)?;
        file.write_all(b"ok")?;
    }
    fs::remove_file(probe)
}
