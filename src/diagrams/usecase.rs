use std::collections::{HashMap, HashSet};

use super::draw::{Axis, Canvas, Rect, route};
use super::{parse_document, split_link, validate_name as base_validate};

pub fn run(input: &str) -> Result<String, String> {
    Diagram::parse(input).map(|diagram| diagram.render())
}

const FORBIDDEN: &[char] = &['{', '}', '#', ',', ':', '|', '<', '>', '(', ')'];

struct Node {
    name: String,
    actor: Option<bool>,
}

struct Edge {
    src: usize,
    dst: usize,
    dep: Option<&'static str>,
}

struct Diagram {
    system: String,
    ucs: usize,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

fn is_actor(text: &str) -> bool {
    text.strip_prefix("actor")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace) || rest.starts_with([':', '(']))
}

fn check(line: usize, name: &str) -> Result<(), String> {
    base_validate(name, "", FORBIDDEN).map_err(|message| format!("line {line}: {message}"))
}

fn parse_actor(line: usize, text: &str) -> Result<(String, bool), String> {
    let malformed = || format!("line {line}: malformed actor line");
    let rest = text.strip_prefix("actor").unwrap_or_default().trim_start();
    let (right, name) = if let Some(inner) = rest.strip_prefix('(') {
        let (side, name) = inner.split_once(')').ok_or_else(malformed)?;
        ensure!(
            name.starts_with(char::is_whitespace) && matches!(side, "left" | "right"),
            line,
            "malformed actor line"
        );
        (side == "right", name.trim_start())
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
    let (from, rest, dependency) = split_link(text, &[("..>", true), ("-->", false)])
        .ok_or_else(|| format!("line {line}: expected an association ('-->')"))?;
    let (to, dep) = if dependency {
        let (to, label) = rest.split_once(':').ok_or_else(|| format!("line {line}: missing dependency label"))?;
        let dep = match label.trim() {
            "include" => Some("include"),
            "extend" => Some("extend"),
            "" => return Err(format!("line {line}: missing dependency label")),
            label => return Err(format!("line {line}: invalid dependency label '{label}'")),
        };
        (to, dep)
    } else {
        (rest, None)
    };
    let (from, to) = (from.trim(), to.trim());
    let kind = if dep.is_some() { "dependency" } else { "association" };
    let side = if from.is_empty() { "source" } else { "target" };
    ensure!(!from.is_empty() && !to.is_empty(), line, "{kind} {side} must not be empty");
    Ok((from.to_owned(), to.to_owned(), dep))
}

impl Diagram {
    fn parse(input: &str) -> Result<Self, String> {
        let document = parse_document(input, "system")?;
        let [block] = document.blocks.as_slice() else {
            return Err(
                if document.blocks.is_empty() { "missing system block" } else { "duplicate system block" }.into()
            );
        };
        let system = block.name.clone();
        if !system.is_empty() {
            check(block.line, &system)?;
        }
        let (mut lookup, mut nodes) = (HashMap::new(), Vec::new());
        for row in &block.rows {
            ensure!(row.len() == 1, row[0].1, "system rows support one use case");
            let (name, line) = &row[0];
            check(*line, name)?;
            ensure!(lookup.insert(name.clone(), nodes.len()).is_none(), *line, "duplicate name '{name}'");
            nodes.push(Node { name: name.clone(), actor: None });
        }
        let ucs = nodes.len();
        ensure!(ucs > 0, block.line, "empty system block has no use cases");
        for (line, text) in document.statements.iter().filter(|(_, text)| is_actor(text)) {
            let (name, right) = parse_actor(*line, text)?;
            ensure!(lookup.insert(name.clone(), nodes.len()).is_none(), *line, "duplicate name '{name}'");
            nodes.push(Node { name, actor: Some(right) });
        }
        let (mut edges, mut pairs, mut deps, mut rows) = (Vec::new(), HashSet::new(), HashSet::new(), HashSet::new());
        for (line, text) in document.statements.iter().filter(|(_, text)| !is_actor(text)) {
            let msg = "a system block, actor declaration, association ('-->'), or dependency ('..>')";
            ensure!(text.contains("..>") || text.contains("-->"), line, "expected {msg}");
            let (from, to, dep) = parse_link(*line, text)?;
            let find =
                |name: &str| lookup.get(name).copied().ok_or_else(|| format!("line {line}: unknown endpoint '{name}'"));
            let (source, target) = (find(&from)?, find(&to)?);
            ensure!(from != to, line, "a relation cannot be a self relation");
            let (source_node, target_node) = (&nodes[source], &nodes[target]);
            if let Some(dep) = dep {
                ensure!(source_node.actor.is_none() && target_node.actor.is_none(), line, "involve an actor");
                ensure!(deps.insert((source, target)), line, "duplicate dependency");
                let row = 2 + 4 * source;
                ensure!(rows.insert(if target > source { row + 2 } else { row - 2 }), line, "label row overlaps");
                edges.push(Edge { src: source, dst: target, dep: Some(dep) });
            } else {
                let (actor, usecase) = match (source_node.actor, target_node.actor) {
                    (Some(_), None) => (source, target),
                    (None, Some(_)) => (target, source),
                    (Some(_), Some(_)) => return Err(format!("line {line}: two actors")),
                    (None, None) => return Err(format!("line {line}: two usecase")),
                };
                ensure!(pairs.insert((actor, usecase)), line, "duplicate relation");
                edges.push(Edge { src: actor, dst: usecase, dep: None });
            }
        }
        Ok(Self { system, ucs, nodes, edges })
    }

    fn render(&self) -> String {
        let (usecases, actors) = self.nodes.split_at(self.ucs);
        let (mut counts, mut widths) = ([0; 2], [0; 2]);
        for actor in actors {
            let side = usize::from(actor.actor.unwrap());
            counts[side] += 1;
            widths[side] = widths[side].max(actor.name.chars().count().max(3));
        }
        let usecase_width = usecases.iter().map(|node| node.name.chars().count() + 4).max().unwrap_or(0);
        let lanes = self.edges.iter().filter(|edge| edge.dep.is_some()).count();
        let left = widths[0] + 2 * counts[0] + usize::from(counts[0] > 0);
        let tw = if self.edges.iter().any(|edge| edge.dep.is_some()) { usecase_width.max(13) } else { usecase_width };
        let right = left + (tw + 2 + 2 * lanes).max(self.system.chars().count() + 4) + 1;
        let rcol = right + 1 + 2 * counts[1] + usize::from(counts[1] > 0);
        let width = if counts[1] > 0 { (right + 1).max(rcol + widths[1]) } else { right + 1 };
        let height = (4 * self.ucs + 1).max(3 * counts[0].max(counts[1]));
        let mut canvas = Canvas::new(width, height);
        canvas.frame(Rect::new(left, 0, right - left + 1, 4 * self.ucs + 1), &self.system);
        usecases.iter().enumerate().for_each(|(index, node)| {
            canvas.text(2 + 4 * index, left + 2, &format!("( {} )", node.name));
        });
        for (group, actor) in actors.iter().enumerate() {
            let on_right = actor.actor.unwrap();
            let slot = actors[..group].iter().filter(|other| other.actor == actor.actor).count();
            let (top, start) = (1 + 3 * slot, if on_right { rcol } else { 0 });
            canvas.text(top, start, &actor.name);
            let lane = if on_right { right + 2 + 2 * slot } else { left - 2 - 2 * slot };
            let from = if on_right { start.saturating_sub(1) } else { start + actor.name.chars().count() + 1 };
            for edge in self.edges.iter().filter(|edge| edge.dep.is_none() && edge.src == self.ucs + group) {
                let row = 2 + 4 * edge.dst;
                let x = if on_right { left + usecases[edge.dst].name.chars().count() + 6 } else { left + 1 };
                route(&mut canvas, (from, top), (x, row), lane, ('|', '-', "-"), Axis::Vertical);
            }
        }
        for (index, edge) in self.edges.iter().filter(|edge| edge.dep.is_some()).enumerate() {
            let (src, dst) = (2 + 4 * edge.src, 2 + 4 * edge.dst);
            let (pos, target_row, head) = if dst > src { (left + 4, dst - 1, "v") } else { (left + 6, dst + 1, "^") };
            let (port_row, line_row) = if dst > src { (src + 1, src + 2) } else { (src - 1, src - 2) };
            canvas.put(pos, port_row, ':');
            let px = left + 3 + tw + 2 * index;
            route(&mut canvas, (pos, line_row), (pos, target_row), px, (':', '.', head), Axis::Vertical);
            canvas.text(line_row, pos, &format!(": {}", edge.dep.unwrap()));
            canvas.text(target_row, pos, head);
        }
        canvas.render()
    }
}
