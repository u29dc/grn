use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "grn", version, about = "JSON-default Granola CLI for agents")]
pub struct Cli {
    #[arg(
        long,
        global = true,
        help = "Emit Toon instead of the default JSON envelope"
    )]
    pub toon: bool,

    #[arg(long, global = true, value_name = "PATH", help = "Override GRN_HOME")]
    pub home: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        value_name = "PATH",
        help = "Override grn.config.toml path"
    )]
    pub config_file: Option<PathBuf>,

    #[arg(long, global = true, value_name = "PATH", help = "Override .env path")]
    pub env_file: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        value_name = "URL",
        help = "Override Granola API base URL"
    )]
    pub api_base_url: Option<String>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    Tools(ToolsArgs),
    Health,
    Config(ConfigArgs),
    Folders(FoldersArgs),
    Notes(NotesArgs),
}

#[derive(Debug, Clone, Args)]
pub struct ToolsArgs {
    #[arg(value_name = "NAME", help = "Optional dotted tool name")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub command: Option<ConfigCommand>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum ConfigCommand {
    Show,
    Validate,
}

#[derive(Debug, Clone, Args)]
pub struct FoldersArgs {
    #[command(subcommand)]
    pub command: Option<FoldersCommand>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum FoldersCommand {
    List(FoldersListArgs),
}

#[derive(Debug, Clone, Args)]
pub struct FoldersListArgs {
    #[arg(long)]
    pub cursor: Option<String>,

    #[arg(long = "page-size")]
    pub page_size: Option<usize>,
}

#[derive(Debug, Clone, Args)]
pub struct NotesArgs {
    #[command(subcommand)]
    pub command: Option<NotesCommand>,
}

#[derive(Debug, Clone, Subcommand)]
pub enum NotesCommand {
    List(NotesListArgs),
    Get(NotesGetArgs),
}

#[derive(Debug, Clone, Args)]
pub struct NotesListArgs {
    #[arg(long = "created-before", value_name = "DATE_OR_RFC3339")]
    pub created_before: Option<String>,

    #[arg(long = "created-after", value_name = "DATE_OR_RFC3339")]
    pub created_after: Option<String>,

    #[arg(long = "updated-after", value_name = "DATE_OR_RFC3339")]
    pub updated_after: Option<String>,

    #[arg(long = "folder-id", value_name = "FOLDER_ID")]
    pub folder_id: Option<String>,

    #[arg(long)]
    pub cursor: Option<String>,

    #[arg(long = "page-size")]
    pub page_size: Option<usize>,
}

#[derive(Debug, Clone, Args)]
pub struct NotesGetArgs {
    #[arg(value_name = "NOTE_ID")]
    pub note_id: String,

    #[arg(long = "without-transcript", default_value_t = false)]
    pub without_transcript: bool,
}
