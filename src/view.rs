//! The editor surface: layout, scrolling, syntax drawing and the IME wrapper.
use crate::syntax::{self, Language, Token};
use crate::{App, Msg};
use iced::advanced::input_method::{self, InputMethod};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Layout, Shell, layout, overlay, renderer};
use iced::widget::canvas::{self, Action, Event, Frame, Text};
use iced::{alignment, keyboard, mouse, window, Color, Element, Font, Length, Pixels, Point, Rectangle, Size, Vector};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use unicode_width::UnicodeWidthChar;

pub const TAB: usize = 4;
pub const PAD: f32 = 12.0;
const MAX_HIGHLIGHT_LINE: usize = 200_000;

/// Display width of a char in terminal cells. Tabs are handled by `advance`.
pub fn char_width(c: char) -> usize {
    UnicodeWidthChar::width(c).unwrap_or(0)
}

/// Advance the column counter by one char, expanding tabs to the next stop.
pub fn advance(c: char, col: usize) -> usize {
    if c == '\t' { TAB - col % TAB } else { char_width(c) }
}

/// Display cells occupied by a slice of chars.
pub fn cells(chars: &[char]) -> usize {
    chars.iter().fold(0, |col, &c| col + advance(c, col))
}

/// A logical line split into visual rows (one row when wrapping is off).
pub struct Line {
    pub chars: Vec<char>,
    pub starts: Vec<usize>,
    /// Cumulative display-cell offset of each char (length = chars.len() + 1).
    pub widths: Vec<usize>,
}

impl Line {
    pub fn range(&self, row: usize) -> (usize, usize) {
        let row = row.min(self.starts.len() - 1);
        (self.starts[row], self.starts.get(row + 1).copied().unwrap_or(self.chars.len()))
    }
}

type LineGen = (u64, u64, bool, usize);

#[derive(Default)]
pub struct LineCache {
    generation: Option<LineGen>,
    map: HashMap<usize, Rc<Line>>,
}

pub struct SyntaxCache {
    doc: u64,
    revision: u64,
    lang: Language,
    enabled: bool,
    states: Vec<u8>,
    tokens: HashMap<usize, Rc<Vec<Token>>>,
}

impl Default for SyntaxCache {
    fn default() -> Self {
        Self {
            doc: u64::MAX,
            revision: u64::MAX,
            lang: Language::Plain,
            enabled: false,
            states: vec![0],
            tokens: HashMap::new(),
        }
    }
}

impl App {
    pub fn line_height(&self) -> f32 {
        (self.size * 1.45).round()
    }

    pub fn gutter(&self) -> f32 {
        if !self.show_line_numbers {
            return 0.0;
        }
        let digits = self.buf.rope.len_lines().to_string().len().max(3);
        (digits + 2) as f32 * self.cell
    }

    pub fn cols(&self) -> usize {
        ((self.area.width - self.gutter() - PAD * 2.0) / self.cell).max(1.0) as usize
    }

    pub fn page(&self) -> usize {
        (self.area.height / self.line_height()).max(1.0) as usize
    }

    fn line_text(&self, l: usize) -> String {
        let mut text = self.buf.rope.line(l).to_string();
        if text.ends_with('\n') {
            text.pop();
        }
        text
    }

    fn build_line(&self, l: usize) -> Line {
        let mut chars: Vec<char> = self.buf.rope.line(l).chars().collect();
        if chars.last() == Some(&'\n') {
            chars.pop();
        }
        let mut starts = vec![0usize];
        if self.wrap {
            let width = self.cols();
            let (mut col, mut space) = (0usize, 0usize);
            for (i, &c) in chars.iter().enumerate() {
                let start = *starts.last().unwrap();
                let w = advance(c, col);
                if col + w > width && i > start {
                    // Break after the last space if there is one, otherwise mid-word.
                    let brk = if space > start { space } else { i };
                    starts.push(brk);
                    col = chars[brk..i].iter().fold(0, |acc, &ch| acc + advance(ch, acc));
                }
                col += advance(c, col);
                if c.is_whitespace() {
                    space = i + 1;
                }
            }
        }
        let mut widths = Vec::with_capacity(chars.len() + 1);
        widths.push(0);
        for (i, &c) in chars.iter().enumerate() {
            widths.push(widths[i] + advance(c, widths[i]));
        }
        Line { chars, starts, widths }
    }

