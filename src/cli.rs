use crate::diagrams::{architecture, class, sequence, usecase};

/// Limit inputs to 4 KiB to bound memory use.
const MAX_INPUT_BYTES: u64 = 4 * 1024;

type Runner = fn(&str) -> Result<String, String>;
const COMMANDS: &[(&str, Runner)] = &[
    ("sequence", sequence::run),
    ("class", class::run),
    ("usecase", usecase::run),
    ("architecture", architecture::run),
];

enum Error {
    Usage(String),
    Message(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage(message) | Self::Message(message) => formatter.write_str(message),
        }
    }
}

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
        Err(Error::Usage(message)) => eprintln!("error: {message}\n\n{}", usage()),
        Err(Error::Message(message)) => eprintln!("error: {message}"),
    }
}

fn execute(args: &[String]) -> Result<String, Error> {
    let Some(command) = args.first() else {
        return Err(Error::Usage("missing command".into()));
    };
    match command.as_str() {
        "-h" | "--help" => return Ok(usage()),
        "-V" | "--version" => {
            return Ok(format!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION")));
        }
        option if option.starts_with('-') => return Err(Error::Usage("unknown option".into())),
        _ => {}
    }
    let Some(&(_, render)) = COMMANDS.iter().find(|(name, _)| *name == command.as_str()) else {
        return Err(Error::Usage("unknown command".into()));
    };
    let [path] = &args[1..] else {
        return Err(match args.len() {
            1 => Error::Usage("missing input file".into()),
            _ => Error::Message("too many input files".into()),
        });
    };
    render(&read_input(path)?).map_err(Error::Message)
}

fn read_input(path: &str) -> Result<String, Error> {
    let failed = |_| Error::Message("failed to read input file".into());
    let metadata = std::fs::metadata(path).map_err(failed)?;
    if !metadata.is_file() {
        return Err(Error::Message("input file is not a regular file".into()));
    }
    if metadata.len() > MAX_INPUT_BYTES {
        return Err(Error::Message("input file is too large".into()));
    }
    std::fs::read_to_string(path).map_err(failed)
}
