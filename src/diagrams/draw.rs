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
}

pub struct Canvas(Vec<Vec<char>>);

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self(vec![vec![' '; width]; height])
    }
    pub fn put(&mut self, x: usize, y: usize, glyph: char) {
        let current = self.0[y][x];
        let cross = current == '+'
            || glyph == '+'
            || matches!((current, glyph), ('-' | '.', '|' | ':') | ('|' | ':', '-' | '.'));
        self.0[y][x] = if cross && current != glyph { '+' } else { glyph };
    }
    pub fn text(&mut self, row: usize, col: usize, text: &str) {
        self.0[row].iter_mut().skip(col).zip(text.chars()).for_each(|(cell, glyph)| *cell = glyph);
    }
    pub fn hline(&mut self, row: usize, a: usize, b: usize, glyph: char) {
        (a.min(b)..=a.max(b)).for_each(|col| self.put(col, row, glyph));
    }
    pub fn vline(&mut self, col: usize, a: usize, b: usize, glyph: char) {
        (a.min(b)..=a.max(b)).for_each(|row| self.put(col, row, glyph));
    }
    pub fn frame(&mut self, rect: Rect, title: &str) {
        let (right, bottom) = (rect.x + rect.w - 1, rect.y + rect.h - 1);
        self.hline(rect.y, rect.x, right, '-');
        self.hline(bottom, rect.x, right, '-');
        self.vline(rect.x, rect.y, bottom, '|');
        self.vline(right, rect.y, bottom, '|');
        for (x, y) in [(rect.x, rect.y), (rect.x, bottom), (right, rect.y), (right, bottom)] {
            self.put(x, y, '+');
        }
        self.text(rect.y, rect.x + 1, &format!(" {title} "));
    }
    pub fn render(self) -> String {
        let rows: Vec<_> =
            self.0.into_iter().map(|row| row.into_iter().collect::<String>().trim_end().to_owned()).collect();
        rows.join("\n")
    }
}

pub fn box_width(label: &str) -> usize {
    (label.chars().count() + 4) | 1
}

pub fn draw_box(canvas: &mut Canvas, label: &str, x: usize, y: usize) {
    let width = box_width(label);
    let border = format!("+{}+", "-".repeat(width - 2));
    let middle = format!("| {label}{}|", " ".repeat(width - 3 - label.chars().count()));
    [border.as_str(), &middle, &border].into_iter().enumerate().for_each(|(row, line)| canvas.text(y + row, x, line));
}

type Point = (usize, usize);
type Glyphs<'a> = (char, char, &'a str);

#[derive(Clone, Copy)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// Routes `a -> b` through a lane on `axis`, then writes the head ending at `b`.
pub fn route(canvas: &mut Canvas, a: Point, b: Point, lane: usize, (v, h, head): Glyphs, axis: Axis) {
    match axis {
        Axis::Horizontal if a.0 == b.0 => canvas.vline(a.0, a.1, b.1, v),
        Axis::Horizontal => {
            canvas.vline(a.0, a.1, lane, v);
            canvas.hline(lane, a.0, b.0, h);
            canvas.vline(b.0, lane, b.1, v);
        }
        Axis::Vertical if a.1 == b.1 => canvas.hline(a.1, a.0, b.0, h),
        Axis::Vertical => {
            canvas.hline(a.1, a.0, lane, h);
            canvas.vline(lane, a.1, b.1, v);
            canvas.hline(b.1, lane, b.0, h);
        }
    }
    let start = if b.0 >= a.0 { b.0 + 1 - head.chars().count() } else { b.0 };
    canvas.text(b.1, start, head);
}
