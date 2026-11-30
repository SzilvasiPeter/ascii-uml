use std::collections::{HashMap, HashSet};

use super::draw::{Axis, Canvas, Rect, route_via};
use super::{parse_document, single_block, split_link, validate_name as base_validate};

super::run!(Diagram);

struct Actor {
    name: String,
    right: bool,
}

struct Edge {
    src: usize,
    dst: usize,
    dep: Option<&'static str>,
}

struct Diagram {
    system: String,
    ucs: Vec<String>,
    actors: Vec<Actor>,
    edges: Vec<Edge>,
}

fn is_actor(text: &str) -> bool {
    text.strip_prefix("actor")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with([':', '(']))
}

fn check(line: usize, name: &str) -> Result<(), String> {
    base_validate(name, "", &['{', '}', '#', ',', ':', '|', '<', '>', '(', ')'])
        .map_err(|message| format!("line {line}: {message}"))
}

fn parse_actor(line: usize, text: &str) -> Result<(String, bool), String> {
    let rest = text.strip_prefix("actor").unwrap_or_default().trim_start();
    let bad = || format!("line {line}: malformed actor line");
    let (right, name) = if let Some(actor) = rest.strip_prefix('(') {
        let (side, actor) = actor.split_once(')').ok_or_else(bad)?;
        if !actor.starts_with(char::is_whitespace) {
            return Err(bad());
        }
        let right = match side {
            "left" => false,
            "right" => true,
            _ => return Err(bad()),
        };
        (right, actor.trim_start())
    } else if rest.starts_with(':') {
        return Err(bad());
    } else {
        (false, rest)
    };
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("line {line}: actor name must not be empty"));
    }
    check(line, name)?;
    Ok((name.to_owned(), right))
}

fn ends(line: usize, kind: &str, from: &str, to: &str) -> Result<(String, String), String> {
    let (from, to) = (from.trim(), to.trim());
    if from.is_empty() || to.is_empty() {
        let side = if from.is_empty() { "source" } else { "target" };
        return Err(format!("line {line}: {kind} {side} must not be empty"));
    }
    check(line, from)?;
    check(line, to)?;
    Ok((from.to_owned(), to.to_owned()))
}

fn parse_link(line: usize, text: &str) -> Result<(String, String, Option<&'static str>), String> {
    let bad = || format!("line {line}: expected an association ('-->')");
    let Some((from, rest, dependency)) = split_link(text, &[("..>", true), ("-->", false)]) else {
        return Err(bad());
    };
    let (to, dep) = if dependency {
        let missing = || format!("line {line}: missing dependency label");
        let (to, label) = rest.split_once(':').ok_or_else(missing)?;
        let dep = match label.trim() {
            "include" => "include",
            "extend" => "extend",
            "" => return Err(missing()),
            label => return Err(format!("line {line}: invalid dependency label '{label}'")),
        };
        (to, Some(dep))
    } else {
        (rest, None)
    };
    let (from, to) = ends(line, if dependency { "dependency" } else { "association" }, from, to)?;
    Ok((from, to, dep))
}

#[derive(Clone, Copy)]
enum Endpoint {
    Actor(usize),
    Usecase(usize),
}

impl Diagram {
    fn parse(input: &str) -> Result<Self, String> {
        let document = parse_document(input, "system")?;
        let block = single_block(&document, "system")?;
        let system = block.name.clone();
        if !system.is_empty() {
            check(block.line, &system)?;
        }
        let mut lookup = HashMap::new();
        let mut ucs = Vec::new();
        for row in &block.rows {
            let [entry] = row.as_slice() else {
                return Err(format!("line {}: system rows support one use case", row[0].1));
            };
            let (name, line) = entry;
            check(*line, name)?;
            if lookup.insert(name.clone(), Endpoint::Usecase(ucs.len())).is_some() {
                return Err(format!("line {line}: duplicate name '{name}'"));
            }
            ucs.push(name.clone());
        }
        if ucs.is_empty() {
            return Err(format!("line {}: empty system block has no use cases", block.line));
        }
        let mut actors = Vec::new();
        for (line, text) in &document.statements {
            if is_actor(text) {
                let (name, right) = parse_actor(*line, text)?;
                if lookup.insert(name.clone(), Endpoint::Actor(actors.len())).is_some() {
                    return Err(format!("line {line}: duplicate name '{name}'"));
                }
                actors.push(Actor { name, right });
            }
        }
        let (mut edges, mut pairs) = (Vec::new(), HashSet::new());
        let (mut deps, mut rows) = (HashSet::new(), HashSet::new());
        for (line, text) in &document.statements {
            if is_actor(text) {
                continue;
            }
            if !text.contains("..>") && !text.contains("-->") {
                let msg = "a system block, actor declaration, association ('-->'), or dependency ('..>')";
                return Err(format!("line {line}: expected {msg}"));
            }
            let (from, to, dep) = parse_link(*line, text)?;
            let find =
                |name: &str| lookup.get(name).copied().ok_or_else(|| format!("line {line}: unknown endpoint '{name}'"));
            let (source, target) = (find(&from)?, find(&to)?);
            if from == to {
                return Err(format!("line {line}: a relation cannot be a self relation"));
            }
            if let Some(dep) = dep {
                let (Endpoint::Usecase(source), Endpoint::Usecase(target)) = (source, target) else {
                    return Err(format!("line {line}: involve an actor"));
                };
                if !deps.insert((source, target)) {
                    return Err(format!("line {line}: duplicate dependency"));
                }
                let row = 2 + 4 * source;
                let label_row = if target > source { row + 2 } else { row - 2 };
                if !rows.insert(label_row) {
                    return Err(format!("line {line}: label row overlaps"));
                }
                edges.push(Edge { src: source, dst: target, dep: Some(dep) });
            } else {
                let (actor, usecase) = match (source, target) {
                    (Endpoint::Actor(actor), Endpoint::Usecase(usecase))
                    | (Endpoint::Usecase(usecase), Endpoint::Actor(actor)) => (actor, usecase),
                    (Endpoint::Actor(_), Endpoint::Actor(_)) => {
                        return Err(format!("line {line}: two actors"));
                    }
                    (Endpoint::Usecase(_), Endpoint::Usecase(_)) => {
                        return Err(format!("line {line}: two usecase"));
                    }
                };
                if !pairs.insert((actor, usecase)) {
                    return Err(format!("line {line}: duplicate relation"));
                }
                edges.push(Edge { src: actor, dst: usecase, dep: None });
            }
        }
        Ok(Self { system, ucs, actors, edges })
    }

