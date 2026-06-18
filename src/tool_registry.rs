use std::sync::OnceLock;

use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolParameter {
    pub name: &'static str,
    #[serde(rename = "type")]
    pub param_type: &'static str,
    pub required: bool,
    pub description: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolMetadata {
    pub name: &'static str,
    pub command: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub parameters: Vec<ToolParameter>,
    pub output_fields: Vec<&'static str>,
    pub output_schema: Value,
    pub input_schema: Value,
    pub idempotent: bool,
    pub rate_limit: Option<&'static str>,
    pub example: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalFlag {
    pub name: &'static str,
    #[serde(rename = "type")]
    pub flag_type: &'static str,
    pub description: &'static str,
}

static TOOL_REGISTRY: OnceLock<Vec<ToolMetadata>> = OnceLock::new();

pub fn tool_registry() -> &'static [ToolMetadata] {
    TOOL_REGISTRY
        .get_or_init(|| {
            let mut tools = vec![
                tools_tool(),
                health_tool(),
                config_show_tool(),
                config_validate_tool(),
                folders_list_tool(),
                notes_list_tool(),
                notes_get_tool(),
            ];
            tools.sort_by(|left, right| {
                left.category
                    .cmp(right.category)
                    .then(left.name.cmp(right.name))
            });
            tools
        })
        .as_slice()
}

pub fn find_tool(name: &str) -> Option<&'static ToolMetadata> {
    tool_registry().iter().find(|tool| tool.name == name)
}

pub fn global_flags() -> &'static [GlobalFlag] {
    static FLAGS: [GlobalFlag; 5] = [
        GlobalFlag {
            name: "--toon",
            flag_type: "boolean",
            description: "Emit Toon instead of the default JSON envelope.",
        },
        GlobalFlag {
            name: "--home",
            flag_type: "path",
            description: "Override GRN_HOME.",
        },
        GlobalFlag {
            name: "--config-file",
            flag_type: "path",
            description: "Override grn.config.toml path.",
        },
        GlobalFlag {
            name: "--env-file",
            flag_type: "path",
            description: "Override .env path.",
        },
        GlobalFlag {
            name: "--api-base-url",
            flag_type: "string",
            description: "Override the Granola API base URL.",
        },
    ];
    &FLAGS
}

