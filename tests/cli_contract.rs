use std::fs;
use std::path::Path;

use assert_cmd::Command;
use serde_json::Value;
use tempfile::TempDir;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn grn_command(home: &Path) -> Command {
    let mut command = Command::cargo_bin("grn").expect("grn binary");
    command
        .arg("--home")
        .arg(home)
        .env_remove("GRN_HOME")
        .env_remove("TOOLS_HOME")
        .env_remove("GRN_API_KEY")
        .env_remove("GRN_API_BASE_URL")
        .env_remove("GRN_REQUEST_TIMEOUT_MS")
        .env_remove("GRN_DEFAULT_PAGE_SIZE");
    command
}

fn parse_single_json_line(output: &std::process::Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("stdout utf8");
    let trimmed = stdout.trim_end();
    assert!(!trimmed.is_empty(), "expected stdout output");
    assert_eq!(
        trimmed.lines().count(),
        1,
        "expected one JSON line on stdout, got: {stdout}"
    );
    serde_json::from_str(trimmed).expect("stdout json")
}

fn parse_toon(output: &std::process::Output) -> Value {
    let stdout = String::from_utf8(output.stdout.clone()).expect("stdout utf8");
    toon_format::decode_default(stdout.trim()).expect("stdout toon")
}

fn write_env(home: &Path, body: &str) {
    fs::write(home.join(".env"), body).expect("write env");
}

fn sample_folder() -> Value {
    serde_json::json!({
        "id": "fol_4y6LduVdwSKC27",
        "object": "folder",
        "name": "Sales calls",
        "parent_folder_id": null
    })
}

fn sample_note_summary() -> Value {
    serde_json::json!({
        "id": "not_1d3tmYTlCICgjy",
        "object": "note",
        "title": "Quarterly review",
        "owner": {
            "name": "Oat Benson",
            "email": "oat@granola.ai"
        },
        "created_at": "2026-01-27T15:30:00Z",
        "updated_at": "2026-01-27T16:45:00Z"
    })
}

fn sample_note_detail() -> Value {
    serde_json::json!({
        "id": "not_1d3tmYTlCICgjy",
        "object": "note",
        "title": "Quarterly review",
        "owner": {
            "name": "Oat Benson",
            "email": "oat@granola.ai"
        },
        "created_at": "2026-01-27T15:30:00Z",
        "updated_at": "2026-01-27T16:45:00Z",
        "web_url": "https://notes.granola.ai/d/f3e45e0f-24cc-480b-9a6c-8b1f5e3d7a2c",
        "calendar_event": {
            "event_title": "Quarterly review",
            "invitees": [{"email": "raisin@granola.ai"}],
            "organiser": "oat@granola.ai",
            "calendar_event_id": "2su99n6iiik37iiknmb5t4fkfh_20260127T153000Z",
            "scheduled_start_time": "2026-01-27T15:30:00Z",
            "scheduled_end_time": "2026-01-27T16:30:00Z"
        },
        "attendees": [
            {"name": "Oat Benson", "email": "oat@granola.ai"}
        ],
        "folder_membership": [sample_folder()],
        "summary_text": "The review was successful.",
        "summary_markdown": "## Quarterly Review\n\nThe review was successful.",
        "transcript": [
            {
                "speaker": {"source": "microphone", "diarization_label": "Speaker A"},
                "text": "Hello",
                "start_time": "2026-01-27T15:30:00Z",
                "end_time": "2026-01-27T15:30:03Z"
            }
        ]
    })
}

#[test]
fn tools_catalog_is_json_first_and_discoverable() {
    let home = TempDir::new().expect("temp dir");
    let output = grn_command(home.path())
        .arg("tools")
        .output()
        .expect("run tools");

    assert!(output.status.success(), "tools should succeed");
    assert!(
        output.stderr.is_empty(),
        "tools should not write to stderr in JSON mode"
    );

    let payload = parse_single_json_line(&output);
    assert_eq!(payload["ok"], Value::Bool(true));
    assert_eq!(payload["meta"]["tool"], Value::String("tools".to_owned()));
    assert_eq!(
        payload["data"]["defaultOutputFormat"],
        Value::String("json".to_owned())
    );
    assert_eq!(
        payload["data"]["outputFormats"],
        serde_json::json!(["json", "toon"])
    );

    let flags = payload["data"]["globalFlags"]
        .as_array()
        .expect("global flags array");
    assert!(flags.iter().any(|flag| flag["name"] == "--toon"));
    assert!(!flags.iter().any(|flag| flag["name"] == "--text"));

    let tools = payload["data"]["tools"].as_array().expect("tools array");
    assert_eq!(payload["meta"]["count"], Value::from(tools.len()));
    for expected in [
        "tools",
        "health",
        "config.show",
        "config.validate",
        "folders.list",
        "notes.list",
        "notes.get",
    ] {
        assert!(tools.iter().any(|tool| tool["name"] == expected));
    }

    let names = tools
        .iter()
        .map(|tool| {
            (
                tool["category"].as_str().expect("category"),
                tool["name"].as_str().expect("name"),
            )
        })
        .collect::<Vec<_>>();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted, "tools should be category/name sorted");

    for tool in tools {
        for field in [
            "name",
            "command",
            "category",
            "description",
            "parameters",
            "outputFields",
            "outputSchema",
            "inputSchema",
            "idempotent",
            "rateLimit",
            "example",
        ] {
            assert!(tool.get(field).is_some(), "tool metadata missing {field}");
        }
    }
}

