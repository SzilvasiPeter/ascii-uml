//! Canvas, boxes, and orthogonal routing shared by every diagram.

#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl Rect {
    pub const fn new(x: usize, y: usize, w: usize, h: usize) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(self) -> usize {
        self.x + self.w - 1
    }

    pub const fn bottom(self) -> usize {
        self.y + self.h - 1
    }

    pub const fn center_x(self) -> usize {
        self.x + self.w / 2
    }

    pub fn top_port(self, slot: usize) -> (usize, usize) {
        (self.x + 1 + slot.min(self.w.saturating_sub(3)), self.y)
    }

    pub fn bottom_port(self, slot: usize) -> (usize, usize) {
        (self.x + 1 + slot.min(self.w.saturating_sub(3)), self.bottom())
    }
}

pub struct Canvas(Vec<Vec<char>>);

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self(vec![vec![' '; width]; height])
    }

    pub fn put(&mut self, x: usize, y: usize, glyph: char) {
        let current = self.0[y][x];
        let horizontal = matches!(current, '-' | '.');
        let vertical = matches!(current, '|' | ':');
        self.0[y][x] = if current == ' ' || current == glyph {
            glyph
        } else if current == '+'
            || glyph == '+'
            || (horizontal && matches!(glyph, '|' | ':'))
            || (vertical && matches!(glyph, '-' | '.'))
        {
            '+'
        } else {
            glyph
        };
    }

    pub fn set(&mut self, x: usize, y: usize, glyph: char) {
        self.0[y][x] = glyph;
    }

    pub fn text(&mut self, row: usize, col: usize, text: &str) {
        for (offset, glyph) in text.chars().enumerate() {
            self.0[row][col + offset] = glyph;
        }
    }

    pub fn hline(&mut self, row: usize, a: usize, b: usize, glyph: char) {
        for col in a.min(b)..=a.max(b) {
            self.put(col, row, glyph);
        }
    }

    pub fn vline(&mut self, col: usize, a: usize, b: usize, glyph: char) {
        for row in a.min(b)..=a.max(b) {
            self.put(col, row, glyph);
        }
    }

    pub fn frame(&mut self, rect: Rect, title: &str) {
        self.hline(rect.y, rect.x, rect.right(), '-');
        self.hline(rect.bottom(), rect.x, rect.right(), '-');
        for row in rect.y + 1..rect.bottom() {
            self.put(rect.x, row, '|');
            self.put(rect.right(), row, '|');
        }
        for (x, y) in [(rect.x, rect.y), (rect.x, rect.bottom()), (rect.right(), rect.y), (rect.right(), rect.bottom())]
        {
            self.put(x, y, '+');
        }
        self.text(rect.y, rect.x + 1, &format!(" {title} "));
    }

    pub fn render(self, trim: bool) -> String {
        self.0
            .into_iter()
            .map(|row| {
                let line: String = row.into_iter().collect();
                if trim { line.trim_end().to_owned() } else { line }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub fn box_width(label: &str) -> usize {
    (label.chars().count() + 4) | 1
}

pub fn draw_box(canvas: &mut Canvas, label: &str, x: usize, y: usize) {
    let width = box_width(label);
    let border = format!("+{}+", "-".repeat(width - 2));
    let middle = format!("| {label}{}|", " ".repeat(width - 3 - label.chars().count()));
    for (row, line) in [border.as_str(), &middle, &border].into_iter().enumerate() {
        canvas.text(y + row, x, line);
    }
}

/// Draws a horizontal line and writes `head` so it ends at `to`.
pub fn arrow_h(canvas: &mut Canvas, row: usize, from: usize, to: usize, glyph: char, head: &str) {
    canvas.hline(row, from, to, glyph);
    let start = if to >= from { to + 1 - head.chars().count() } else { to };
    canvas.text(row, start, head);
}

/// Draws a vertical line and puts a `^`/`v` head on its endpoint.
pub fn arrow_v(canvas: &mut Canvas, col: usize, from: usize, to: usize, glyph: char, head: char) {
    canvas.vline(col, from, to, glyph);
    canvas.set(col, to, head);
}

#[derive(Clone, Copy)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Routes `a -> b` through a horizontal or vertical lane, then writes the head at `b`.
pub fn route_via(
    canvas: &mut Canvas,
    a: (usize, usize),
    b: (usize, usize),
    lane: usize,
    axis: Axis,
    (vertical, horizontal, head): (char, char, char),
) {
    match axis {
        Axis::Horizontal if a.0 == b.0 => canvas.vline(a.0, a.1, b.1, vertical),
        Axis::Horizontal => {
            canvas.vline(a.0, a.1, lane, vertical);
            canvas.hline(lane, a.0, b.0, horizontal);
            canvas.vline(b.0, lane, b.1, vertical);
        }
        Axis::Vertical if a.1 == b.1 => canvas.hline(a.1, a.0, b.0, horizontal),
        Axis::Vertical => {
            canvas.hline(a.1, a.0, lane, horizontal);
            canvas.vline(lane, a.1, b.1, vertical);
            canvas.hline(b.1, lane, b.0, horizontal);
        }
    }
    canvas.set(b.0, b.1, head);
}

/// Frames arbitrary text, used by class diagrams with a named layout.
pub fn frame_text(title: &str, content: &str) -> String {
    let lines: Vec<_> = content.lines().collect();
    let width = lines.iter().chain([&title]).map(|s| s.chars().count()).max().unwrap_or(0) + 4;
    let mut canvas = Canvas::new(width, lines.len() + 2);
    canvas.frame(Rect::new(0, 0, width, lines.len() + 2), title);
    for (row, line) in lines.iter().enumerate() {
        canvas.text(row + 1, 1, &format!(" {line}"));
    }
    canvas.render(true)
}
