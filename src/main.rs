#![forbid(unsafe_code)]

mod cli;
mod commands;
mod config;
mod env;
mod envelope;
mod error;
mod granola_api;
mod models;
mod tool_registry;

use std::process::ExitCode;
use std::time::Instant;

use clap::Command as ClapCommand;
use clap::{CommandFactory, Parser};

use crate::cli::{Cli, Command, ConfigCommand, FoldersCommand, NotesCommand};
use crate::commands::GlobalOptions;
use crate::envelope::{OutputFormat, emit_error, emit_success};

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.command.is_none() {
        print_root_help();
        return ExitCode::SUCCESS;
    }

    let format = if cli.toon {
        OutputFormat::Toon
    } else {
        OutputFormat::Json
    };
    let options = GlobalOptions {
        home: cli.home.clone(),
        config_file: cli.config_file.clone(),
        env_file: cli.env_file.clone(),
        api_base_url: cli.api_base_url.clone(),
    };
    let start = Instant::now();
    let tool_name = infer_tool_name(&cli);
    let command = cli.command.expect("command should exist");
    if print_group_help_if_missing_subcommand(&command) {
        return ExitCode::SUCCESS;
    }

    match execute(command, &options) {
        Ok(output) => {
            emit_success(
                output.tool,
                &output.data,
                start.elapsed().as_millis(),
                &output.meta,
                format,
            );
            ExitCode::from(output.exit_status.code())
        }
        Err(error) => {
            emit_error(tool_name, &error, start.elapsed().as_millis(), format);
            ExitCode::from(error.exit_status().code())
        }
    }
}

fn execute(command: Command, options: &GlobalOptions) -> commands::CommandResult {
    match command {
        Command::Tools(args) => commands::tools::run(args.name.as_deref()),
        Command::Health => commands::health::run(options),
        Command::Config(args) => match args.command {
            Some(ConfigCommand::Show) => commands::config::show(options),
            Some(ConfigCommand::Validate) => commands::config::validate(options),
            None => unreachable!("config help should be printed before dispatch"),
        },
        Command::Folders(args) => match args.command {
            Some(FoldersCommand::List(list_args)) => commands::folders::list(options, &list_args),
            None => unreachable!("folders help should be printed before dispatch"),
        },
        Command::Notes(args) => match args.command {
            Some(NotesCommand::List(list_args)) => commands::notes::list(options, &list_args),
            Some(NotesCommand::Get(get_args)) => commands::notes::get(options, &get_args),
            None => unreachable!("notes help should be printed before dispatch"),
        },
    }
}

fn print_root_help() {
    let mut command = Cli::command().subcommand_required(true);
    command.print_help().expect("print root help");
    println!();
}

fn print_group_help_if_missing_subcommand(command: &Command) -> bool {
    let group_name = match command {
        Command::Config(args) if args.command.is_none() => "config",
        Command::Folders(args) if args.command.is_none() => "folders",
        Command::Notes(args) if args.command.is_none() => "notes",
        _ => return false,
    };

    let mut root = Cli::command();
    print_subcommand_help(&mut root, group_name);
    true
}

fn print_subcommand_help(root: &mut ClapCommand, group_name: &str) {
    let subcommand = root
        .find_subcommand_mut(group_name)
        .expect("group subcommand should exist");
    subcommand.print_help().expect("print group help");
    println!();
}

fn infer_tool_name(cli: &Cli) -> &'static str {
    match cli.command.as_ref() {
        Some(Command::Tools(_)) => "tools",
        Some(Command::Health) => "health",
        Some(Command::Config(args)) => match &args.command {
            Some(ConfigCommand::Show) => "config.show",
            Some(ConfigCommand::Validate) => "config.validate",
            None => "config",
        },
        Some(Command::Folders(args)) => match &args.command {
            Some(FoldersCommand::List(_)) => "folders.list",
            None => "folders",
        },
        Some(Command::Notes(args)) => match &args.command {
            Some(NotesCommand::List(_)) => "notes.list",
            Some(NotesCommand::Get(_)) => "notes.get",
            None => "notes",
        },
        None => "grn",
    }
}
