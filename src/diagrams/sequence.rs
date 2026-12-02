use super::draw::{Axis, Canvas, box_width, draw_box, route};
use super::{links, parse_document};

pub fn run(input: &str) -> Result<String, String> {
    Diagram::parse(input).map(|diagram| diagram.render())
}

const ARROWS: &[(&str, (char, bool, bool))] = &[
    ("-->", ('-', true, false)),
    ("<--", ('-', true, true)),
    ("---", ('-', false, false)),
    ("...", ('.', false, false)),
    ("..>", ('.', true, false)),
    ("<..", ('.', true, true)),
];

struct Event {
    from: usize,
    to: usize,
    fill: char,
    head: bool,
    message: String,
}

struct Diagram {
    actors: Vec<String>,
    events: Vec<Event>,
}

fn participant(actors: &mut Vec<String>, name: &str) -> usize {
    actors.iter().position(|actor| actor == name).unwrap_or_else(|| {
        actors.push(name.to_owned());
        actors.len() - 1
    })
}

impl Diagram {
    fn parse(input: &str) -> Result<Self, String> {
        let document = parse_document(input, "")?;
        let (mut participants, mut events) = (Vec::new(), Vec::new());
        for (line, statement) in document.statements {
            let (connection, message) =
                statement.split_once(':').ok_or_else(|| format!("line {line}: expected ':' before the message"))?;
            let message = message.trim();
            let mut splits = links(connection, ARROWS);
            let Some((left, (fill, head, points_left), right)) = splits.next() else {
                return Err(format!("line {line}: expected one of: --> <-- ..> <.. --- ..."));
            };
            ensure!(splits.next().is_none(), line, "expected exactly one arrow");
            ensure!(!left.is_empty() && !right.is_empty(), line, "arrow cannot have empty sides");
            ensure!(left != right, line, "a sender cannot message itself");
            ensure!(!message.is_empty(), line, "message must not be empty");
            let control = [left, right, message].iter().any(|text| text.chars().any(char::is_control));
            ensure!(!control, line, "control characters are not allowed");
            let [left, right] = [left, right].map(|name| participant(&mut participants, name));
            let (from, to) = if points_left { (right, left) } else { (left, right) };
            events.push(Event { from, to, fill, head, message: message.to_owned() });
        }
        if events.is_empty() {
            return Err("no messages found in input".to_owned());
        }
        Ok(Self { actors: participants, events })
    }

    fn render(&self) -> String {
        let widths: Vec<_> = self.actors.iter().map(|name| box_width(name)).collect();
        let longest = self.events.iter().map(|event| event.message.chars().count() + 3).max().unwrap_or(0);
        let gap = longest.max(widths[0] + 2);
        let centers: Vec<_> = (0..self.actors.len()).map(|index| widths[0] / 2 + index * gap).collect();
        let row_width = centers.last().unwrap() + widths.last().unwrap() / 2 + 2;
        let height = 4 + 3 * self.events.len();
        let mut canvas = Canvas::new(row_width, height);
        for (index, name) in self.actors.iter().enumerate() {
            draw_box(&mut canvas, name, centers[index] - widths[index] / 2, 0);
            canvas.vline(centers[index], 3, height - 1, '|');
        }
        for (index, event) in self.events.iter().enumerate() {
            let row = 4 + 3 * index;
            canvas.text(row, centers[event.from.min(event.to)] + 2, &event.message);
            let (from, to) = (centers[event.from], centers[event.to]);
            let (from, to) = if event.from < event.to { (from + 1, to - 1) } else { (from - 1, to + 1) };
            let head = if event.head { if from < to { ">" } else { "<" } } else { "" };
            let (a, b) = ((from, row + 1), (to, row + 1));
            route(&mut canvas, a, b, row + 1, (event.fill, event.fill, head), Axis::Horizontal);
        }
        canvas.render()
    }
}
