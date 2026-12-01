use super::draw::{Canvas, arrow_h, box_width, draw_box};
use super::{links, parse_document};

super::run!(Diagram);

const ARROWS: &[(&str, (char, bool, bool))] = &[
    ("-->", ('-', true, false)),
    ("<--", ('-', true, true)),
    ("---", ('-', false, false)),
    ("...", ('.', false, false)),
    ("..>", ('.', true, false)),
    ("<..", ('.', true, true)),
];

#[derive(Debug)]
struct Event {
    from: usize,
    to: usize,
    fill: char,
    head: bool,
    message: String,
}

#[derive(Debug)]
struct Diagram {
    actors: Vec<String>,
    events: Vec<Event>,
}

impl Diagram {
    fn parse(input: &str) -> Result<Self, String> {
        let document = parse_document(input, "")?;
        if !document.blocks.is_empty() {
            return Err("no messages found in input".to_owned());
        }
        let (mut participants, mut events) = (Vec::new(), Vec::new());
        for (line, statement) in document.statements {
            let (connection, message) =
                statement.split_once(':').ok_or_else(|| format!("line {line}: expected ':' before the message"))?;
            let message = message.trim();
            let mut splits = links(connection, ARROWS);
            let Some((left, (fill, head, points_left), right)) = splits.next() else {
                return Err(format!("line {line}: expected one of: --> <-- ..> <.. --- ..."));
            };
            if splits.next().is_some() {
                return Err(format!("line {line}: expected exactly one arrow"));
            } else if left.is_empty() || right.is_empty() {
                return Err(format!("line {line}: arrow cannot have empty sides"));
            } else if left == right {
                return Err(format!("line {line}: a sender cannot message itself"));
            } else if message.is_empty() {
                return Err(format!("line {line}: message must not be empty"));
            } else if [left, right, message].iter().any(|text| text.chars().any(char::is_control)) {
                return Err(format!("line {line}: control characters are not allowed"));
            }
            let [left, right] = [left, right].map(|name| {
                participants.iter().position(|participant| participant == name).unwrap_or_else(|| {
                    participants.push(name.to_owned());
                    participants.len() - 1
                })
            });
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
        let mut gaps: Vec<_> = widths.windows(2).map(|pair| pair[0] / 2 + pair[1] / 2 + 2).collect();
        for event in &self.events {
            let (left, right) = (event.from.min(event.to), event.from.max(event.to));
            let required = event.message.chars().count() + 3;
            gaps[left] += required.saturating_sub(gaps[left..right].iter().sum());
        }
        let row_width = widths[0] / 2 + gaps.iter().sum::<usize>() + widths.last().unwrap() / 2 + 2;
        let mut centers = vec![widths[0] / 2];
        for gap in gaps {
            centers.push(*centers.last().unwrap() + gap);
        }
        let lefts: Vec<_> = centers.iter().zip(&widths).map(|(center, width)| center - width / 2).collect();
        let height = 4 + 3 * self.events.len();
        let mut canvas = Canvas::new(row_width, height);
        for (index, name) in self.actors.iter().enumerate() {
            draw_box(&mut canvas, name, lefts[index], 0);
            canvas.vline(centers[index], 3, height - 1, '|');
        }
        for (index, event) in self.events.iter().enumerate() {
            let row = 4 + 3 * index;
            canvas.text(row, centers[event.from.min(event.to)] + 2, &event.message);
            let (from, to) = if event.from < event.to {
                (centers[event.from] + 1, centers[event.to] - 1)
            } else {
                (centers[event.from] - 1, centers[event.to] + 1)
            };
            let head = if event.head { if from < to { ">" } else { "<" } } else { "" };
            arrow_h(&mut canvas, row + 1, from, to, event.fill, head);
        }
        canvas.render(false)
    }
}
