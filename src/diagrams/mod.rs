/// Generates the CLI entry point shared by every diagram module.
macro_rules! run {
    ($diagram:ident) => {
        pub fn run(input: &str) -> Result<String, String> {
            $diagram::parse(input).map(|diagram| diagram.render())
        }
    };
}
pub(super) use run;

/// Returns a line-prefixed error unless `condition` holds.
macro_rules! ensure {
    ($condition:expr, $line:expr, $($arg:tt)*) => {
        if !$condition {
            return Err(format!("line {}: {}", $line, format_args!($($arg)*)));
        }
    };
}

pub mod draw;
pub mod grid;
pub mod sequence;
pub mod usecase;

pub struct Block {
    pub name: String,
    pub line: usize,
    pub rows: Vec<Vec<(String, usize)>>,
}

pub struct Document {
    pub blocks: Vec<Block>,
    pub statements: Vec<(usize, String)>,
}

pub fn single_block<'a>(document: &'a Document, kind: &str) -> Result<&'a Block, String> {
    match document.blocks.as_slice() {
        [block] => Ok(block),
        [] => Err(format!("missing {kind} block")),
        _ => Err(format!("duplicate {kind} block")),
    }
}

pub fn validate_name(name: &str, prefix: &str, forbidden: &[char]) -> Result<(), String> {
    if name.is_empty() {
        return Err("name must not be empty".to_owned());
    }
    if name.chars().any(|character| character.is_control() || forbidden.contains(&character)) {
        return Err(format!("invalid {prefix}name '{}'", name.escape_debug()));
    }
    Ok(())
}

pub fn parse_document(input: &str, expected: &str) -> Result<Document, String> {
    let mut document = Document { blocks: Vec::new(), statements: Vec::new() };
    let mut current = None;
    for (index, raw) in input.lines().enumerate() {
        let (line, text) = (index + 1, raw.trim());
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let content = if current.is_some() {
            if text.starts_with(expected) && text.contains('{') {
                return Err(format!("line {line}: nested {expected}"));
            }
            text
        } else {
            let Some((header, content)) = text.split_once('{') else {
                if text == "}" {
                    return Err(format!("line {line}: unexpected '}}'"));
                }
                let starts = text
                    .strip_prefix(expected)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
                if starts {
                    return Err(format!("line {line}: expected '{{'"));
                }
                document.statements.push((line, text.to_owned()));
                continue;
            };
            let name = header
                .trim()
                .strip_prefix(expected)
                .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
                .ok_or_else(|| format!("line {line}: mixed block kinds"))?;
            current = Some(Block { name: name.trim().to_owned(), line, rows: Vec::new() });
            content
        };
        let closed = content.ends_with('}');
        let block = current.as_mut().unwrap();
        for row in content.strip_suffix('}').unwrap_or(content).split(';') {
            let cells: Vec<_> = row
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(|item| (item.to_owned(), line))
                .collect();
            if !cells.is_empty() {
                block.rows.push(cells);
            }
        }
        if closed {
            document.blocks.push(current.take().unwrap());
        }
    }
    if let Some(block) = current {
        return Err(format!("line {}: unclosed {expected}", block.line));
    }
    Ok(document)
}

/// Finds operators from left to right, returning trimmed endpoints.
pub fn links<'a, K: Copy>(text: &'a str, ops: &'a [(&'a str, K)]) -> impl Iterator<Item = (&'a str, K, &'a str)> + 'a {
    text.char_indices().filter_map(move |(index, _)| {
        ops.iter().find_map(|&(op, kind)| {
            text[index..].strip_prefix(op).map(|right| (text[..index].trim(), kind, right.trim()))
        })
    })
}

/// Splits `left <op> right` using the first operator that matches.
pub fn split_link<'a, K: Copy>(text: &'a str, ops: &'a [(&'a str, K)]) -> Option<(&'a str, &'a str, K)> {
    links(text, ops).next().map(|(left, kind, right)| (left, right, kind))
}
