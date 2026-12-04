//! Generic node/link diagrams with orthogonal, port-based links.

use std::collections::{HashMap, HashSet};

use super::draw::{Canvas, box_width, draw_box};

/// Longest label accepted by the parser.
pub const MAX_LABEL_CHARS: usize = 32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LineBody {
    Solid,
    Dotted,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArrowHead {
    None,
    Open,
    Triangle,
}

#[derive(Clone, Copy)]
pub struct LinkStyle {
    pub body: LineBody,
    pub head: ArrowHead,
}

#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub col: usize,
    pub row: usize,
    pub width: usize,
    pub height: usize,
}

pub struct Node {
    pub id: usize,
    pub label: String,
    pub rect: Rect,
    grid_row: usize,
    grid_col: usize,
}

pub struct Link {
    pub from: usize,
    pub to: usize,
    pub style: LinkStyle,
    pub label: Option<String>,
}

pub struct Diagram {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
}

#[derive(Clone, Copy)]
pub struct Port {
    pub col: usize,
    pub row: usize,
    pub side: Side,
}

pub struct RoutedLink {
    pub from_port: Port,
    pub to_port: Port,
    pub channel_col: Option<usize>,
    pub channel_row: Option<usize>,
    pub style: LinkStyle,
    pub label: Option<String>,
}

/// Link operators. Forward links are a body character followed by a two-character
/// arrow head. Reversed links put the arrow head first, followed by the body.
/// A link with no head repeats the body.
const OPERATORS: &[&str] = &[
    "---", "...", // no head
    "-->", "<--", // solid open arrow
    "..>", "<..", // dotted open arrow
    "-|>", "<|-", // solid closed arrow
    ".|>", "<|.", // dotted closed arrow
];

type LinkParts<'a> = (&'a str, &'a str, LinkStyle, Option<&'a str>);

fn parse_link(line: usize, text: &str) -> Result<LinkParts<'_>, String> {
    let (left, rest, style, reversed) =
        split_link(text).ok_or_else(|| fail(line, "expected a supported connection operator"))?;
    let (right, label) = match rest.split_once(':') {
        Some((right, label)) => (right.trim(), Some(label.trim())),
        None => (rest, None),
    };
    if left.is_empty() || right.is_empty() {
        return Err(fail(line, "a link needs two endpoints"));
    }
    if let Some(label) = label {
        validate_label(line, label)?;
    }
    let (from, to) = if reversed { (right, left) } else { (left, right) };
    Ok((from, to, style, label))
}

/// Parses a graph document.
///
/// # Errors
///
/// Returns an error for malformed sections, invalid labels, duplicate node IDs,
/// unknown connection endpoints, self-loops, or unsupported operators.
pub fn parse(input: &str) -> Result<Diagram, String> {
    let mut sections = HashMap::<&str, Vec<(usize, &str)>>::new();
    let mut seen_sections = HashSet::new();
    let mut section: Option<&str> = None;
    for (index, raw) in input.lines().enumerate() {
        let line = index + 1;
        let text = raw.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if section.is_none() {
            if let Some((name, body)) = text.split_once('{') {
                let name = name.trim();
                if !["alias", "connection", "layout"].contains(&name) {
                    return Err(fail(line, "expected alias, connection, or layout section"));
                }
                if !seen_sections.insert(name) {
                    return Err(fail(line, format!("duplicate {name} section")));
                }
                section = Some(name);
                let body = body.strip_suffix('}').unwrap_or(body).trim();
                if !body.is_empty() {
                    sections.entry(name).or_default().push((line, body));
                }
                if text.ends_with('}') {
                    section = None;
                }
            } else {
                return Err(fail(line, "expected a section"));
            }
        } else {
            let Some(name) = section else {
                return Err(fail(line, "expected a section"));
            };
            let body = text.strip_suffix('}').unwrap_or(text).trim();
            if !body.is_empty() {
                sections.entry(name).or_default().push((line, body));
            }
            if text.ends_with('}') {
                section = None;
            }
        }
    }
    if let Some(name) = section {
        return Err(format!("unclosed {name}"));
    }

    let mut aliases = HashMap::<String, String>::new();
    for (line, text) in sections.get("alias").into_iter().flatten() {
        let (id, label) = text.split_once(':').ok_or_else(|| fail(*line, "expected alias in 'id: label' form"))?;
        let (id, label) = (id.trim(), label.trim());
        validate_label(*line, id)?;
        validate_label(*line, label)?;
        if aliases.insert(id.to_owned(), label.to_owned()).is_some() {
            return Err(fail(*line, format!("duplicate alias '{id}'")));
        }
    }
    let layout_rows: Vec<Vec<(usize, String)>> = sections
        .get("layout")
        .into_iter()
        .flatten()
        .flat_map(|(line, text)| {
            text.split(';').map(move |row| {
                (*line, row.split(',').map(str::trim).filter(|id| !id.is_empty()).map(str::to_owned).collect())
            })
        })
        .filter(|(_, row): &(usize, Vec<String>)| !row.is_empty())
        .map(|(line, row)| row.into_iter().map(|id| (line, id)).collect())
        .collect();
    if layout_rows.is_empty() {
        return Err("missing layout section".into());
    }
    let mut nodes = Vec::new();
    let mut lookup = HashMap::new();
    for (grid_row, row) in layout_rows.into_iter().enumerate() {
        for (grid_col, (line, id)) in row.into_iter().enumerate() {
            let label = aliases.get(&id).map_or(id.as_str(), String::as_str);
            validate_label(line, label)?;
            if lookup.insert(id.clone(), nodes.len()).is_some() {
                return Err(fail(line, format!("duplicate node id '{id}'")));
            }
            let index = nodes.len();
            nodes.push(Node { id: index, label: label.to_owned(), rect: Rect::default(), grid_row, grid_col });
        }
    }
    let mut links = Vec::new();
    for (line, text) in sections.get("connection").into_iter().flatten() {
        let (from, to, style, label) = parse_link(*line, text)?;
        let find = |id: &str| lookup.get(id).copied().ok_or_else(|| fail(*line, format!("unknown node id '{id}'")));
        let (from, to) = (find(from)?, find(to)?);
        if from == to {
            return Err(fail(*line, "a link cannot be a self-loop"));
        }
        links.push(Link { from, to, style, label: label.map(str::to_owned) });
    }

    Ok(Diagram { nodes, links })
}