#[test]
fn tools_catalog_supports_toon_output() {
    let home = TempDir::new().expect("temp dir");
    let json_output = grn_command(home.path())
        .arg("tools")
        .output()
        .expect("run tools");
    let toon_output = grn_command(home.path())
        .args(["tools", "--toon"])
        .output()
        .expect("run tools toon");

    assert!(toon_output.status.success(), "tools --toon should succeed");
    let json_payload = parse_single_json_line(&json_output);
    let toon_payload = parse_toon(&toon_output);
    assert_eq!(json_payload["ok"], toon_payload["ok"]);
    assert_eq!(json_payload["data"], toon_payload["data"]);
    assert_eq!(json_payload["meta"]["tool"], toon_payload["meta"]["tool"]);
    assert_eq!(json_payload["meta"]["count"], toon_payload["meta"]["count"]);
}

#[test]
fn tools_detail_returns_one_tool() {
    let home = TempDir::new().expect("temp dir");
    let output = grn_command(home.path())
        .args(["tools", "notes.get"])
        .output()
        .expect("run tools detail");

    assert!(output.status.success(), "tools detail should succeed");
    let payload = parse_single_json_line(&output);
    assert_eq!(
        payload["data"]["tool"]["name"],
        Value::String("notes.get".to_owned())
    );
    assert_eq!(payload["meta"]["count"], Value::from(1));
}

#[test]
fn root_and_groups_without_commands_print_help_successfully() {
    let home = TempDir::new().expect("temp dir");
    let output = grn_command(home.path()).output().expect("run grn");
    assert!(output.status.success(), "bare grn should print help");
    assert!(output.stderr.is_empty(), "help should print to stdout");
    let help = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(help.contains("Usage:"));
    assert!(help.contains("--toon"));

    for group in ["config", "folders", "notes"] {
        let output = grn_command(home.path())
            .arg(group)
            .output()
            .expect("run group help");
        assert!(output.status.success(), "{group} should print help");
        assert!(output.stderr.is_empty(), "{group} help should print stdout");
        let help = String::from_utf8(output.stdout).expect("stdout utf8");
        assert!(help.contains("Usage:"));
        assert!(help.contains(group));
    }
}

