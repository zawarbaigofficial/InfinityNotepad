//! The editor surface: layout, scrolling, and drawing of only the visible rows.
use crate::{App, Msg};
use iced::widget::canvas::{self, Action, Event, Frame, Text};
use iced::{alignment, keyboard, mouse, window, Color, Font, Pixels, Point, Rectangle, Size};

const TAB: usize = 4;
pub const PAD: f32 = 8.0;

fn advance(c: char, col: usize) -> usize {
    if c == '\t' { TAB - col % TAB } else { 1 }
}
fn cells(chars: &[char]) -> usize {
    chars.iter().fold(0, |col, &c| col + advance(c, col))
}

/// A logical line split into visual rows (one row when wrapping is off).
struct Line {
    chars: Vec<char>,
    starts: Vec<usize>,
}
impl Line {
    fn range(&self, row: usize) -> (usize, usize) {
        (self.starts[row], self.starts.get(row + 1).copied().unwrap_or(self.chars.len()))
    }
}

impl App {
    pub fn line_height(&self) -> f32 {
        (self.size * 1.45).round()
    }
    fn gutter(&self) -> f32 {
        let digits = self.buf.rope.len_lines().to_string().len().max(2);
        (digits + 2) as f32 * self.cell
    }
    fn cols(&self) -> usize {
        ((self.area.width - self.gutter() - PAD * 2.0) / self.cell).max(1.0) as usize
    }
    pub fn page(&self) -> usize {
        (self.area.height / self.line_height()).max(1.0) as usize
    }

    fn line(&self, l: usize) -> Line {
        let mut chars: Vec<char> = self.buf.rope.line(l).chars().collect();
        if chars.last() == Some(&'\n') {
            chars.pop();
        }
        let mut starts = vec![0];
        if self.wrap {
            let width = self.cols();
            let (mut col, mut space) = (0, 0);
            for (i, &c) in chars.iter().enumerate() {
                let start = starts[starts.len() - 1];
                if col + advance(c, col) > width && i > start {
                    // Break after the last space if there is one, otherwise mid-word.
                    let brk = if space > start { space } else { i };
                    starts.push(brk);
                    col = cells(&chars[brk..i]);
                }
                col += advance(c, col);
                if c.is_whitespace() {
                    space = i + 1;
                }
            }
        }
        Line { chars, starts }
    }

    /// (line, visual row, display column) of a char index.
    fn locate(&self, idx: usize) -> (usize, usize, usize) {
        let l = self.buf.rope.char_to_line(idx);
        let off = idx - self.buf.rope.line_to_char(l);
        let line = self.line(l);
        let row = line.starts.iter().rposition(|&s| s <= off).unwrap_or(0);
        (l, row, cells(&line.chars[line.starts[row]..off]))
    }

    /// Move `delta` visual rows from (line, row), clamped to the document.
    fn step(&self, (mut l, mut row): (usize, usize), delta: isize) -> (usize, usize) {
        let mut rows = self.line(l).starts.len();
        row = row.min(rows - 1);
        for _ in 0..delta.unsigned_abs() {
            if delta > 0 && row + 1 < rows {
                row += 1;
            } else if delta > 0 && l + 1 < self.buf.rope.len_lines() {
                (l, row) = (l + 1, 0);
                rows = self.line(l).starts.len();
            } else if delta < 0 && row > 0 {
                row -= 1;
            } else if delta < 0 && l > 0 {
                l -= 1;
                rows = self.line(l).starts.len();
                row = rows - 1;
            } else {
                break;
            }
        }
        (l, row)
    }

    fn index_at(&self, l: usize, row: usize, target: usize) -> usize {
        let line = self.line(l);
        let (s, mut e) = line.range(row);
        if row + 1 < line.starts.len() {
            e = e.saturating_sub(1).max(s);
        }
        let (mut col, mut i) = (0, s);
        while i < e && col + advance(line.chars[i], col) <= target {
            col += advance(line.chars[i], col);
            i += 1;
        }
        self.buf.rope.line_to_char(l) + i
    }

    pub fn hit(&self, p: Point) -> usize {
        let (l, row) = self.step(self.top, (p.y / self.line_height()).floor() as isize);
        let x = (p.x - self.gutter() - PAD) / self.cell;
        self.index_at(l, row, self.left + x.max(0.0).round() as usize)
    }

    pub fn move_rows(&mut self, delta: isize) {
        let (l, row, col) = self.locate(self.buf.cursor);
        let goal = *self.goal.get_or_insert(col);
        let (l, row) = self.step((l, row), delta);
        self.buf.cursor = self.index_at(l, row, goal);
    }

    pub fn scroll(&mut self, rows: isize, cols: isize) {
        self.top = self.step(self.top, rows);
        if !self.wrap {
            self.left = self.left.saturating_add_signed(cols);
        }
    }

    /// Keep the scroll position valid after edits, zoom, wrap or resize.
    pub fn clamp(&mut self) {
        self.top.0 = self.top.0.min(self.buf.rope.len_lines() - 1);
        self.top = self.step(self.top, 0);
        if self.wrap {
            self.left = 0;
        }
    }