fn tools_tool() -> ToolMetadata {
    ToolMetadata {
        name: "tools",
        command: "grn tools [name] [--toon]",
        category: "infra",
        description: "List all available tools or return one tool metadata record.",
        parameters: vec![parameter(
            "name",
            "string",
            false,
            "Optional dotted tool name for detail mode.",
        )],
        output_fields: vec![
            "version",
            "outputFormats",
            "defaultOutputFormat",
            "globalFlags",
            "tools",
            "tool",
        ],
        output_schema: json!({
            "type": "object",
            "properties": {
                "version": { "type": "string" },
                "outputFormats": { "type": "array", "items": { "type": "string" } },
                "defaultOutputFormat": { "type": "string" },
                "globalFlags": { "type": "array" },
                "tools": { "type": "array" },
                "tool": { "type": "object" }
            }
        }),
        input_schema: json!({
            "type": "object",
            "properties": {
                "name": { "type": "string" }
            },
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: None,
        example: "grn tools notes.get",
    }
}

fn health_tool() -> ToolMetadata {
    ToolMetadata {
        name: "health",
        command: "grn health",
        category: "infra",
        description: "Check config, local runtime paths, API key presence, and Granola API readiness.",
        parameters: vec![],
        output_fields: vec!["status", "paths", "checks", "summary", "config"],
        output_schema: json!({
            "type": "object",
            "required": ["status", "paths", "checks", "summary"],
            "properties": {
                "status": { "type": "string", "enum": ["ready", "degraded", "blocked"] },
                "paths": { "type": "object" },
                "checks": { "type": "array" },
                "summary": { "type": "object" },
                "config": { "type": "object" }
            },
            "additionalProperties": false
        }),
        input_schema: json!({
            "type": "object",
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: Some(
            "Granola API limits apply when an API key is configured; health performs one small folder probe.",
        ),
        example: "grn health",
    }
}

fn config_show_tool() -> ToolMetadata {
    ToolMetadata {
        name: "config.show",
        command: "grn config show",
        category: "config",
        description: "Show resolved Granola API settings, runtime paths, and masked API key metadata without calling Granola.",
        parameters: vec![],
        output_fields: vec![
            "paths",
            "configFileExists",
            "envFileExists",
            "granola",
            "defaults",
            "fileConfig",
        ],
        output_schema: json!({
            "type": "object",
            "required": ["paths", "configFileExists", "envFileExists", "granola", "defaults", "fileConfig"],
            "properties": {
                "paths": { "type": "object" },
                "configFileExists": { "type": "boolean" },
                "envFileExists": { "type": "boolean" },
                "granola": { "type": "object" },
                "defaults": { "type": "object" },
                "fileConfig": {}
            },
            "additionalProperties": false
        }),
        input_schema: json!({
            "type": "object",
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: None,
        example: "grn config show",
    }
}

fn config_validate_tool() -> ToolMetadata {
    ToolMetadata {
        name: "config.validate",
        command: "grn config validate",
        category: "config",
        description: "Validate local config parsing and report missing API prerequisites without calling Granola.",
        parameters: vec![],
        output_fields: vec!["valid", "warnings", "config"],
        output_schema: json!({
            "type": "object",
            "required": ["valid", "warnings", "config"],
            "properties": {
                "valid": { "type": "boolean" },
                "warnings": { "type": "array" },
                "config": { "type": "object" }
            },
            "additionalProperties": false
        }),
        input_schema: json!({
            "type": "object",
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: None,
        example: "grn config validate",
    }
}

fn folders_list_tool() -> ToolMetadata {
    ToolMetadata {
        name: "folders.list",
        command: "grn folders list [--cursor <cursor>] [--page-size <n>]",
        category: "folders",
        description: "List accessible Granola folders with cursor pagination.",
        parameters: vec![
            parameter(
                "--cursor",
                "string",
                false,
                "Opaque cursor from a previous folder list response.",
            ),
            parameter(
                "--page-size",
                "integer",
                false,
                "Maximum folders to return. Granola supports 1 through 30.",
            ),
        ],
        output_fields: vec![
            "folders",
            "folders[].id",
            "folders[].name",
            "folders[].parentFolderId",
            "cursor",
            "hasMore",
            "query",
        ],
        output_schema: json!({
            "type": "object",
            "required": ["folders", "cursor", "hasMore", "query"],
            "properties": {
                "folders": { "type": "array" },
                "cursor": { "type": ["string", "null"] },
                "hasMore": { "type": "boolean" },
                "query": { "type": "object" }
            },
            "additionalProperties": false
        }),
        input_schema: json!({
            "type": "object",
            "properties": {
                "cursor": { "type": "string" },
                "pageSize": { "type": "integer", "minimum": 1, "maximum": 30 }
            },
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: Some(
            "Granola API: burst 25 requests over 5 seconds; sustained 5 requests per second.",
        ),
        example: "grn folders list --page-size 10",
    }
}

fn notes_list_tool() -> ToolMetadata {
    ToolMetadata {
        name: "notes.list",
        command: "grn notes list [--created-before <date-or-rfc3339>] [--created-after <date-or-rfc3339>] [--updated-after <date-or-rfc3339>] [--folder-id <fol_id>] [--cursor <cursor>] [--page-size <n>]",
        category: "notes",
        description: "List accessible Granola meeting notes with filters and cursor pagination.",
        parameters: vec![
            parameter(
                "--created-before",
                "string",
                false,
                "Return notes created before a YYYY-MM-DD date or RFC3339 timestamp.",
            ),
            parameter(
                "--created-after",
                "string",
                false,
                "Return notes created after a YYYY-MM-DD date or RFC3339 timestamp.",
            ),
            parameter(
                "--updated-after",
                "string",
                false,
                "Return notes updated after a YYYY-MM-DD date or RFC3339 timestamp.",
            ),
            parameter(
                "--folder-id",
                "string",
                false,
                "Return notes in this folder and child folders. Must be a fol_ id.",
            ),
            parameter(
                "--cursor",
                "string",
                false,
                "Opaque cursor from a previous note list response.",
            ),
            parameter(
                "--page-size",
                "integer",
                false,
                "Maximum notes to return. Granola supports 1 through 30.",
            ),
        ],
        output_fields: vec![
            "notes",
            "notes[].id",
            "notes[].title",
            "notes[].owner",
            "notes[].createdAt",
            "notes[].updatedAt",
            "cursor",
            "hasMore",
            "query",
        ],
        output_schema: json!({
            "type": "object",
            "required": ["notes", "cursor", "hasMore", "query"],
            "properties": {
                "notes": { "type": "array" },
                "cursor": { "type": ["string", "null"] },
                "hasMore": { "type": "boolean" },
                "query": { "type": "object" }
            },
            "additionalProperties": false
        }),
        input_schema: json!({
            "type": "object",
            "properties": {
                "createdBefore": { "type": "string" },
                "createdAfter": { "type": "string" },
                "updatedAfter": { "type": "string" },
                "folderId": { "type": "string", "pattern": "^fol_[a-zA-Z0-9]{14}$" },
                "cursor": { "type": "string" },
                "pageSize": { "type": "integer", "minimum": 1, "maximum": 30 }
            },
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: Some(
            "Granola API: burst 25 requests over 5 seconds; sustained 5 requests per second.",
        ),
        example: "grn notes list --created-after 2026-01-27 --page-size 10",
    }
}

fn notes_get_tool() -> ToolMetadata {
    ToolMetadata {
        name: "notes.get",
        command: "grn notes get <note-id> [--without-transcript]",
        category: "notes",
        description: "Retrieve one Granola note by not_ id. Transcript is included by default.",
        parameters: vec![
            parameter(
                "note-id",
                "string",
                true,
                "Granola note id returned by notes.list.",
            ),
            parameter(
                "--without-transcript",
                "boolean",
                false,
                "Omit `include=transcript` for a smaller response.",
            ),
        ],
        output_fields: vec![
            "note",
            "note.id",
            "note.title",
            "note.webUrl",
            "note.calendarEvent",
            "note.attendees",
            "note.folderMembership",
            "note.summaryText",
            "note.summaryMarkdown",
            "note.transcript",
            "query",
        ],
        output_schema: json!({
            "type": "object",
            "required": ["note", "query"],
            "properties": {
                "note": { "type": "object" },
                "query": { "type": "object" }
            },
            "additionalProperties": false
        }),
        input_schema: json!({
            "type": "object",
            "required": ["noteId"],
            "properties": {
                "noteId": { "type": "string", "pattern": "^not_[a-zA-Z0-9]{14}$" },
                "withoutTranscript": { "type": "boolean" }
            },
            "additionalProperties": false
        }),
        idempotent: true,
        rate_limit: Some(
            "Granola API: burst 25 requests over 5 seconds; sustained 5 requests per second.",
        ),
        example: "grn notes get not_1d3tmYTlCICgjy",
    }
}

fn parameter(
    name: &'static str,
    param_type: &'static str,
    required: bool,
    description: &'static str,
) -> ToolParameter {
    ToolParameter {
        name,
        param_type,
        required,
        description,
    }
}
