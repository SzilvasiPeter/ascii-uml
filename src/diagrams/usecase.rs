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
    let bad = || format!("line {line}: malformed actor line");
    let rest = text.strip_prefix("actor").unwrap_or_default().trim_start();
    let (right, name) = if let Some(actor) = rest.strip_prefix('(') {
        let (side, name) = actor.split_once(')').ok_or_else(bad)?;
        ensure!(name.starts_with(char::is_whitespace), line, "malformed actor line");
        let right = match side {
            "left" => false,
            "right" => true,
            _ => return Err(bad()),
        };
        (right, name.trim_start())
    } else {
        ensure!(!rest.starts_with(':'), line, "malformed actor line");
        (false, rest)
    };
    let name = name.trim();
    ensure!(!name.is_empty(), line, "actor name must not be empty");
    check(line, name)?;
    Ok((name.to_owned(), right))
}

fn parse_link(line: usize, text: &str) -> Result<(String, String, Option<&'static str>), String> {
    let Some((from, rest, dependency)) = split_link(text, &[("..>", true), ("-->", false)]) else {
        return Err(format!("line {line}: expected an association ('-->')"));
    };
    let (to, dep) = if dependency {
        let (to, label) = rest.split_once(':').ok_or_else(|| format!("line {line}: missing dependency label"))?;
        let dep = match label.trim() {
            "include" => "include",
            "extend" => "extend",
            "" => return Err(format!("line {line}: missing dependency label")),
            label => return Err(format!("line {line}: invalid dependency label '{label}'")),
        };
        (to, Some(dep))
    } else {
        (rest, None)
    };
    let (from, to) = (from.trim(), to.trim());
    let kind = if dep.is_some() { "dependency" } else { "association" };
    let side = if from.is_empty() { "source" } else { "target" };
    ensure!(!from.is_empty() && !to.is_empty(), line, "{kind} {side} must not be empty");
    check(line, from)?;
    check(line, to)?;
    Ok((from.to_owned(), to.to_owned(), dep))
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
        let (mut lookup, mut ucs) = (HashMap::new(), Vec::new());
        for row in &block.rows {
            ensure!(row.len() == 1, row[0].1, "system rows support one use case");
            let (name, line) = &row[0];
            check(*line, name)?;
            let endpoint = Endpoint::Usecase(ucs.len());
            ensure!(lookup.insert(name.clone(), endpoint).is_none(), *line, "duplicate name '{name}'");
            ucs.push(name.clone());
        }
        ensure!(!ucs.is_empty(), block.line, "empty system block has no use cases");
        let mut actors = Vec::new();
        for (line, text) in &document.statements {
            if is_actor(text) {
                let (name, right) = parse_actor(*line, text)?;
                let endpoint = Endpoint::Actor(actors.len());
                ensure!(lookup.insert(name.clone(), endpoint).is_none(), *line, "duplicate name '{name}'");
                actors.push(Actor { name, right });
            }
        }
        let (mut edges, mut pairs, mut deps, mut rows) = (Vec::new(), HashSet::new(), HashSet::new(), HashSet::new());
        for (line, text) in &document.statements {
            if is_actor(text) {
                continue;
            }
            let msg = "a system block, actor declaration, association ('-->'), or dependency ('..>')";
            ensure!(text.contains("..>") || text.contains("-->"), line, "expected {msg}");
            let (from, to, dep) = parse_link(*line, text)?;
            let find =
                |name: &str| lookup.get(name).copied().ok_or_else(|| format!("line {line}: unknown endpoint '{name}'"));
            let (source, target) = (find(&from)?, find(&to)?);
            ensure!(from != to, line, "a relation cannot be a self relation");
            if let Some(dep) = dep {
                let (Endpoint::Usecase(source), Endpoint::Usecase(target)) = (source, target) else {
                    return Err(format!("line {line}: involve an actor"));
                };
                ensure!(deps.insert((source, target)), line, "duplicate dependency");
                let row = 2 + 4 * source;
                let label_row = if target > source { row + 2 } else { row - 2 };
                ensure!(rows.insert(label_row), line, "label row overlaps");
                edges.push(Edge { src: source, dst: target, dep: Some(dep) });
            } else {
                let (actor, usecase) = match (source, target) {
                    (Endpoint::Actor(actor), Endpoint::Usecase(usecase))
                    | (Endpoint::Usecase(usecase), Endpoint::Actor(actor)) => (actor, usecase),
                    (Endpoint::Actor(_), Endpoint::Actor(_)) => return Err(format!("line {line}: two actors")),
                    (Endpoint::Usecase(_), Endpoint::Usecase(_)) => return Err(format!("line {line}: two usecase")),
                };
                ensure!(pairs.insert((actor, usecase)), line, "duplicate relation");
                edges.push(Edge { src: actor, dst: usecase, dep: None });
            }
        }
        Ok(Self { system, ucs, actors, edges })
    }

    fn render(&self) -> String {
        let (mut counts, mut widths) = ([0; 2], [0; 2]);
        for actor in &self.actors {
            let side = usize::from(actor.right);
            counts[side] += 1;
            widths[side] = widths[side].max(actor.name.chars().count().max(3));
        }
        let ([left_count, right_count], [left_width, right_width]) = (counts, widths);
        let usecase_width = self.ucs.iter().map(|name| name.chars().count() + 4).max().unwrap_or(0);
        let dependencies = self.edges.iter().filter(|edge| edge.dep.is_some());
        let lanes = dependencies.clone().filter(|edge| edge.src.abs_diff(edge.dst) > 1).count();
        let left = left_width + 2 * left_count + usize::from(left_count > 0);
        let tw = if dependencies.clone().next().is_some() { usecase_width.max(13) } else { usecase_width };
        let right = left + (tw + 2 + 2 * lanes).max(self.system.chars().count() + 4) + 1;
        let rcol = right + 1 + 2 * right_count + usize::from(right_count > 0);
        let width = if right_count > 0 { (right + 1).max(rcol + right_width) } else { right + 1 };
        let height = (4 * self.ucs.len() + 1).max(3 * left_count.max(right_count));
        let mut canvas = Canvas::new(width, height);
        canvas.frame(Rect::new(left, 0, right - left + 1, 4 * self.ucs.len() + 1), &self.system);
        for (index, name) in self.ucs.iter().enumerate() {
            canvas.text(2 + 4 * index, left + 2, &format!("( {name} )"));
        }
        let mut index = [0; 2];
        for (group, actor) in self.actors.iter().enumerate() {
            let side = usize::from(actor.right);
            let slot = index[side];
            index[side] += 1;
            let (top, start) = (1 + 3 * slot, if actor.right { rcol } else { 0 });
            canvas.text(top, start, &actor.name);
            let lane = if actor.right { right + 2 + 2 * slot } else { left - 2 - 2 * slot };
            let from = if actor.right { start.saturating_sub(1) } else { start + actor.name.chars().count() + 1 };
            for edge in self.edges.iter().filter(|edge| edge.dep.is_none() && edge.src == group) {
                let row = 2 + 4 * edge.dst;
                let x = if actor.right { left + self.ucs[edge.dst].chars().count() + 6 } else { left + 1 };
                route_via(&mut canvas, (from, top), (x, row), lane, Axis::Vertical, ('|', '-', '-'));
            }
        }
        let (down, up) = (left + 4, left + 6);
        let mut lane = 0;
        for edge in dependencies {
            let (src, dst) = (2 + 4 * edge.src, 2 + 4 * edge.dst);
            let (pos, target_row, head) = if dst > src { (down, dst - 1, 'v') } else { (up, dst + 1, '^') };
            let (port_row, line_row) = if dst > src { (src + 1, src + 2) } else { (src - 1, src - 2) };
            canvas.put(pos, port_row, ':');
            let label = edge.dep.unwrap();
            if edge.src.abs_diff(edge.dst) != 1 {
                let px = left + 3 + tw + 2 * lane;
                lane += 1;
                route_via(&mut canvas, (pos, line_row), (pos, target_row), px, Axis::Vertical, (':', '.', head));
            }
            canvas.text(line_row, pos, &format!(": {label}"));
            canvas.put(pos, target_row, head);
        }
        canvas.render(true)
    }
}
