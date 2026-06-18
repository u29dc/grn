use reqwest::StatusCode;
use reqwest::blocking::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;

use crate::error::CommandError;

#[derive(Debug, Clone)]
pub struct GranolaClient {
    http: Client,
    base_url: String,
    api_key: String,
}

#[derive(Debug, Clone, Default)]
pub struct ListFoldersOptions {
    pub cursor: Option<String>,
    pub page_size: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ListNotesOptions {
    pub created_before: Option<String>,
    pub created_after: Option<String>,
    pub updated_after: Option<String>,
    pub folder_id: Option<String>,
    pub cursor: Option<String>,
    pub page_size: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListFoldersResponse {
    pub folders: Vec<Value>,
    pub has_more: bool,
    pub cursor: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListNotesResponse {
    pub notes: Vec<Value>,
    pub has_more: bool,
    pub cursor: Option<String>,
}

impl GranolaClient {
    pub fn new(base_url: String, api_key: String, timeout_ms: u64) -> Result<Self, CommandError> {
        if reqwest::Url::parse(&base_url).is_err() {
            return Err(CommandError::blocked(
                "invalid_api_base_url",
                format!("Granola API base URL `{base_url}` is invalid"),
                "Set GRN_API_BASE_URL to a valid absolute URL",
            ));
        }

        let http = Client::builder()
            .timeout(Duration::from_millis(timeout_ms.max(1)))
            .build()
            .map_err(|error| {
                CommandError::blocked(
                    "client_init_error",
                    format!("failed to initialize HTTP client: {error}"),
                    "Check the configured Granola API base URL and retry",
                )
            })?;

        Ok(Self {
            http,
            base_url,
            api_key,
        })
    }

    pub fn list_folders(
        &self,
        options: &ListFoldersOptions,
    ) -> Result<ListFoldersResponse, CommandError> {
        let page_size = options.page_size.to_string();
        let mut query = vec![("page_size", page_size.as_str())];
        if let Some(cursor) = options.cursor.as_deref() {
            query.push(("cursor", cursor));
        }
        self.get_json("/v1/folders", &query)
    }

    pub fn list_notes(
        &self,
        options: &ListNotesOptions,
    ) -> Result<ListNotesResponse, CommandError> {
        let page_size = options.page_size.to_string();
        let mut query = vec![("page_size", page_size.as_str())];
        if let Some(value) = options.created_before.as_deref() {
            query.push(("created_before", value));
        }
        if let Some(value) = options.created_after.as_deref() {
            query.push(("created_after", value));
        }
        if let Some(value) = options.updated_after.as_deref() {
            query.push(("updated_after", value));
        }
        if let Some(value) = options.folder_id.as_deref() {
            query.push(("folder_id", value));
        }
        if let Some(value) = options.cursor.as_deref() {
            query.push(("cursor", value));
        }
        self.get_json("/v1/notes", &query)
    }

    pub fn get_note(&self, note_id: &str, include_transcript: bool) -> Result<Value, CommandError> {
        let path = format!("/v1/notes/{note_id}");
        let query = if include_transcript {
            vec![("include", "transcript")]
        } else {
            Vec::new()
        };
        self.get_json(&path, &query)
    }

    fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<T, CommandError> {
        let url = self.build_url(path, query)?;
        let response = self
            .http
            .get(url)
            .bearer_auth(&self.api_key)
            .send()
            .map_err(|error| {
                CommandError::failure(
                    "api_unreachable",
                    format!("failed to reach Granola API: {error}"),
                    "Check network connectivity and retry",
                )
            })?;

        let status = response.status();
        if status.is_success() {
            return response.json::<T>().map_err(|error| {
                CommandError::failure(
                    "api_decode_error",
                    format!("failed to decode Granola API response: {error}"),
                    "Retry the request or inspect whether the API response shape changed",
                )
            });
        }

        let body = response.text().unwrap_or_default();
        Err(map_status_error(status, &body))
    }

    fn build_url(&self, path: &str, query: &[(&str, &str)]) -> Result<reqwest::Url, CommandError> {
        let base = self.base_url.trim_end_matches('/');
        let path = path.trim_start_matches('/');
        let mut url = reqwest::Url::parse(&format!("{base}/{path}")).map_err(|error| {
            CommandError::blocked(
                "invalid_api_base_url",
                format!("failed to construct Granola API URL: {error}"),
                "Set GRN_API_BASE_URL to a valid absolute URL",
            )
        })?;

        {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }

        Ok(url)
    }
}

fn map_status_error(status: StatusCode, body: &str) -> CommandError {
    let body = body_snippet(body);
    match status {
        StatusCode::UNAUTHORIZED => CommandError::blocked(
            "unauthorized",
            "Granola rejected the API key",
            "Refresh GRN_API_KEY and retry",
        )
        .with_details(serde_json::json!({ "status": status.as_u16(), "body": body })),
        StatusCode::NOT_FOUND => CommandError::failure(
            "not_found",
            "Granola resource was not found",
            "Check the requested note id and confirm the note has a generated summary and transcript",
        )
        .with_details(serde_json::json!({ "status": status.as_u16(), "body": body })),
        StatusCode::TOO_MANY_REQUESTS => CommandError::failure(
            "rate_limited",
            "Granola API rate limit was exceeded",
            "Wait before retrying and avoid tight pagination loops",
        )
        .with_details(serde_json::json!({ "status": status.as_u16(), "body": body })),
        StatusCode::BAD_REQUEST => CommandError::failure(
            "api_error",
            "Granola rejected the request",
            "Check query parameters and retry",
        )
        .with_details(serde_json::json!({ "status": status.as_u16(), "body": body })),
        _ => CommandError::failure(
            "api_error",
            format!("Granola API returned HTTP {}", status.as_u16()),
            "Retry the request or inspect Granola API status",
        )
        .with_details(serde_json::json!({ "status": status.as_u16(), "body": body })),
    }
}

fn body_snippet(body: &str) -> String {
    const MAX_CHARS: usize = 500;
    body.chars().take(MAX_CHARS).collect()
}
