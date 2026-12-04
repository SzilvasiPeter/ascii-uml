/// Returns a line-prefixed error unless `condition` holds.
macro_rules! ensure {
    ($condition:expr, $line:expr, $($arg:tt)*) => {
        if !$condition { return Err(format!("line {}: {}", $line, format_args!($($arg)*))); }
    };
}

pub(crate) mod draw;
// TODO: integrate the graph mod usage for the diagrams
// we should remove draw and grid modules
// we should remove most of the mod.rs code expect the useful helpers
pub mod graph;
pub(crate) mod grid;
pub(crate) mod sequence;
pub(crate) mod usecase;

pub(crate) struct Block {
    pub name: String,
    pub line: usize,
    pub rows: Vec<Vec<(String, usize)>>,
}

pub(crate) struct Document {
    pub blocks: Vec<Block>,
    pub statements: Vec<(usize, String)>,
}

pub(crate) fn validate_name(name: &str, prefix: &str, forbidden: &[char]) -> Result<(), String> {
    if name.is_empty() {
        return Err("name must not be empty".to_owned());
    }
    if name.chars().any(|character| character.is_control() || forbidden.contains(&character)) {
        return Err(format!("invalid {prefix}name '{}'", name.escape_debug()));
    }
    Ok(())
}

fn add_rows(block: &mut Block, content: &str, line: usize) {
    let rows = content.split(';').map(|row| {
        row.split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .map(|item| (item.to_owned(), line))
            .collect::<Vec<_>>()
    });
    block.rows.extend(rows.filter(|cells| !cells.is_empty()));
}

pub(crate) fn parse_document(input: &str, expected: &str) -> Result<Document, String> {
    let mut document = Document { blocks: Vec::new(), statements: Vec::new() };
    let mut open = false;
    for (index, raw) in input.lines().enumerate() {
        let (line, text) = (index + 1, raw.trim());
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if open {
            let block = document.blocks.last_mut().unwrap();
            ensure!(!(text.starts_with(expected) && text.contains('{')), line, "nested {expected}");
            add_rows(block, text.strip_suffix('}').unwrap_or(text), line);
            open = !text.ends_with('}');
            continue;
        }
        let Some((header, content)) = text.split_once('{') else {
            ensure!(text != "}", line, "unexpected '}}'");
            let starts = text
                .strip_prefix(expected)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace));
            ensure!(!starts, line, "expected '{{'");
            document.statements.push((line, text.to_owned()));
            continue;
        };
        let name = header
            .trim()
            .strip_prefix(expected)
            .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
            .ok_or_else(|| format!("line {line}: mixed block kinds"))?;
        let mut block = Block { name: name.trim().to_owned(), line, rows: Vec::new() };
        add_rows(&mut block, content.strip_suffix('}').unwrap_or(content), line);
        open = !content.ends_with('}');
        document.blocks.push(block);
    }
    if open {
        return Err(format!("line {}: unclosed {expected}", document.blocks.last().unwrap().line));
    }
    Ok(document)
}

/// Finds operators from left to right, returning trimmed endpoints.
pub(crate) fn links<'a, K: Copy>(
    text: &'a str,
    ops: &'a [(&'a str, K)],
) -> impl Iterator<Item = (&'a str, K, &'a str)> + 'a {
    text.char_indices().filter_map(move |(index, _)| {
        ops.iter().find_map(|&(op, kind)| {
            text[index..].strip_prefix(op).map(|right| (text[..index].trim(), kind, right.trim()))
        })
    })
}
