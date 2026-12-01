//! Shared layout for class and architecture diagrams.

use std::collections::{HashMap, HashSet};

use super::Block;
use super::draw::{Axis, Canvas, Rect, arrow_h, arrow_v, box_width, draw_box, route_via};
use super::{parse_document, split_link, validate_name as base_validate};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Association,
    Generalization,
    Realization,
    Composition,
}

impl Kind {
    fn glyphs(self) -> (char, char) {
        if self == Self::Realization { (':', '.') } else { ('|', '-') }
    }
}

pub struct Edge {
    pub from: String,
    pub to: String,
    pub kind: Kind,
    pub line: usize,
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
const ARCH_OPS: &[(&str, ())] = &[("-->", ())];

impl EdgeRules {
    fn class(self) -> bool {
        self == Self::Class
    }
    fn entity(self) -> &'static str {
        if self.class() { "class " } else { "service " }
    }
    fn forbidden(self) -> &'static [char] {
        if self.class() { CLASS_FORBIDDEN } else { ARCH_FORBIDDEN }
    }
    fn edge_name(self, name: &str, line: usize) -> Result<(), String> {
        if !self.class() && name.is_empty() {
            return Err(format!("line {line}: empty service name"));
        }
        base_validate(name, self.entity(), self.forbidden())
            .map_err(|error| if self.class() { error } else { format!("line {line}: {error}") })
    }
    fn edge(self, line: usize, text: &str) -> Result<Edge, String> {
        let (from, to, kind) = if self.class() {
            split_link(text, CLASS_OPS).ok_or_else(|| format!("line {line}: expected a relation operator"))?
        } else {
            if text.matches("-->").count() != 1 {
                return Err(format!("line {line}: expected exactly one '-->'"));
            }
            let (from, to, ()) = split_link(text, ARCH_OPS).unwrap();
            (from, to, Kind::Association)
        };
        if from.is_empty() || to.is_empty() {
            let side = if self.class() { "relation" } else { "connection" };
            return Err(format!("line {line}: empty {side} side"));
        }
        if self.class() {
            self.edge_name(from, line)?;
            self.edge_name(to, line)?;
        }
        Ok(Edge { from: from.to_owned(), to: to.to_owned(), kind, line })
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
        base_validate(&blocks[0].name, "class ", CLASS_FORBIDDEN)?;
    }
    let (mut seen, mut coords) = (HashSet::new(), HashMap::new());
    for (group, block) in blocks.iter().enumerate() {
        if !rules.class() && !block.name.is_empty() {
            base_validate(&block.name, "group ", ARCH_FORBIDDEN)
                .map_err(|error| format!("line {}: {error}", block.line))?;
            if !seen.insert(block.name.clone()) {
                return Err(format!("line {}: duplicate name", block.line));
            }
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
                rules.edge_name(name, *line)?;
                if !seen.insert(name.clone()) {
                    return Err(if rules.class() {
                        "duplicate class".into()
                    } else {
                        format!("line {line}: duplicate name")
                    });
                }
                coords.insert(name.clone(), Pos { group, row, col });
            }
        }
    }
    let edges = document.statements.iter().map(|(l, t)| rules.edge(*l, t)).collect::<Result<Vec<_>, _>>()?;
    validate_edges(&edges, &coords, rules)?;
    Ok(Scene { blocks, edges, framed: !rules.class() })
}

