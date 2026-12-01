use crate::diagrams::grid::{self, EdgeRules};
use crate::diagrams::{sequence, usecase};

/// Limit inputs to 4 KiB to bound memory use.
const MAX_INPUT_BYTES: u64 = 4 * 1024;

type Runner = fn(&str) -> Result<String, String>;
const COMMANDS: &[(&str, Runner)] = &[
    ("sequence", sequence::run),
    ("class", |input| grid::parse(input, EdgeRules::Class).map(|scene| scene.render())),
    ("usecase", usecase::run),
    ("architecture", |input| grid::parse(input, EdgeRules::Architecture).map(|scene| scene.render())),
];

pub fn usage() -> String {
    let commands =
        COMMANDS.iter().map(|(name, _)| format!("  {name:<13} Build a {name} diagram")).collect::<Vec<_>>().join("\n");
    format!(
        "Create ASCII UML diagrams from text descriptions.\n\n\
         Usage: {} <COMMAND> FILE\n\n\
         Commands:\n{commands}\n\n\
         Options:\n  -h, --help     Show help\n  -V, --version  Show version\n\n\
         Input must be a regular file, max {} KiB.\n",
        env!("CARGO_PKG_NAME"),
        MAX_INPUT_BYTES / 1024,
    )
}

pub fn run(args: &[String]) {
    match execute(args) {
        Ok(message) => println!("{message}"),
        Err((true, message)) => eprintln!("error: {message}\n\n{}", usage()),
        Err((false, message)) => eprintln!("error: {message}"),
    }
}

fn execute(args: &[String]) -> Result<String, (bool, String)> {
    let fail = |usage: bool, message: &str| Err((usage, message.to_owned()));
    let Some(command) = args.first() else {
        return fail(true, "missing command");
    };
    match command.as_str() {
        "-h" | "--help" => return Ok(usage()),
        "-V" | "--version" => return Ok(format!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))),
        option if option.starts_with('-') => return fail(true, "unknown option"),
        _ => {}
    }
    let Some(&(_, render)) = COMMANDS.iter().find(|(name, _)| *name == command.as_str()) else {
        return fail(true, "unknown command");
    };
    let [path] = &args[1..] else {
        return match args.len() {
            1 => fail(true, "missing input file"),
            _ => fail(false, "too many input files"),
        };
    };
    render(&read_input(path)?).map_err(|message| (false, message))
}

fn read_input(path: &str) -> Result<String, (bool, String)> {
    let failed = |_| (false, "failed to read input file".to_owned());
    let metadata = std::fs::metadata(path).map_err(failed)?;
    if !metadata.is_file() {
        return Err((false, "input file is not a regular file".into()));
    }
    if metadata.len() > MAX_INPUT_BYTES {
        return Err((false, "input file is too large".into()));
    }
    std::fs::read_to_string(path).map_err(failed)
}