#[test]
fn text_flag_is_not_accepted() {
    let home = TempDir::new().expect("temp dir");
    let output = grn_command(home.path())
        .args(["--text", "tools"])
        .output()
        .expect("run grn");

    assert_eq!(output.status.code(), Some(2));
    assert!(
        output.stdout.is_empty(),
        "parse errors should not emit envelope"
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    assert!(stderr.contains("unexpected argument '--text'") || stderr.contains("unrecognized"));
}

#[test]
fn health_reports_blocked_when_token_is_missing() {
    let home = TempDir::new().expect("temp dir");
    let output = grn_command(home.path())
        .arg("health")
        .output()
        .expect("run health");

    assert_eq!(output.status.code(), Some(2));
    let payload = parse_single_json_line(&output);
    assert_eq!(payload["ok"], Value::Bool(true));
    assert_eq!(
        payload["data"]["status"],
        Value::String("blocked".to_owned())
    );
    let token_check = payload["data"]["checks"]
        .as_array()
        .expect("checks")
        .iter()
        .find(|check| check["id"] == "auth.token")
        .expect("token check");
    assert_eq!(
        token_check["severity"],
        Value::String("blocking".to_owned())
    );
}

#[test]
fn config_show_masks_runtime_secret() {
    let home = TempDir::new().expect("temp dir");
    write_env(home.path(), "GRN_API_KEY=grn_secret_value_1234567890\n");
    let output = grn_command(home.path())
        .args(["config", "show"])
        .output()
        .expect("run config show");

    assert!(output.status.success(), "config show should succeed");
    let stdout = String::from_utf8(output.stdout.clone()).expect("stdout utf8");
    assert!(!stdout.contains("grn_secret_value_1234567890"));
    let payload = parse_single_json_line(&output);
    assert_eq!(
        payload["data"]["granola"]["apiKey"]["present"],
        Value::Bool(true)
    );
    assert_eq!(
        payload["data"]["granola"]["apiKey"]["source"],
        Value::String("envFile".to_owned())
    );
}

#[test]
fn config_validate_reports_invalid_toml() {
    let home = TempDir::new().expect("temp dir");
    fs::write(home.path().join("grn.config.toml"), "api_base_url = [").expect("write config");
    let output = grn_command(home.path())
        .args(["config", "validate"])
        .output()
        .expect("run config validate");

    assert_eq!(output.status.code(), Some(1));
    let payload = parse_single_json_line(&output);
    assert_eq!(payload["ok"], Value::Bool(true));
    assert_eq!(payload["data"]["valid"], Value::Bool(false));
}

#[tokio::test]
async fn folders_list_reads_mocked_granola_folders() {
    let server = MockServer::start().await;
    let home = TempDir::new().expect("temp dir");
    write_env(home.path(), "GRN_API_KEY=test-token\n");

    Mock::given(method("GET"))
        .and(path("/v1/folders"))
        .and(query_param("page_size", "2"))
        .and(query_param("cursor", "next"))
        .and(header("authorization", "Bearer test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "folders": [sample_folder()],
            "hasMore": false,
            "cursor": null
        })))
        .mount(&server)
        .await;

    let output = grn_command(home.path())
        .args([
            "--api-base-url",
            &server.uri(),
            "folders",
            "list",
            "--page-size",
            "2",
            "--cursor",
            "next",
        ])
        .output()
        .expect("run folders list");

    assert!(output.status.success(), "folders list should succeed");
    assert!(output.stderr.is_empty(), "success should keep stderr empty");
    let payload = parse_single_json_line(&output);
    assert_eq!(
        payload["meta"]["tool"],
        Value::String("folders.list".to_owned())
    );
    assert_eq!(payload["meta"]["count"], Value::from(1));
    assert_eq!(payload["data"]["folders"][0]["parentFolderId"], Value::Null);
}

#[tokio::test]
async fn notes_list_sends_filters_and_normalizes_fields() {
    let server = MockServer::start().await;
    let home = TempDir::new().expect("temp dir");
    write_env(home.path(), "GRN_API_KEY=test-token\n");

    Mock::given(method("GET"))
        .and(path("/v1/notes"))
        .and(query_param("page_size", "3"))
        .and(query_param("created_after", "2026-01-27"))
        .and(query_param("folder_id", "fol_4y6LduVdwSKC27"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "notes": [sample_note_summary()],
            "hasMore": true,
            "cursor": "cursor-2"
        })))
        .mount(&server)
        .await;

    let output = grn_command(home.path())
        .args([
            "--api-base-url",
            &server.uri(),
            "notes",
            "list",
            "--page-size",
            "3",
            "--created-after",
            "2026-01-27",
            "--folder-id",
            "fol_4y6LduVdwSKC27",
        ])
        .output()
        .expect("run notes list");

    assert!(output.status.success(), "notes list should succeed");
    let payload = parse_single_json_line(&output);
    assert_eq!(
        payload["meta"]["tool"],
        Value::String("notes.list".to_owned())
    );
    assert_eq!(payload["meta"]["hasMore"], Value::Bool(true));
    assert_eq!(
        payload["data"]["notes"][0]["createdAt"],
        Value::String("2026-01-27T15:30:00Z".to_owned())
    );
    assert_eq!(
        payload["data"]["cursor"],
        Value::String("cursor-2".to_owned())
    );
}

#[tokio::test]
async fn notes_get_includes_transcript_by_default() {
    let server = MockServer::start().await;
    let home = TempDir::new().expect("temp dir");
    write_env(home.path(), "GRN_API_KEY=test-token\n");

    Mock::given(method("GET"))
        .and(path("/v1/notes/not_1d3tmYTlCICgjy"))
        .and(query_param("include", "transcript"))
        .respond_with(ResponseTemplate::new(200).set_body_json(sample_note_detail()))
        .mount(&server)
        .await;

    let output = grn_command(home.path())
        .args([
            "--api-base-url",
            &server.uri(),
            "notes",
            "get",
            "not_1d3tmYTlCICgjy",
        ])
        .output()
        .expect("run notes get");

    assert!(output.status.success(), "notes get should succeed");
    let payload = parse_single_json_line(&output);
    assert_eq!(
        payload["meta"]["tool"],
        Value::String("notes.get".to_owned())
    );
    assert_eq!(
        payload["data"]["query"]["includeTranscript"],
        Value::Bool(true)
    );
    assert_eq!(
        payload["data"]["note"]["summaryMarkdown"],
        Value::String("## Quarterly Review\n\nThe review was successful.".to_owned())
    );
    assert_eq!(
        payload["data"]["note"]["transcript"][0]["speaker"]["diarizationLabel"],
        Value::String("Speaker A".to_owned())
    );
}

