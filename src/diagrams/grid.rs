//! Shared layout for class and architecture diagrams.

use std::collections::{HashMap, HashSet};

use super::Block;
use super::draw::{Axis, Canvas, Rect, arrow_h, arrow_v, box_width, draw_box, frame_text, route_via};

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

#[derive(Clone, Copy)]
pub enum EdgeRules {
    Class,
    Architecture,
}

pub fn validate_edges(edges: &[Edge], coords: &HashMap<String, Pos>, rules: EdgeRules) -> Result<(), String> {
    let mut pairs = HashSet::new();
    for edge in edges {
        let (Some(&from), Some(&to)) = (coords.get(&edge.from), coords.get(&edge.to)) else {
            let missing = if coords.contains_key(&edge.from) { &edge.to } else { &edge.from };
            return Err(match rules {
                EdgeRules::Class => format!("line {}: unknown class '{missing}'", edge.line),
                EdgeRules::Architecture => format!("line {}: unknown service", edge.line),
            });
        };
        if from == to {
            let message = match rules {
                EdgeRules::Class => "a class cannot relate to itself",
                EdgeRules::Architecture => "cannot connect to itself",
            };
            return Err(format!("line {}: {message}", edge.line));
        }
        let pair = if edge.from <= edge.to {
            (edge.from.as_str(), edge.to.as_str())
        } else {
            (edge.to.as_str(), edge.from.as_str())
        };
        match rules {
            EdgeRules::Class if from.row == to.row => {
                if from.col.abs_diff(to.col) != 1 {
                    return Err(format!(
                        "line {}: target '{}' not adjacent to '{}' in same row",
                        edge.line, edge.to, edge.from
                    ));
                }
                if !pairs.insert(pair) {
                    return Err(format!(
                        "line {}: multiple relations between '{}' and '{}'",
                        edge.line, edge.from, edge.to
                    ));
                }
            }
            EdgeRules::Class if from.row != to.row + 1 => {
                return Err(format!(
                    "line {}: target '{}' must be in same/previous row as '{}'",
                    edge.line, edge.to, edge.from
                ));
            }
            EdgeRules::Class => {}
            EdgeRules::Architecture => {
                if !pairs.insert(pair) {
                    let (from, to) = pair;
                    return Err(format!(
                        "line {}: duplicate connection between '{}' and '{}'",
                        edge.line,
                        from.escape_debug(),
                        to.escape_debug()
                    ));
                }
                let adjacent = if from.group == to.group {
                    from.row.abs_diff(to.row) + from.col.abs_diff(to.col) == 1
                } else {
                    from.group.abs_diff(to.group) == 1
                };
                if !adjacent {
                    let message = if from.group == to.group { "not adjacent in group" } else { "groups not adjacent" };
                    return Err(format!("line {}: {message}", edge.line));
                }
            }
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
    pub outer: String,
}

struct Layout<'a> {
    scene: &'a Scene,
    boxes: HashMap<&'a str, Rect>,
    pos: HashMap<&'a str, Pos>,
    groups: Vec<Rect>,
    rows: Vec<Vec<usize>>,
    width: usize,
}

impl<'a> Layout<'a> {
    fn new(scene: &'a Scene) -> Self {
        let widths = columns(scene);
        let pad = 2 * usize::from(scene.framed);
        let width = widths.iter().sum::<usize>() + 5 * widths.len().saturating_sub(1) + 2 * pad;
        let pos = positions(&scene.blocks);
        let mut gaps: Vec<Vec<usize>> = scene.blocks.iter().map(|b| vec![0; b.rows.len().saturating_sub(1)]).collect();
        let mut cross = vec![0; scene.blocks.len().saturating_sub(1)];
        for edge in &scene.edges {
            let (Some(source), Some(target)) = (pos.get(edge.from.as_str()), pos.get(edge.to.as_str())) else {
                continue;
            };
            if source.group == target.group && source.row != target.row {
                gaps[source.group][source.row.min(target.row)] += 1;
            } else if source.group.abs_diff(target.group) == 1 && source.col != target.col {
                cross[source.group.min(target.group)] += 1;
            }
        }
        let xs = xs(&widths, pad);
        let (mut groups, mut rows, mut boxes) = (Vec::new(), Vec::new(), HashMap::new());
        let mut top = 0;
        for (group, block) in scene.blocks.iter().enumerate() {
            let mut y = top + 2 * usize::from(scene.framed);
            let row_tops: Vec<_> = (0..block.rows.len())
                .map(|row| {
                    let at = y;
                    y += 3;
                    if row + 1 < block.rows.len() {
                        y += 1 + gaps[group][row];
                    }
                    at
                })
                .collect();
            let height = y - top + 2 * usize::from(scene.framed);
            groups.push(Rect::new(0, top, width, height));
            for (row, cells) in block.rows.iter().enumerate() {
                for (col, (name, _)) in cells.iter().enumerate() {
                    let width = box_width(name);
                    let x = xs[col] + (widths[col] - width) / 2;
                    boxes.insert(name.as_str(), Rect::new(x, row_tops[row], width, 3));
                }
            }
            rows.push(row_tops);
            top += height + 1 + cross.get(group).copied().unwrap_or(0);
        }
        Self { scene, boxes, pos, groups, rows, width }
    }

    fn render(&self) -> String {
        let height = self.groups.last().map_or(0, |group| group.bottom() + 1);
        let mut canvas = Canvas::new(self.width, height);
        for (group, block) in self.scene.blocks.iter().enumerate() {
            if self.scene.framed {
                canvas.frame(self.groups[group], &block.name);
            }
            for (row, cells) in block.rows.iter().enumerate() {
                for (name, _) in cells {
                    let rect = self.boxes[name.as_str()];
                    draw_box(&mut canvas, name, rect.x, self.rows[group][row]);
                }
            }
        }
        let (mut row_lanes, mut cross_lanes) = (HashMap::new(), HashMap::new());
        for edge in &self.scene.edges {
            let (Some(&from), Some(&to)) = (self.boxes.get(edge.from.as_str()), self.boxes.get(edge.to.as_str()))
            else {
                continue;
            };
            let (source, target) = (self.pos[edge.from.as_str()], self.pos[edge.to.as_str()]);
            let (vertical, horizontal) = edge.kind.glyphs();
            let down = target.group > source.group || (source.group == target.group && target.row > source.row);
            let (a, b) = if down {
                let start = if edge.kind == Kind::Composition { from.bottom() } else { from.bottom() + 1 };
                ((from.center_x(), start), to.top_port(1))
            } else {
                let start = if edge.kind == Kind::Composition { from.y } else { from.y.saturating_sub(1) };
                ((from.center_x(), start), to.bottom_port(1))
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
                    let slot = cross_lanes.entry(gap).or_insert(0);
                    let lane = self.groups[gap].bottom() + 1 + *slot;
                    *slot += 1;
                    route_via(&mut canvas, a, b, lane, Axis::Horizontal, (vertical, horizontal, head));
                }
            } else if source.row == target.row {
                draw_same_row(&mut canvas, edge.kind, from, to, source.col < target.col, horizontal);
            } else {
                let gap = source.row.min(target.row);
                let slot = row_lanes.entry((source.group, gap)).or_insert(0);
                let lane = self.rows[source.group][gap] + 3 + *slot;
                *slot += 1;
                route_via(&mut canvas, a, b, lane, Axis::Horizontal, (vertical, horizontal, head));
            }
            if edge.kind == Kind::Composition && !(source.group == target.group && source.row == target.row) {
                canvas.set(from.center_x(), if down { from.bottom() } else { from.y }, '*');
            }
        }
        let rendered = canvas.render(true);
        if self.scene.outer.is_empty() { rendered } else { frame_text(&self.scene.outer, &rendered) }
    }
}

fn columns(scene: &Scene) -> Vec<usize> {
    let mut widths = vec![0; scene.blocks.iter().flat_map(|b| &b.rows).map(Vec::len).max().unwrap_or(0)];
    for block in &scene.blocks {
        for row in &block.rows {
            for (col, (name, _)) in row.iter().enumerate() {
                widths[col] = widths[col].max(box_width(name));
            }
        }
    }
    widths
}

fn xs(widths: &[usize], pad: usize) -> Vec<usize> {
    widths.iter().enumerate().map(|(col, _)| pad + widths[..col].iter().map(|width| width + 5).sum::<usize>()).collect()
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

fn positions(blocks: &[Block]) -> HashMap<&str, Pos> {
    blocks
        .iter()
        .enumerate()
        .flat_map(|(group, block)| {
            block.rows.iter().enumerate().flat_map(move |(row, cells)| {
                cells.iter().enumerate().map(move |(col, (name, _))| (name.as_str(), Pos { group, row, col }))
            })
        })
        .collect()
}

impl Scene {
    pub fn render(&self) -> String {
        Layout::new(self).render()
    }
}