    fn render(&self) -> String {
        let layout = Layout::new(self);
        let mut canvas = Canvas::new(layout.width, layout.height);
        canvas.frame(Rect::new(layout.left, 0, layout.right - layout.left + 1, 4 * self.ucs.len() + 1), &self.system);
        for (index, name) in self.ucs.iter().enumerate() {
            canvas.text(2 + 4 * index, layout.left + 2, &format!("( {name} )"));
        }
        self.draw_actors(&layout, &mut canvas);
        self.draw_dependencies(&layout, &mut canvas);
        canvas.render(true)
    }

    fn draw_actors(&self, layout: &Layout, canvas: &mut Canvas) {
        let mut index = [0; 2];
        for (group, actor) in self.actors.iter().enumerate() {
            let side = usize::from(actor.right);
            let slot = index[side];
            index[side] += 1;
            let start = if actor.right { layout.rcol } else { 0 };
            let width = actor.name.chars().count().max(3);
            let top = 1 + 5 * slot;
            let left = start + (width - 3) / 2;
            for (row, glyph) in [" o ", "/|\\", "/ \\"].into_iter().enumerate() {
                canvas.text(top + row, left, glyph);
            }
            canvas.text(top + 3, start + (width - actor.name.chars().count()) / 2, &actor.name);
            let mut links = self.edges.iter().filter(|edge| edge.dep.is_none() && edge.src == group).peekable();
            if links.peek().is_none() {
                continue;
            }
            let arms = top + 1;
            let lane = if actor.right { layout.right + 2 + 2 * slot } else { layout.left - 2 - 2 * slot };
            let start = if actor.right { left - 1 } else { left + 3 };
            for edge in links {
                let row = 2 + 4 * edge.dst;
                let right = layout.left + self.ucs[edge.dst].chars().count() + 5;
                let x = if actor.right { right + 1 } else { layout.left + 1 };
                route_via(canvas, (start, arms), (x, row), lane, Axis::Vertical, ('|', '-', '-'));
            }
        }
    }

    fn draw_dependencies(&self, layout: &Layout, canvas: &mut Canvas) {
        let (down, up) = (layout.left + 4, layout.left + 6);
        let mut lane = 0;
        for edge in self.edges.iter().filter(|edge| edge.dep.is_some()) {
            let (src, dst) = (2 + 4 * edge.src, 2 + 4 * edge.dst);
            let (pos, target_row, head) = if dst > src { (down, dst - 1, 'v') } else { (up, dst + 1, '^') };
            let (port_row, line_row) = if dst > src { (src + 1, src + 2) } else { (src - 1, src - 2) };
            canvas.put(pos, port_row, ':');
            let label = edge.dep.unwrap();
            if edge.src.abs_diff(edge.dst) != 1 {
                let px = layout.left + 3 + layout.tw + 2 * lane;
                lane += 1;
                canvas.hline(line_row, pos + 2 + label.chars().count(), px - 1, '.');
                canvas.put(px, line_row, '+');
                let (top, bottom) = (line_row.min(target_row) + 1, line_row.max(target_row) - 1);
                canvas.vline(px, top, bottom, ':');
                canvas.put(px, target_row, '+');
                canvas.hline(target_row, pos + 1, px - 1, '.');
            }
            canvas.text(line_row, pos, &format!(": {label}"));
            canvas.put(pos, target_row, head);
        }
    }
}

struct Layout {
    left: usize,
    right: usize,
    rcol: usize,
    tw: usize,
    width: usize,
    height: usize,
}

impl Layout {
    fn new(diagram: &Diagram) -> Self {
        let (mut counts, mut widths) = ([0; 2], [0; 2]);
        for actor in &diagram.actors {
            let side = usize::from(actor.right);
            counts[side] += 1;
            widths[side] = widths[side].max(actor.name.chars().count().max(3));
        }
        let ([left_count, right_count], [left_width, right_width]) = (counts, widths);
        let usecase_width = diagram.ucs.iter().map(|name| name.chars().count() + 4).max().unwrap_or(0);
        let has_dependencies = diagram.edges.iter().any(|edge| edge.dep.is_some());
        let lanes = diagram.edges.iter().filter(|edge| edge.dep.is_some() && edge.src.abs_diff(edge.dst) > 1).count();
        let left = left_width + 2 * left_count + usize::from(left_count > 0);
        let tw = if has_dependencies { usecase_width.max(13) } else { usecase_width };
        let right = left + (tw + 2 + 2 * lanes).max(diagram.system.chars().count() + 4) + 1;
        let rcol = right + 1 + 2 * right_count + usize::from(right_count > 0);
        let width = if right_count > 0 { (right + 1).max(rcol + right_width) } else { right + 1 };
        let height = (4 * diagram.ucs.len() + 1).max(5 * left_count.max(right_count));
        Self { left, right, rcol, tw, width, height }
    }
}