#[test]
fn invalid_inputs_return_stable_error_envelopes() {
    let home = TempDir::new().expect("temp dir");

    let invalid_note = grn_command(home.path())
        .args(["notes", "get", "bad"])
        .output()
        .expect("run invalid note");
    assert_eq!(invalid_note.status.code(), Some(1));
    let payload = parse_single_json_line(&invalid_note);
    assert_eq!(
        payload["error"]["code"],
        Value::String("invalid_note_id".to_owned())
    );

    let invalid_folder = grn_command(home.path())
        .args(["notes", "list", "--folder-id", "bad"])
        .output()
        .expect("run invalid folder");
    assert_eq!(invalid_folder.status.code(), Some(1));
    let payload = parse_single_json_line(&invalid_folder);
    assert_eq!(
        payload["error"]["code"],
        Value::String("invalid_folder_id".to_owned())
    );

    let invalid_date = grn_command(home.path())
        .args(["notes", "list", "--created-after", "27/01/2026"])
        .output()
        .expect("run invalid date");
    assert_eq!(invalid_date.status.code(), Some(1));
    let payload = parse_single_json_line(&invalid_date);
    assert_eq!(
        payload["error"]["code"],
        Value::String("invalid_date".to_owned())
    );

    let invalid_page = grn_command(home.path())
        .args(["folders", "list", "--page-size", "31"])
        .output()
        .expect("run invalid page");
    assert_eq!(invalid_page.status.code(), Some(1));
    let payload = parse_single_json_line(&invalid_page);
    assert_eq!(
        payload["error"]["code"],
        Value::String("invalid_page_size".to_owned())
    );
}

#[tokio::test]
async fn api_status_errors_have_stable_codes() {
    let server = MockServer::start().await;
    let home = TempDir::new().expect("temp dir");
    write_env(home.path(), "GRN_API_KEY=test-token\n");

    Mock::given(method("GET"))
        .and(path("/v1/notes/not_1d3tmYTlCICgjy"))
        .and(query_param("include", "transcript"))
        .respond_with(ResponseTemplate::new(401).set_body_string("no"))
        .mount(&server)
        .await;
    let unauthorized = grn_command(home.path())
        .args([
            "--api-base-url",
            &server.uri(),
            "notes",
            "get",
            "not_1d3tmYTlCICgjy",
        ])
        .output()
        .expect("run unauthorized");
    assert_eq!(unauthorized.status.code(), Some(2));
    let payload = parse_single_json_line(&unauthorized);
    assert_eq!(
        payload["error"]["code"],
        Value::String("unauthorized".to_owned())
    );

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/notes/not_1d3tmYTlCICgjy"))
        .and(query_param("include", "transcript"))
        .respond_with(ResponseTemplate::new(404).set_body_string("missing"))
        .mount(&server)
        .await;
    let missing = grn_command(home.path())
        .args([
            "--api-base-url",
            &server.uri(),
            "notes",
            "get",
            "not_1d3tmYTlCICgjy",
        ])
        .output()
        .expect("run missing");
    assert_eq!(missing.status.code(), Some(1));
    let payload = parse_single_json_line(&missing);
    assert_eq!(
        payload["error"]["code"],
        Value::String("not_found".to_owned())
    );

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/folders"))
        .and(query_param("page_size", "10"))
        .respond_with(ResponseTemplate::new(429).set_body_string("slow down"))
        .mount(&server)
        .await;
    let rate_limited = grn_command(home.path())
        .args(["--api-base-url", &server.uri(), "folders", "list"])
        .output()
        .expect("run rate limited");
    assert_eq!(rate_limited.status.code(), Some(1));
    let payload = parse_single_json_line(&rate_limited);
    assert_eq!(
        payload["error"]["code"],
        Value::String("rate_limited".to_owned())
    );
}

#[tokio::test]
async fn api_decode_errors_have_stable_code() {
    let server = MockServer::start().await;
    let home = TempDir::new().expect("temp dir");
    write_env(home.path(), "GRN_API_KEY=test-token\n");

    Mock::given(method("GET"))
        .and(path("/v1/folders"))
        .and(query_param("page_size", "10"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{"))
        .mount(&server)
        .await;

    let output = grn_command(home.path())
        .args(["--api-base-url", &server.uri(), "folders", "list"])
        .output()
        .expect("run decode error");

    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stderr.is_empty(),
        "decode error should keep stderr empty"
    );
    let payload = parse_single_json_line(&output);
    assert_eq!(
        payload["error"]["code"],
        Value::String("api_decode_error".to_owned())
    );
}
