//! Shared layout for class and architecture diagrams.

use std::collections::HashSet;

use super::Block;
use super::draw::{Axis, Canvas, Rect, box_width, draw_box, route};
use super::{parse_document, split_link, validate_name as base_validate};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Association,
    Generalization,
    Realization,
    Composition,
}

struct Edge {
    from: usize,
    to: usize,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EdgeRules {
    Class,
    Architecture,
}

const CLASS_FORBIDDEN: &[char] = &[',', '{', '}', '#', '-', '>', '<', '*', '.', '|'];
const ARCH_FORBIDDEN: &[char] = &['{', '}', ';', ',', '#', '|', '<', '>'];
const CLASS_OPS: &[(&str, Kind)] = &[
    ("--|>", Kind::Generalization),
    ("..|>", Kind::Realization),
    ("*--", Kind::Composition),
    ("-->", Kind::Association),
];
const ARCH_OPS: &[(&str, Kind)] = &[("-->", Kind::Association)];

impl EdgeRules {
    fn class(self) -> bool {
        self == Self::Class
    }
    fn named(self, line: usize, name: &str) -> Result<(), String> {
        let (prefix, forbidden) = if self.class() { ("class ", CLASS_FORBIDDEN) } else { ("service ", ARCH_FORBIDDEN) };
        let result = base_validate(name, prefix, forbidden);
        if self.class() { result } else { result.map_err(|message| format!("line {line}: {message}")) }
    }
    fn edge(self, line: usize, text: &str) -> Result<(String, String, Kind), String> {
        ensure!(self.class() || text.matches("-->").count() == 1, line, "expected exactly one '-->'");
        let ops = if self.class() { CLASS_OPS } else { ARCH_OPS };
        let (from, to, kind) =
            split_link(text, ops).ok_or_else(|| format!("line {line}: expected a relation operator"))?;
        let side = if self.class() { "relation" } else { "connection" };
        ensure!(!from.is_empty() && !to.is_empty(), line, "empty {side} side");
        self.named(line, from)?;
        self.named(line, to)?;
        Ok((from.to_owned(), to.to_owned(), kind))
    }
}

pub fn parse(input: &str, rules: EdgeRules) -> Result<Scene, String> {
    let document = parse_document(input, if rules.class() { "layout" } else { "group" })?;
    let blocks = document.blocks;
    if blocks.is_empty() {
        return Err(if rules.class() { "missing layout block".into() } else { "no groups".into() });
    }
    if rules.class() && blocks.len() > 1 {
        return Err("duplicate layout block".into());
    }
    if rules.class() && !blocks[0].name.is_empty() {
        rules.named(blocks[0].line, &blocks[0].name)?;
    }
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    for (group, block) in blocks.iter().enumerate() {
        if !rules.class() && !block.name.is_empty() {
            base_validate(&block.name, "group ", ARCH_FORBIDDEN)
                .map_err(|message| format!("line {}: {message}", block.line))?;
            ensure!(seen.insert(block.name.as_str()), block.line, "duplicate name");
        }
        if block.rows.is_empty() {
            return Err(if rules.class() {
                "layout block is empty".into()
            } else {
                format!("line {}: empty group", block.line)
            });
        }
        for (row, cells) in block.rows.iter().enumerate() {
            for (col, (name, line)) in cells.iter().enumerate() {
                if !rules.class() && name.contains("-->") {
                    return Err(format!("line {line}: connections must be outside groups"));
                }
                rules.named(*line, name)?;
                let duplicate =
                    if rules.class() { "duplicate class".into() } else { format!("line {line}: duplicate name") };
                ensure!(seen.insert(name.as_str()), *line, "{duplicate}");
                nodes.push(Node { name: name.clone(), group, row, col });
            }
        }
    }
    let mut edges = Vec::new();
    let mut pairs = HashSet::new();
    for (line, text) in &document.statements {
        let (from, to, kind) = rules.edge(*line, text)?;
        let find = |name: &str| {
            let missing = if rules.class() { format!("class '{name}'") } else { "service".to_owned() };
            let index = nodes.iter().position(|node| node.name == name);
            index.ok_or_else(|| format!("line {line}: unknown {missing}"))
        };
        let (source, target) = (find(&from)?, find(&to)?);
        let (from, to) = (&nodes[source], &nodes[target]);
        let oneself = if rules.class() { "a class cannot relate to itself" } else { "cannot connect to itself" };
        ensure!((from.group, from.row, from.col) != (to.group, to.row, to.col), line, "{oneself}");
        let pair = if source <= target { (source, target) } else { (target, source) };
        let (adjacent, message) = match (rules.class(), from.group == to.group) {
            (true, _) if from.row != to.row => (from.row == to.row + 1, "target must be in same/previous row"),
            (true, _) => (from.col.abs_diff(to.col) == 1, "target not adjacent in same row"),
            (false, true) => (from.row.abs_diff(to.row) + from.col.abs_diff(to.col) == 1, "not adjacent in group"),
            _ => (from.group.abs_diff(to.group) == 1, "groups not adjacent"),
        };
        let duplicate = if rules.class() { "multiple relations" } else { "duplicate connection" };
        if !rules.class() || from.row == to.row {
            ensure!(pairs.insert(pair), line, "{duplicate}");
        }
        ensure!(adjacent, line, "{message}");
        edges.push(Edge { from: source, to: target, kind });
    }
    Ok(Scene { blocks, nodes, edges, framed: !rules.class() })
}

struct Node {
    name: String,
    group: usize,
    row: usize,
    col: usize,
}

pub struct Scene {
    blocks: Vec<Block>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    framed: bool,
}

impl Scene {
    pub fn render(&self) -> String {
        let columns = self.blocks.iter().flat_map(|block| &block.rows).map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0; columns];
        self.nodes.iter().for_each(|node| widths[node.col] = widths[node.col].max(box_width(&node.name)));
        let pad = 2 * usize::from(self.framed);
        let width = widths.iter().sum::<usize>() + 5 * widths.len().saturating_sub(1) + 2 * pad;
        let (row_gap, group_gap) = self.edges.iter().fold((1, 1), |(rows, groups), edge| {
            let (source, target) = (&self.nodes[edge.from], &self.nodes[edge.to]);
            if source.group == target.group && source.row != target.row {
                (rows + 1, groups)
            } else if source.group.abs_diff(target.group) == 1 {
                (rows, groups + 1)
            } else {
                (rows, groups)
            }
        });
        let xs: Vec<_> = widths.iter().scan(pad, |x, width| Some(std::mem::replace(x, *x + width + 5))).collect();
        let (mut groups, mut top) = (Vec::new(), 0);
        for block in &self.blocks {
            let height = 2 * pad + 3 * block.rows.len() + row_gap * block.rows.len().saturating_sub(1);
            groups.push(Rect::new(0, top, width, height));
            top += height + group_gap;
        }
        let boxes: Vec<_> = self
            .nodes
            .iter()
            .map(|node| {
                let width = box_width(&node.name);
                let y = groups[node.group].y + pad + node.row * (3 + row_gap);
                Rect::new(xs[node.col] + (widths[node.col] - width) / 2, y, width, 3)
            })
            .collect();
        let mut canvas = Canvas::new(width, top - group_gap);
        let (mut row_slot, mut cross_slot) = (0, 0);
        if self.framed {
            self.blocks.iter().zip(&groups).for_each(|(block, group)| canvas.frame(*group, &block.name));
        }
        self.nodes.iter().zip(&boxes).for_each(|(node, rect)| draw_box(&mut canvas, &node.name, rect.x, rect.y));
        for edge in &self.edges {
            let (from, to) = (boxes[edge.from], boxes[edge.to]);
            let (source, target) = (&self.nodes[edge.from], &self.nodes[edge.to]);
            let (vertical, horizontal) = if edge.kind == Kind::Realization { (':', '.') } else { ('|', '-') };
            if (source.group, source.row) == (target.group, target.row) {
                draw_same_row(&mut canvas, edge.kind, from, to, source.col < target.col, horizontal);
                continue;
            }
            let down = (target.group, target.row) > (source.group, source.row);
            let (start, end) = if down { (from.y + from.h - 1, to.y) } else { (from.y, to.y + to.h - 1) };
            let step = if down { 1 } else { -1 };
            let start = if edge.kind == Kind::Composition { start } else { start.saturating_add_signed(step) };
            let a = (from.x + from.w / 2, start);
            let b = (to.x + 2, end);
            let (base, slot) = if source.group == target.group {
                (from.y.min(to.y) + 3, &mut row_slot)
            } else {
                let group = groups[source.group.min(target.group)];
                (group.y + group.h, &mut cross_slot)
            };
            let lane = base + *slot;
            *slot += 1;
            let head = if edge.kind == Kind::Composition { "|" } else { ["^", "v"][usize::from(down)] };
            route(&mut canvas, a, b, lane, (vertical, horizontal, head), Axis::Horizontal);
            if edge.kind == Kind::Composition {
                canvas.text(if down { from.y + from.h - 1 } else { from.y }, from.x + from.w / 2, "*");
            }
        }
        canvas.render()
    }
}

fn draw_same_row(canvas: &mut Canvas, kind: Kind, from: Rect, to: Rect, left_to_right: bool, glyph: char) {
    let (left, right) = if left_to_right { (from, to) } else { (to, from) };
    let (start, end) = (left.x + left.w, right.x);
    let head = match kind {
        Kind::Composition => "*",
        Kind::Association => [">", "<"][usize::from(!left_to_right)],
        Kind::Generalization | Kind::Realization => ["|>", "<|"][usize::from(!left_to_right)],
    };
    let (a, b) = if (kind == Kind::Composition) == left_to_right { (end - 1, start) } else { (start, end - 1) };
    let row = left.y + 1;
    route(canvas, (a, row), (b, row), row, (glyph, glyph, head), Axis::Horizontal);
}
