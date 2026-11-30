use super::grid::{Edge, EdgeRules, Kind, Pos, Scene, validate_edges};
use super::{parse_document, single_block, split_link, validate_name as base_validate};
use std::collections::HashMap;

pub fn run(input: &str) -> Result<String, String> {
    parse(input).map(|scene| scene.render())
}

fn validate_name(name: &str) -> Result<(), String> {
    base_validate(name, "class ", &[',', '{', '}', '#', '-', '>', '<', '*', '.', '|'])
}

fn parse_relation(line: usize, text: &str) -> Result<Edge, String> {
    let operators = [
        ("--|>", Kind::Generalization),
        ("..|>", Kind::Realization),
        ("*--", Kind::Composition),
        ("-->", Kind::Association),
    ];
    let Some((from, to, kind)) = split_link(text, &operators) else {
        return Err(format!("line {line}: expected a relation operator"));
    };
    if from.is_empty() || to.is_empty() {
        return Err(format!("line {line}: empty relation side"));
    }
    validate_name(from)?;
    validate_name(to)?;
    Ok(Edge { from: from.to_owned(), to: to.to_owned(), kind, line })
}

fn parse(input: &str) -> Result<Scene, String> {
    let document = parse_document(input, "layout")?;
    let layout = single_block(&document, "layout")?;
    if !layout.name.is_empty() {
        validate_name(&layout.name)?;
    }
    if layout.rows.is_empty() {
        return Err("layout block is empty".into());
    }
    let mut coords = HashMap::new();
    for (row, cells) in layout.rows.iter().enumerate() {
        for (col, (name, _)) in cells.iter().enumerate() {
            validate_name(name)?;
            if coords.insert(name.clone(), Pos { group: 0, row, col }).is_some() {
                return Err("duplicate class".into());
            }
        }
    }
    let edges =
        document.statements.iter().map(|(line, text)| parse_relation(*line, text)).collect::<Result<Vec<_>, _>>()?;
    validate_edges(&edges, &coords, EdgeRules::Class)?;
    let outer = layout.name.clone();
    Ok(Scene { blocks: document.blocks, edges, framed: false, outer })
}