impl Side {
    const fn index(self) -> usize {
        match self {
            Self::Top => 0,
            Self::Bottom => 1,
            Self::Left => 2,
            Self::Right => 3,
        }
    }

    const fn limit(self) -> usize {
        match self {
            Self::Top | Self::Bottom => 3,
            Self::Left | Self::Right => 1,
        }
    }
}

fn fail(line: usize, message: impl std::fmt::Display) -> String {
    format!("line {line}: {message}")
}

fn validate_label(line: usize, text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err(fail(line, "label must not be empty"));
    }
    if text.chars().any(char::is_control) {
        return Err(fail(line, "label contains a control character"));
    }
    if text.chars().count() > MAX_LABEL_CHARS {
        return Err(fail(line, format!("label is longer than {MAX_LABEL_CHARS} characters")));
    }
    Ok(())
}

fn operator_style(operator: &str) -> Option<(LinkStyle, bool)> {
    let reversed = operator.starts_with('<');
    let (body, head) = if reversed { (&operator[2..], &operator[..2]) } else { (&operator[..1], &operator[1..]) };
    let body = match body {
        "-" => LineBody::Solid,
        "." => LineBody::Dotted,
        _ => return None,
    };
    let head = match head {
        "--" | ".." => ArrowHead::None,
        "->" | ".>" | "<-" | "<." => ArrowHead::Open,
        "|>" | "<|" => ArrowHead::Triangle,
        _ => return None,
    };
    Some((LinkStyle { body, head }, reversed))
}

fn split_link(text: &str) -> Option<(&str, &str, LinkStyle, bool)> {
    text.char_indices().find_map(|(index, _)| {
        OPERATORS.iter().copied().find_map(|operator| {
            let rest = text[index..].strip_prefix(operator)?;
            let (style, reversed) = operator_style(operator)?;
            Some((text[..index].trim(), rest.trim(), style, reversed))
        })
    })
}

fn choose_sides(from: Rect, to: Rect) -> (Side, Side) {
    match from.row.cmp(&to.row) {
        std::cmp::Ordering::Equal => {
            if from.col < to.col {
                (Side::Right, Side::Left)
            } else {
                (Side::Left, Side::Right)
            }
        }
        std::cmp::Ordering::Less => (Side::Bottom, Side::Top),
        std::cmp::Ordering::Greater => (Side::Top, Side::Bottom),
    }
}

fn port_slot(rect: Rect, side: Side, slot: usize, count: usize) -> Port {
    let (col, row) = match side {
        Side::Top | Side::Bottom => {
            let span = rect.width.saturating_sub(3);
            let offset = if count <= 1 { span / 2 } else { slot * span / (count - 1) };
            (rect.col + 1 + offset, if side == Side::Top { rect.row } else { rect.row + rect.height - 1 })
        }
        Side::Left | Side::Right => {
            let col = if side == Side::Left { rect.col } else { rect.col + rect.width - 1 };
            (col, rect.row + rect.height / 2)
        }
    };
    Port { col, row, side }
}