    /// Cached visual layout of a logical line for the current document state.
    pub fn line(&self, l: usize) -> Rc<Line> {
        let l = l.min(self.buf.rope.len_lines().saturating_sub(1));
        let generation: LineGen = (self.doc_id, self.buf.revision(), self.wrap, self.cols());
        {
            let mut cache = self.lines.borrow_mut();
            if cache.generation != Some(generation) {
                cache.map.clear();
                cache.generation = Some(generation);
            }
            if let Some(line) = cache.map.get(&l) {
                return line.clone();
            }
        }
        let line = Rc::new(self.build_line(l));
        let mut cache = self.lines.borrow_mut();
        cache.map.insert(l, line.clone());
        line
    }

    /// Cached syntax tokens (char ranges) for a logical line.
    pub fn tokens_for_line(&self, l: usize) -> Rc<Vec<Token>> {
        let lang = self.language();
        let enabled = self.syntax && lang != Language::Plain;
        let revision = self.buf.revision();
        let mut cache = self.syn.borrow_mut();
        let reset = cache.doc != self.doc_id || cache.lang != lang || cache.enabled != enabled;
        if reset {
            cache.doc = self.doc_id;
            cache.lang = lang;
            cache.enabled = enabled;
            cache.revision = revision;
            cache.states.clear();
            cache.states.push(0);
            cache.tokens.clear();
        } else if cache.revision != revision {
            let from = self.buf.changed_line.min(cache.states.len().saturating_sub(1));
            cache.states.truncate(from + 1);
            cache.tokens.retain(|&k, _| k < from);
            cache.revision = revision;
        }
        if !enabled {
            return Rc::new(Vec::new());
        }
        if let Some(tokens) = cache.tokens.get(&l) {
            return tokens.clone();
        }
        let total = self.buf.rope.len_lines();
        while cache.states.len() <= l {
            let i = cache.states.len() - 1;
            let state = *cache.states.last().unwrap();
            let out = if i >= total || self.buf.rope.line(i).len_chars() > MAX_HIGHLIGHT_LINE {
                0
            } else {
                syntax::highlight_line(lang, state, &self.line_text(i)).0
            };
            cache.states.push(out);
        }
        if self.buf.rope.line(l).len_chars() > MAX_HIGHLIGHT_LINE {
            // Like most code editors, skip tokenising gigantic single lines to keep typing fast.
            return Rc::new(Vec::new());
        }
        let state = cache.states[l];
        let (_, tokens) = syntax::highlight_line(lang, state, &self.line_text(l));
        let tokens = Rc::new(tokens);
        cache.tokens.insert(l, tokens.clone());
        tokens
    }

    /// (line, visual row, display column) of a char index.
    fn locate(&self, idx: usize) -> (usize, usize, usize) {
        let l = self.buf.rope.char_to_line(idx);
        let off = idx - self.buf.rope.line_to_char(l);
        let line = self.line(l);
        let row = line.starts.iter().rposition(|&s| s <= off).unwrap_or(0);
        (l, row, line.widths[off] - line.widths[line.starts[row]])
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
        let (mut col, mut i) = (0usize, s);
        while i < e {
            let w = advance(line.chars[i], col);
            if w > 0 && col + w > target {
                break;
            }
            col += w;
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

    /// Caret rectangle relative to the editor canvas, used for the IME cursor area.
    pub fn caret_rect(&self) -> Rectangle {
        let (cl, crow, ccol) = self.locate(self.buf.cursor);
        let preedit_cells = cells(&self.preedit.chars().collect::<Vec<_>>());
        let mut pos = self.top;
        let mut y = 0.0;
        for _ in 0..self.page() + 2 {
            if pos == (cl, crow) {
                break;
            }
            let next = self.step(pos, 1);
            if next == pos {
                break;
            }
            pos = next;
            y += self.line_height();
        }
        let col = ccol + preedit_cells;
        let x = (self.gutter() + PAD + (col as f32 - self.left as f32) * self.cell).max(self.gutter());
        Rectangle::new(Point::new(x, y.min(self.area.height)), Size::new(2.0, self.line_height()))
    }
}

pub struct Surface<'a>(pub &'a App);

pub struct SurfaceState {
    dragging: bool,
}

impl Default for SurfaceState {
    fn default() -> Self {
        Self { dragging: false }
    }
}

impl canvas::Program<Msg> for Surface<'_> {
    type State = SurfaceState;

