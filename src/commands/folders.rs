use serde_json::json;

use crate::cli::FoldersListArgs;
use crate::commands::{
    CommandOutput, CommandResult, GlobalOptions, build_client, resolve_page_size, runtime,
};
use crate::granola_api::ListFoldersOptions;
use crate::models::camelize_value;

pub fn list(options: &GlobalOptions, args: &FoldersListArgs) -> CommandResult {
    let runtime = runtime(options)?;
    let page_size = resolve_page_size(args.page_size, runtime.settings.default_page_size)?;
    let client = build_client(&runtime)?;
    let query = ListFoldersOptions {
        cursor: args.cursor.clone(),
        page_size,
    };
    let response = client.list_folders(&query)?;
    let folders = response
        .folders
        .into_iter()
        .map(camelize_value)
        .collect::<Vec<_>>();
    let count = folders.len();

    Ok(CommandOutput::new(
        "folders.list",
        json!({
            "folders": folders,
            "cursor": response.cursor,
            "hasMore": response.has_more,
            "query": {
                "cursor": args.cursor,
                "pageSize": page_size,
            }
        }),
    )
    .with_count(count)
    .with_has_more(response.has_more))
}