fn has_blocker(diagram: &Diagram, from: usize, to: usize, row: usize, left: usize, right: usize) -> bool {
    diagram.nodes.iter().enumerate().any(|(index, node)| {
        index != from
            && index != to
            && node.rect.row <= row
            && row < node.rect.row + node.rect.height
            && left < node.rect.col + node.rect.width
            && node.rect.col < right
    })
}

fn layout(diagram: &mut Diagram) -> Result<Vec<RoutedLink>, String> {
    let count = diagram.nodes.len();
    let columns = diagram.nodes.iter().map(|node| node.grid_col).max().unwrap_or(0) + 1;
    let mut widths = vec![0; columns];
    for node in &diagram.nodes {
        let width = box_width(&node.label);
        widths[node.grid_col] = widths[node.grid_col].max(width);
    }
    let label_room =
        diagram.links.iter().filter_map(|link| link.label.as_ref()).map(|label| label.chars().count()).max();
    let gap_x = 5.max(label_room.unwrap_or(0) + 3);
    let gap_y = 2 + diagram.links.len().max(1);
    let xs: Vec<_> = widths
        .iter()
        .scan(1, |x, width| {
            let current = *x;
            *x += width + gap_x;
            Some(current)
        })
        .collect();
    for node in &mut diagram.nodes {
        let width = box_width(&node.label);
        let column = node.grid_col;
        node.rect =
            Rect { col: xs[column] + (widths[column] - width) / 2, row: node.grid_row * (3 + gap_y), width, height: 3 };
    }

    let sides: Vec<_> = diagram
        .links
        .iter()
        .map(|link| choose_sides(diagram.nodes[link.from].rect, diagram.nodes[link.to].rect))
        .collect();
    let mut counts = vec![[0usize; 4]; count];
    for (link, (from, to)) in diagram.links.iter().zip(&sides) {
        counts[link.from][from.index()] += 1;
        counts[link.to][to.index()] += 1;
    }
    for (node, count) in diagram.nodes.iter().zip(&counts) {
        for side in [Side::Top, Side::Bottom, Side::Left, Side::Right] {
            let used = count[side.index()];
            if used > side.limit() {
                return Err(format!(
                    "node '{}' has too many links on its {side:?} side (max {})",
                    node.label,
                    side.limit()
                ));
            }
        }
    }

    Ok(route(diagram, &sides, &counts))
}

fn route(diagram: &Diagram, sides: &[(Side, Side)], counts: &[[usize; 4]]) -> Vec<RoutedLink> {
    let count = diagram.nodes.len();
    let mut used = vec![[0usize; 4]; count];
    let mut down_bands: HashMap<(usize, usize), usize> = HashMap::new();
    let mut up_bands: HashMap<(usize, usize), usize> = HashMap::new();
    let mut row_bands: HashMap<usize, usize> = HashMap::new();
    let mut routed = Vec::new();
    for (link, &(from_side, to_side)) in diagram.links.iter().zip(sides) {
        let (from_rect, to_rect) = (diagram.nodes[link.from].rect, diagram.nodes[link.to].rect);
        let mut port = |node: usize, side: Side, rect: Rect| {
            let slot = used[node][side.index()];
            used[node][side.index()] += 1;
            port_slot(rect, side, slot, counts[node][side.index()])
        };
        let from_port = port(link.from, from_side, from_rect);
        let to_port = port(link.to, to_side, to_rect);
        let (channel_col, channel_row) = if matches!(from_side, Side::Top | Side::Bottom) {
            if from_rect.row < to_rect.row {
                let lane = down_bands.entry((from_rect.row, to_rect.row)).or_default();
                let row = from_rect.row + from_rect.height + *lane;
                *lane += 1;
                (None, Some(row))
            } else {
                let lane = up_bands.entry((to_rect.row, from_rect.row)).or_default();
                let row = from_rect.row - 1 - *lane;
                *lane += 1;
                (None, Some(row))
            }
        } else {
            let (left, right) = (from_port.col.min(to_port.col), from_port.col.max(to_port.col));
            if has_blocker(diagram, link.from, link.to, from_port.row, left, right) {
                let lane = row_bands.entry(from_rect.row).or_default();
                let row = from_rect.row + from_rect.height + *lane;
                *lane += 1;
                (None, Some(row))
            } else {
                (Some(usize::midpoint(from_port.col, to_port.col)), None)
            }
        };
        routed.push(RoutedLink {
            from_port,
            to_port,
            channel_col,
            channel_row,
            style: link.style,
            label: link.label.clone(),
        });
    }
    routed
}

const fn body_char(body: LineBody, vertical: bool) -> char {
    match (body, vertical) {
        (LineBody::Solid, true) => '|',
        (LineBody::Solid, false) => '-',
        (LineBody::Dotted, true) => ':',
        (LineBody::Dotted, false) => '.',
    }
}