pub fn validate_edges(edges: &[Edge], coords: &HashMap<String, Pos>, rules: EdgeRules) -> Result<(), String> {
    let mut pairs = HashSet::new();
    for edge in edges {
        let (Some(&from), Some(&to)) = (coords.get(&edge.from), coords.get(&edge.to)) else {
            let missing = if coords.contains_key(&edge.from) { &edge.to } else { &edge.from };
            return Err(if rules.class() {
                format!("line {}: unknown class '{missing}'", edge.line)
            } else {
                format!("line {}: unknown service", edge.line)
            });
        };
        if from == to {
            let message = if rules.class() { "a class cannot relate to itself" } else { "cannot connect to itself" };
            return Err(format!("line {}: {message}", edge.line));
        }
        let pair = if edge.from <= edge.to { (&*edge.from, &*edge.to) } else { (&*edge.to, &*edge.from) };
        if rules.class() {
            if from.row == to.row {
                ensure!(from.col.abs_diff(to.col) == 1, edge.line, "target not adjacent in same row");
                ensure!(pairs.insert(pair), edge.line, "multiple relations");
            } else {
                ensure!(from.row == to.row + 1, edge.line, "target must be in same/previous row");
            }
        } else {
            ensure!(pairs.insert(pair), edge.line, "duplicate connection");
            let adjacent = if from.group == to.group {
                from.row.abs_diff(to.row) + from.col.abs_diff(to.col) == 1
            } else {
                from.group.abs_diff(to.group) == 1
            };
            let message = if from.group == to.group { "not adjacent in group" } else { "groups not adjacent" };
            ensure!(adjacent, edge.line, "{message}");
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pos {
    pub group: usize,
    pub row: usize,
    pub col: usize,
}

pub struct Scene {
    pub blocks: Vec<Block>,
    pub edges: Vec<Edge>,
    pub framed: bool,
}

impl Scene {
    #[allow(clippy::too_many_lines)]
    pub fn render(&self) -> String {
        let scene = self;
        let mut widths = vec![0; scene.blocks.iter().flat_map(|b| &b.rows).map(Vec::len).max().unwrap_or(0)];
        let mut pos = HashMap::new();
        for (group, block) in scene.blocks.iter().enumerate() {
            for (row, cells) in block.rows.iter().enumerate() {
                for (col, (name, _)) in cells.iter().enumerate() {
                    widths[col] = widths[col].max(box_width(name));
                    pos.insert(name.as_str(), Pos { group, row, col });
                }
            }
        }
        let pad = 2 * usize::from(scene.framed);
        let width = widths.iter().sum::<usize>() + 5 * widths.len().saturating_sub(1) + 2 * pad;
        let (mut row_extra, mut cross_extra) = (0, 0);
        for edge in &scene.edges {
            let (Some(source), Some(target)) = (pos.get(edge.from.as_str()), pos.get(edge.to.as_str())) else {
                continue;
            };
            if source.group == target.group && source.row != target.row {
                row_extra += 1;
            } else if source.group.abs_diff(target.group) == 1 && source.col != target.col {
                cross_extra += 1;
            }
        }
        let xs: Vec<_> = widths
            .iter()
            .enumerate()
            .map(|(col, _)| pad + widths[..col].iter().map(|w| w + 5).sum::<usize>())
            .collect();
        let (row_gap, group_gap) = (1 + row_extra, 1 + cross_extra);
        let (mut groups, mut rows, mut boxes) = (Vec::new(), Vec::new(), HashMap::new());
        let mut top = 0;
        for block in &scene.blocks {
            let y = top + pad;
            let row_tops: Vec<_> = (0..block.rows.len()).map(|row| y + row * (3 + row_gap)).collect();
            let height = 2 * pad + 3 * block.rows.len() + row_gap * block.rows.len().saturating_sub(1);
            groups.push(Rect::new(0, top, width, height));
            for (row, cells) in block.rows.iter().enumerate() {
                for (col, (name, _)) in cells.iter().enumerate() {
                    let w = box_width(name);
                    let x = xs[col] + (widths[col] - w) / 2;
                    boxes.insert(name.as_str(), Rect::new(x, row_tops[row], w, 3));
                }
            }
            rows.push(row_tops);
            top += height + group_gap;
        }
        let height = groups.last().map_or(0, |group| group.bottom() + 1);
        let mut canvas = Canvas::new(width, height);
        for (group, block) in scene.blocks.iter().enumerate() {
            if scene.framed {
                canvas.frame(groups[group], &block.name);
            }
            for (row, cells) in block.rows.iter().enumerate() {
                for (name, _) in cells {
                    let rect = boxes[name.as_str()];
                    draw_box(&mut canvas, name, rect.x, rows[group][row]);
                }
            }
        }
        let (mut row_slot, mut cross_slot) = (0, 0);
        for edge in &scene.edges {
            let (Some(&from), Some(&to)) = (boxes.get(edge.from.as_str()), boxes.get(edge.to.as_str())) else {
                continue;
            };
            let (source, target) = (pos[edge.from.as_str()], pos[edge.to.as_str()]);
            let (vertical, horizontal) = edge.kind.glyphs();
            let down = target.group > source.group || (source.group == target.group && target.row > source.row);
            let (a, b) = if down {
                let start = if edge.kind == Kind::Composition { from.bottom() } else { from.bottom() + 1 };
                ((from.center_x(), start), (to.x + 2, to.y))
            } else {
                let start = if edge.kind == Kind::Composition { from.y } else { from.y.saturating_sub(1) };
                ((from.center_x(), start), (to.x + 2, to.bottom()))
            };
            let head = match edge.kind {
                Kind::Composition => vertical,
                Kind::Association | Kind::Generalization | Kind::Realization => {
                    if down {
                        'v'
                    } else {
                        '^'
                    }
                }
            };
            if source.group != target.group {
                let gap = source.group.min(target.group);
                if a.0 == b.0 {
                    arrow_v(&mut canvas, a.0, a.1, b.1, vertical, head);
                } else {
                    let lane = groups[gap].bottom() + 1 + cross_slot;
                    cross_slot += 1;
                    route_via(&mut canvas, a, b, lane, Axis::Horizontal, (vertical, horizontal, head));
                }
            } else if source.row == target.row {
                draw_same_row(&mut canvas, edge.kind, from, to, source.col < target.col, horizontal);
            } else {
                let gap = source.row.min(target.row);
                let lane = rows[source.group][gap] + 3 + row_slot;
                row_slot += 1;
                route_via(&mut canvas, a, b, lane, Axis::Horizontal, (vertical, horizontal, head));
            }
            if edge.kind == Kind::Composition && !(source.group == target.group && source.row == target.row) {
                canvas.set(from.center_x(), if down { from.bottom() } else { from.y }, '*');
            }
        }
        canvas.render(true)
    }
}

fn draw_same_row(canvas: &mut Canvas, kind: Kind, from: Rect, to: Rect, left_to_right: bool, glyph: char) {
    let (left, right) = if left_to_right { (from, to) } else { (to, from) };
    let (start, end) = (left.x + left.w, right.x);
    let (from_x, to_x, head) = match (kind, left_to_right) {
        (Kind::Composition, true) => (end - 1, start, "*"),
        (Kind::Composition, false) => (start, end - 1, "*"),
        (Kind::Generalization | Kind::Realization, true) => (start, end - 1, "|>"),
        (Kind::Generalization | Kind::Realization, false) => (end - 1, start, "<|"),
        (Kind::Association, true) => (start, end - 1, ">"),
        (Kind::Association, false) => (end - 1, start, "<"),
    };
    arrow_h(canvas, left.y + 1, from_x, to_x, glyph, head);
}