    fn update(&self, state: &mut SurfaceState, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Msg>> {
        let app = self.0;
        match event {
            Event::Window(window::Event::RedrawRequested(_)) if bounds.size() != app.area => {
                Some(Action::publish(Msg::Resized(bounds.size())))
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                state.dragging = true;
                Some(Action::publish(Msg::Click(p)))
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let p = cursor.position_in(bounds)?;
                state.dragging = false;
                Some(Action::publish(Msg::ContextMenu(
                    p,
                    cursor.position().unwrap_or(p),
                )))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                let p = cursor.position()?;
                Some(Action::publish(Msg::Drag(Point::new(p.x - bounds.x, p.y - bounds.y))))
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let (mut x, mut y) = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => (x * 3.0, y * 3.0),
                    mouse::ScrollDelta::Pixels { x, y } => (x / app.cell, y / app.line_height()),
                };
                if app.mods.control() {
                    if y != 0.0 {
                        return Some(Action::publish(Msg::ZoomBy(y)).and_capture());
                    }
                    return None;
                }
                if app.mods.contains(keyboard::Modifiers::SHIFT) {
                    (x, y) = (y, x);
                }
                Some(Action::publish(Msg::Scroll(-x, -y)).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, _: &SurfaceState, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if cursor.is_over(bounds) { mouse::Interaction::Text } else { mouse::Interaction::default() }
    }

    fn draw(&self, _: &SurfaceState, renderer: &iced::Renderer, _: &iced::Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let app = self.0;
        let skin = app.skin;
        let (lh, cw) = (app.line_height(), app.cell);
        let gw = app.gutter();
        let x0 = gw + PAD;
        let cols = app.cols();
        let mut f = Frame::new(renderer, bounds.size());

        fill(&mut f, 0.0, 0.0, bounds.width, bounds.height, skin.bg);
        if gw > 0.0 {
            fill(&mut f, 0.0, 0.0, gw, bounds.height, skin.gutter_bg);
            fill(&mut f, gw - 1.0, 0.0, 1.0, bounds.height, skin.border);
        }

        let (a, b) = app.buf.selection();
        let (cl, crow, ccol) = app.locate(app.buf.cursor);
        let (mut l, mut row) = app.top;
        let mut line = app.line(l);
        let mut y = 0.0;
        let caret_visible = app.editor_focused();

        while y < bounds.height {
            let (s, e) = line.range(row);
            if l == cl {
                fill(&mut f, gw, y, bounds.width - gw, lh, skin.line);
            }
            let base = app.buf.rope.line_to_char(l);
            let last_row = row + 1 == line.starts.len();
            // Selection, including one extra cell for a selected newline.
            let from = a.saturating_sub(base).clamp(s, e);
            let to = b.saturating_sub(base).clamp(s, e);
            let newline = last_row && a <= base + e && b > base + e;
            if a < b && (from < to || newline) {
                let start = (line.widths[from] - line.widths[s]).max(app.left);
                let end = (line.widths[to] - line.widths[s] + usize::from(newline)).min(app.left + cols);
                if end > start {
                    fill(&mut f, x0 + (start - app.left) as f32 * cw, y, (end - start) as f32 * cw, lh, skin.sel);
                }
            }

            // Draw the visible part of the row in coloured runs.
            let tokens = app.tokens_for_line(l);
            let mut ti = 0usize;
            while ti < tokens.len() && tokens[ti].end <= s {
                ti += 1;
            }
            let mut col = 0usize;
            let mut run_start: Option<usize> = None;
            let mut run_end = 0usize;
            let mut run_color = skin.text;
            let mut last_color = skin.text;
            let mut run = String::new();
            for idx in s..e {
                let c = line.chars[idx];
                let w = advance(c, col);
                let visible = col < app.left + cols && col + w.max(1) > app.left;
                if visible {
                    while ti < tokens.len() && tokens[ti].end <= idx {
                        ti += 1;
                    }
                    let color = if w == 0 {
                        // Combining marks and joiners keep the colour of their base glyph.
                        last_color
                    } else if ti < tokens.len() && tokens[ti].start <= idx && idx < tokens[ti].end {
                        skin.token(tokens[ti].kind)
                    } else {
                        skin.text
                    };
                    last_color = color;
                    if let Some(start_col) = run_start {
                        if run_end != col || color != run_color {
                            draw_text(&mut f, &run, x0 + (start_col as f32 - app.left as f32) * cw, y, run_color, app.size, lh, false);
                            run.clear();
                            run_start = None;
                        }
                    }
                    if run_start.is_none() {
                        run_start = Some(col);
                        run_color = color;
                    }
                    if c == '\t' || c.is_control() {
                        for _ in 0..w {
                            run.push(' ');
                        }
                    } else {
                        run.push(c);
                    }
                    run_end = col + w;
                }
                col += w;
                if col >= app.left + cols {
                    break;
                }
            }
            if let Some(start_col) = run_start {
                if !run.is_empty() {
                    draw_text(&mut f, &run, x0 + (start_col as f32 - app.left as f32) * cw, y, run_color, app.size, lh, false);
                }
            }

            if gw > 0.0 && row == 0 {
                let color = if l == cl { skin.gutter_active } else { skin.gutter_text };
                draw_text(&mut f, &(l + 1).to_string(), gw - cw, y, color, app.size, lh, true);
            }

            if caret_visible && (l, row) == (cl, crow) {
                let mut caret_col = ccol;
                if !app.preedit.is_empty() {
                    let pre: Vec<char> = app.preedit.chars().map(|ch| if ch.is_control() { ' ' } else { ch }).collect();
                    let pre_cells = cells(&pre);
                    let px = x0 + (ccol as f32 - app.left as f32) * cw;
                    draw_text(&mut f, &app.preedit, px, y, skin.accent, app.size, lh, false);
                    fill(&mut f, px, y + lh - 4.0, pre_cells as f32 * cw, 2.0, skin.accent);
                    caret_col += pre_cells;
                }
                if caret_col >= app.left && caret_col <= app.left + cols {
                    fill(&mut f, x0 + (caret_col as f32 - app.left as f32) * cw, y + 2.0, 2.0, lh - 4.0, skin.accent);
                }
            }

            y += lh;
            if !last_row {
                row += 1;
            } else if l + 1 < app.buf.rope.len_lines() {
                l += 1;
                row = 0;
                line = app.line(l);
            } else {
                break;
            }
        }
        vec![f.into_geometry()]
    }
}

fn fill(f: &mut Frame, x: f32, y: f32, w: f32, h: f32, color: Color) {
    f.fill_rectangle(Point::new(x, y), Size::new(w, h), color);
}

fn draw_text(f: &mut Frame, content: &str, x: f32, y: f32, color: Color, size: f32, lh: f32, right: bool) {
    let shaping = if content.is_ascii() {
        iced::widget::text::Shaping::Basic
    } else {
        iced::widget::text::Shaping::Advanced
    };
    f.fill_text(Text {
        content: content.to_string(),
        position: Point::new(x, y + lh / 2.0),
        color,
        size: Pixels(size),
        line_height: Pixels(lh).into(),
        font: Font::MONOSPACE,
        align_x: if right { iced::widget::text::Alignment::Right } else { iced::widget::text::Alignment::Left },
        align_y: alignment::Vertical::Center,
        shaping,
        ..Text::default()
    });
}

/// Wraps the canvas so the editor can request an input method (IME) cursor
/// area from the Wayland compositor. `Canvas` alone cannot issue that request.
pub struct ImeSurface<'a> {
    pub app: &'a App,
    pub canvas: canvas::Canvas<Surface<'a>, Msg>,
}

impl<'a> Widget<Msg, iced::Theme, iced::Renderer> for ImeSurface<'a> {
    fn size(&self) -> Size<Length> {
        self.canvas.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) -> layout::Node {
        self.canvas.layout(tree, renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.canvas.draw(tree, renderer, theme, style, layout, cursor, viewport)
    }

    fn tag(&self) -> tree::Tag {
        self.canvas.tag()
    }

    fn state(&self) -> tree::State {
        self.canvas.state()
    }

    fn children(&self) -> Vec<Tree> {
        self.canvas.children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.canvas.diff(tree)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        self.canvas.operate(tree, layout, renderer, operation)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Msg>,
        viewport: &Rectangle,
    ) {
        self.canvas.update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
        if self.app.editor_focused() {
            let bounds = layout.bounds();
            let caret = self.app.caret_rect();
            let cursor = Rectangle::new(Point::new(bounds.x + caret.x, bounds.y + caret.y), Size::new(caret.width.max(2.0), caret.height));
            shell.request_input_method(&InputMethod::<String>::Enabled {
                cursor,
                purpose: input_method::Purpose::Normal,
                preedit: None,
            });
        } else {
            shell.request_input_method(&InputMethod::<String>::Disabled);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.canvas.mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Msg, iced::Theme, iced::Renderer>> {
        self.canvas.overlay(tree, layout, renderer, viewport, translation)
    }
}

impl<'a> From<ImeSurface<'a>> for Element<'a, Msg> {
    fn from(surface: ImeSurface<'a>) -> Self {
        Element::new(surface)
    }
}

// Keep RefCell in scope for App's cache fields referenced through helper types.
#[allow(dead_code)]
fn _assert_cache_cell(_: &RefCell<LineCache>) {}