const fn head_char(head: ArrowHead, side: Side) -> Option<char> {
    match (head, side) {
        (ArrowHead::None, _) => None,
        (ArrowHead::Open | ArrowHead::Triangle, Side::Top) => Some('v'),
        (ArrowHead::Open | ArrowHead::Triangle, Side::Bottom) => Some('^'),
        (ArrowHead::Open | ArrowHead::Triangle, Side::Left) => Some('>'),
        (ArrowHead::Open | ArrowHead::Triangle, Side::Right) => Some('<'),
    }
}

const fn head_cell(port: Port) -> (usize, usize) {
    match port.side {
        Side::Top => (port.row.saturating_sub(1), port.col),
        Side::Bottom => (port.row + 1, port.col),
        Side::Left => (port.row, port.col.saturating_sub(1)),
        Side::Right => (port.row, port.col + 1),
    }
}

fn draw_vertical(canvas: &mut Canvas, link: &RoutedLink, row: usize) {
    let (from, to) = (link.from_port, link.to_port);
    let body = body_char(link.style.body, true);
    let start = if from.side == Side::Bottom { from.row + 1 } else { from.row - 1 };
    canvas.vline(from.col, start, row, body);
    canvas.hline(row, from.col, to.col, body_char(link.style.body, false));
    let (target_row, _) = head_cell(to);
    canvas.vline(to.col, row, target_row, body);
}

fn draw_horizontal(canvas: &mut Canvas, link: &RoutedLink) {
    let (from, to) = (link.from_port, link.to_port);
    let (_, target_col) = head_cell(to);
    let Some(row) = link.channel_row else {
        canvas.hline(from.row, from.col, target_col, body_char(link.style.body, false));
        return;
    };
    let body = body_char(link.style.body, false);
    let (start, approach) = if from.side == Side::Right {
        (from.col + 2, to.col.saturating_sub(2))
    } else {
        (from.col.saturating_sub(2), to.col + 2)
    };
    canvas.hline(from.row, from.col, start, body);
    canvas.vline(start, from.row, row, body_char(link.style.body, true));
    canvas.hline(row, start, approach, body);
    canvas.vline(approach, row, to.row, body_char(link.style.body, true));
    canvas.hline(to.row, approach, target_col, body);
}

fn label_position(link: &RoutedLink) -> Option<(usize, usize)> {
    let label = link.label.as_ref()?;
    let length = label.chars().count();
    let (from, to) = (link.from_port, link.to_port);
    let center = link.channel_col.unwrap_or_else(|| usize::midpoint(from.col, to.col));
    Some((link.channel_row.unwrap_or(from.row), center.saturating_sub(length / 2)))
}

fn draw(canvas: &mut Canvas, link: &RoutedLink) {
    if link.channel_row.is_some() && matches!(link.from_port.side, Side::Top | Side::Bottom) {
        if let Some(row) = link.channel_row {
            draw_vertical(canvas, link, row);
        }
    } else {
        draw_horizontal(canvas, link);
    }
    if let Some(head) = head_char(link.style.head, link.to_port.side) {
        let (row, col) = head_cell(link.to_port);
        canvas.text(row, col, &head.to_string());
    }
    if let (Some(label), Some((row, col))) = (&link.label, label_position(link)) {
        canvas.text(row, col, label);
    }
}

/// Lays out and renders the diagram, mutating each node's rectangle in the process.
///
/// # Errors
///
/// Returns an error when port limits are exceeded.
pub fn render(diagram: &mut Diagram) -> Result<String, String> {
    let routed = layout(diagram)?;
    let mut width = diagram.nodes.iter().map(|node| node.rect.col + node.rect.width).max().unwrap_or(0) + 3;
    let bottom = diagram.nodes.iter().map(|node| node.rect.row + node.rect.height).max().unwrap_or(0);
    let channel = routed.iter().filter_map(|link| link.channel_row).max().unwrap_or(0);
    let mut height = bottom.max(channel + 2);
    for link in &routed {
        let (row, col) = head_cell(link.to_port);
        width = width.max(col + 1);
        height = height.max(row + 1);
        if let (Some(label), Some((row, col))) = (&link.label, label_position(link)) {
            width = width.max(col + label.chars().count());
            height = height.max(row + 1);
        }
    }
    let mut canvas = Canvas::new(width, height);
    for node in &diagram.nodes {
        draw_box(&mut canvas, &node.label, node.rect.col, node.rect.row);
    }
    for link in &routed {
        draw(&mut canvas, link);
    }
    Ok(canvas.render())
}

/// Parses and renders a graph document.
///
/// # Errors
///
/// Returns any parsing or layout error.
pub fn run(input: &str) -> Result<String, String> {
    let mut diagram = parse(input)?;
    render(&mut diagram)
}
