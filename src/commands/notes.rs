use serde_json::json;

use crate::cli::{NotesGetArgs, NotesListArgs};
use crate::commands::{
    CommandOutput, CommandResult, GlobalOptions, build_client, resolve_page_size, runtime,
    validate_date_filter, validate_folder_id, validate_note_id,
};
use crate::granola_api::ListNotesOptions;
use crate::models::camelize_value;

pub fn list(options: &GlobalOptions, args: &NotesListArgs) -> CommandResult {
    validate_date_filter("created_before", args.created_before.as_deref())?;
    validate_date_filter("created_after", args.created_after.as_deref())?;
    validate_date_filter("updated_after", args.updated_after.as_deref())?;
    if let Some(folder_id) = args.folder_id.as_deref() {
        validate_folder_id(folder_id)?;
    }

    let runtime = runtime(options)?;
    let page_size = resolve_page_size(args.page_size, runtime.settings.default_page_size)?;
    let client = build_client(&runtime)?;
    let query = ListNotesOptions {
        created_before: args.created_before.clone(),
        created_after: args.created_after.clone(),
        updated_after: args.updated_after.clone(),
        folder_id: args.folder_id.clone(),
        cursor: args.cursor.clone(),
        page_size,
    };
    let response = client.list_notes(&query)?;
    let notes = response
        .notes
        .into_iter()
        .map(camelize_value)
        .collect::<Vec<_>>();
    let count = notes.len();

    Ok(CommandOutput::new(
        "notes.list",
        json!({
            "notes": notes,
            "cursor": response.cursor,
            "hasMore": response.has_more,
            "query": {
                "createdBefore": args.created_before,
                "createdAfter": args.created_after,
                "updatedAfter": args.updated_after,
                "folderId": args.folder_id,
                "cursor": args.cursor,
                "pageSize": page_size,
            }
        }),
    )
    .with_count(count)
    .with_has_more(response.has_more))
}

pub fn get(options: &GlobalOptions, args: &NotesGetArgs) -> CommandResult {
    validate_note_id(&args.note_id)?;
    let runtime = runtime(options)?;
    let client = build_client(&runtime)?;
    let include_transcript = !args.without_transcript;
    let note = client.get_note(&args.note_id, include_transcript)?;

    Ok(CommandOutput::new(
        "notes.get",
        json!({
            "note": camelize_value(note),
            "query": {
                "noteId": args.note_id,
                "includeTranscript": include_transcript,
            }
        }),
    )
    .with_count(1)
    .with_has_more(false))
}