    pub fn reveal(&mut self) {
        self.clamp();
        let (l, row, col) = self.locate(self.buf.cursor);
        let last = self.page() as isize - 1;
        if (l, row) < self.top {
            self.top = (l, row);
        } else if (l, row) > self.step(self.top, last) {
            self.top = self.step((l, row), -last);
        }
        if !self.wrap {
            let cols = self.cols();
            self.left = self.left.min(col).max((col + 1).saturating_sub(cols));
        }
    }
}

pub struct Surface<'a>(pub &'a App);

impl canvas::Program<Msg> for Surface<'_> {
    type State = bool; // dragging

    fn update(&self, drag: &mut bool, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Msg>> {
        let app = self.0;
        match event {
            Event::Window(window::Event::RedrawRequested(_)) if bounds.size() != app.area => {
                Some(Action::publish(Msg::Resized(bounds.size())))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                *drag = true;
                Some(Action::publish(Msg::Click(p)))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *drag = false;
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if *drag => {
                let p = cursor.position()?;
                Some(Action::publish(Msg::Drag(Point::new(p.x - bounds.x, p.y - bounds.y))))
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let (mut x, mut y) = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => (x * 3.0, y * 3.0),
                    mouse::ScrollDelta::Pixels { x, y } => (x / app.cell, y / app.line_height()),
                };
                if app.mods.contains(keyboard::Modifiers::SHIFT) {
                    (x, y) = (y, x);
                }
                Some(Action::publish(Msg::Scroll(-x, -y)).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, _: &bool, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(bounds) { mouse::Interaction::Text } else { mouse::Interaction::default() }
    }

    fn draw(&self, _: &bool, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let app = self.0;
        let skin = app.skin;
        let (lh, cw, gw) = (app.line_height(), app.cell, app.gutter());
        let x0 = gw + PAD;
        let cols = app.cols();
        let mut f = Frame::new(renderer, bounds.size());
        let rect = |f: &mut Frame, x: f32, y: f32, w: f32, h: f32, c: Color| {
            f.fill_rectangle(Point::new(x, y), Size::new(w, h), c);
        };
        let text = |f: &mut Frame, s: String, x: f32, y: f32, color: Color, right: bool| {
            let shaping = if s.is_ascii() { iced::widget::text::Shaping::Basic } else { iced::widget::text::Shaping::Advanced };
            f.fill_text(Text {
                content: s,
                position: Point::new(x, y + lh / 2.0),
                color,
                size: Pixels(app.size),
                line_height: Pixels(lh).into(),
                font: Font::MONOSPACE,
                align_x: if right { iced::widget::text::Alignment::Right } else { iced::widget::text::Alignment::Left },
                align_y: alignment::Vertical::Center,
                shaping,
                ..Text::default()
            });
        };
        rect(&mut f, 0.0, 0.0, bounds.width, bounds.height, skin.bg);
        rect(&mut f, 0.0, 0.0, gw, bounds.height, skin.panel);
        rect(&mut f, gw - 1.0, 0.0, 1.0, bounds.height, skin.dim);

        let (a, b) = app.buf.selection();
        let (cl, crow, ccol) = app.locate(app.buf.cursor);
        let (mut l, mut row) = app.top;
        let mut line = app.line(l);
        let mut y = 0.0;
        while y < bounds.height {
            let (s, e) = line.range(row);
            if l == cl {
                rect(&mut f, gw, y, bounds.width - gw, lh, skin.line);
            }
            let base = app.buf.rope.line_to_char(l);
            let last_row = row + 1 == line.starts.len();
            // Selection, including one extra cell for a selected newline.
            let from = a.saturating_sub(base).clamp(s, e);
            let to = b.saturating_sub(base).clamp(s, e);
            let newline = last_row && a <= base + e && b > base + e;
            if a < b && (from < to || newline) {
                let start = cells(&line.chars[s..from]).max(app.left);
                let end = (cells(&line.chars[s..to]) + usize::from(newline)).min(app.left + cols);
                if end > start {
                    rect(&mut f, x0 + (start - app.left) as f32 * cw, y, (end - start) as f32 * cw, lh, skin.sel);
                }
            }
            let mut shown = String::new();
            let mut col = 0;
            for &c in &line.chars[s..e] {
                let n = advance(c, col);
                for i in 0..n {
                    if col + i >= app.left && col + i < app.left + cols {
                        shown.push(if c == '\t' || c.is_control() { ' ' } else { c });
                    }
                }
                col += n;
                if col >= app.left + cols {
                    break;
                }
            }
            text(&mut f, shown, x0, y, skin.text, false);
            if row == 0 {
                let color = if l == cl { skin.accent } else { skin.dim };
                text(&mut f, (l + 1).to_string(), gw - cw, y, color, true);
            }
            if app.prompt.is_none() && (l, row) == (cl, crow) && ccol >= app.left && ccol <= app.left + cols {
                rect(&mut f, x0 + (ccol - app.left) as f32 * cw, y + 2.0, 2.0, lh - 4.0, skin.accent);
            }
            y += lh;
            if !last_row {
                row += 1;
            } else if l + 1 < app.buf.rope.len_lines() {
                (l, row) = (l + 1, 0);
                line = app.line(l);
            } else {
                break;
            }
        }
        vec![f.into_geometry()]
    }
}
