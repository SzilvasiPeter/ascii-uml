use std::collections::HashMap;
use std::collections::HashSet;

use super::grid::{Edge, EdgeRules, Kind, Pos, Scene, validate_edges};
use super::{parse_document, split_link, validate_name as base_validate};

pub fn run(input: &str) -> Result<String, String> {
    parse(input).map(|scene| scene.render())
}

fn validate_name(name: &str, kind: &str, line: usize) -> Result<(), String> {
    if name.is_empty() {
        return Err(format!("line {line}: empty {kind} name"));
    }
    base_validate(name, &format!("{kind} "), &['{', '}', ';', ',', '#', '|', '<', '>'])
        .map_err(|error| format!("line {line}: {error}"))
}

fn parse_connection(text: &str, line: usize) -> Result<(String, String), String> {
    if text.matches("-->").count() != 1 {
        return Err(format!("line {line}: expected exactly one '-->'"));
    }
    let (from, to, ()) = split_link(text, &[("-->", ())]).unwrap();
    if from.is_empty() || to.is_empty() {
        return Err(format!("line {line}: empty connection side"));
    }
    Ok((from.to_owned(), to.to_owned()))
}

fn parse(input: &str) -> Result<Scene, String> {
    let document = parse_document(input, "group")?;
    let groups = document.blocks;
    if groups.is_empty() {
        return Err("no groups".into());
    }
    let mut seen = HashSet::new();
    let mut coords = HashMap::new();
    for (group_index, group) in groups.iter().enumerate() {
        if !group.name.is_empty() {
            validate_name(&group.name, "group", group.line)?;
            if !seen.insert(group.name.clone()) {
                return Err(format!("line {}: duplicate name", group.line));
            }
        }
        if group.rows.is_empty() {
            return Err(format!("line {}: empty group", group.line));
        }
        for (row_index, row) in group.rows.iter().enumerate() {
            for (col_index, (name, line)) in row.iter().enumerate() {
                if name.contains("-->") {
                    return Err(format!("line {line}: connections must be outside groups"));
                }
                validate_name(name, "service", *line)?;
                if !seen.insert(name.clone()) {
                    return Err(format!("line {line}: duplicate name"));
                }
                coords.insert(name.clone(), Pos { group: group_index, row: row_index, col: col_index });
            }
        }
    }
    let mut edges = Vec::new();
    for (line, text) in document.statements {
        let (from, to) = parse_connection(&text, line)?;
        edges.push(Edge { from, to, kind: Kind::Association, line });
    }
    validate_edges(&edges, &coords, EdgeRules::Architecture)?;
    Ok(Scene { blocks: groups, edges, framed: true, outer: String::new() })
}
