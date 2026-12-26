//! Inkpad: a small software-rendered text editor for Wayland.
mod buffer;
mod theme;
mod view;

use buffer::Buffer;
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::text::{Paragraph as _, Text};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::{button, canvas, column, container, operation, pick_list, row, space, text, text_input};
use iced::{clipboard, window, Element, Font, Length, Point, Size, Subscription, Task};
use std::path::{Path, PathBuf};
use theme::{Skin, SKINS};

const FONT_SIZE: f32 = 15.0;

/// An action that would discard the current document.
#[derive(Debug, Clone, Copy)]
enum Pending {
    New,
    Open,
    Quit,
}

#[derive(Debug, Clone, Copy)]
enum Prompt {
    Open,
    SaveAs(Option<Pending>),
    Unsaved(Pending),
}

#[derive(Debug, Clone)]
enum Msg {
    Event(keyboard::Event, bool),
    Click(Point),
    Drag(Point),
    Scroll(f32, f32),
    Resized(Size),
    Do(Command),
    Paste(Option<String>),
    PathInput(String),
    FindInput(String),
    Skin(Skin),
}

#[derive(Debug, Clone, Copy)]
enum Command {
    New, Open, Save, SaveAs, Undo, Redo, Wrap, Find,
    Next, Previous, CloseFind, Submit, Discard, Cancel, Quit,
}

struct App {
    buf: Buffer,
    path: Option<PathBuf>,
    skin: Skin,
    wrap: bool,
    size: f32,
    cell: f32,
    area: Size,
    top: (usize, usize),
    left: usize,
    goal: Option<usize>,
    wheel: (f32, f32),
    mods: Modifiers,
    prompt: Option<Prompt>,
    input: String,
    overwrite: Option<PathBuf>,
    finding: bool,
    needle: String,
    notice: String,
}

fn cell_width(size: f32) -> f32 {
    let sample = Paragraph::with_text(Text {
        content: "MMMMMMMMMMMMMMMMMMMM",
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: Default::default(),
        font: Font::MONOSPACE,
        align_x: Default::default(),
        align_y: iced::alignment::Vertical::Top,
        shaping: iced::widget::text::Shaping::Basic,
        wrapping: iced::widget::text::Wrapping::None,
    });
    sample.min_bounds().width / 20.0
}

fn expand(input: &str) -> PathBuf {
    match (input.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => PathBuf::from(input),
    }
}

/// Write through a temporary file so a failed save never truncates the original.
fn write_atomic(path: &Path, data: &str) -> std::io::Result<()> {
    use std::io::Write;
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut tmp = target.clone().into_os_string();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let result = (|| {
        if let Ok(meta) = std::fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(data.as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            buf: Buffer::default(),
            path: None,
            skin: SKINS[0],
            wrap: false,
            size: FONT_SIZE,
            cell: cell_width(FONT_SIZE),
            area: Size::new(800.0, 500.0),
            top: (0, 0),
            left: 0,
            goal: None,
            wheel: (0.0, 0.0),
            mods: Modifiers::default(),
            prompt: None,
            input: String::new(),
            overwrite: None,
            finding: false,
            needle: String::new(),
            notice: String::new(),
        };
        if let Some(arg) = std::env::args_os().nth(1) {
            let path = PathBuf::from(arg);
            if path.exists() {
                app.load(path);
            } else {
                app.path = Some(path);
            }
        }
        app
    }

    fn title(&self) -> String {
        let name = self.path.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        let mark = if self.buf.modified() { "• " } else { "" };
        format!("{mark}{} - Inkpad", name.as_deref().unwrap_or("Untitled"))
    }

    fn set_document(&mut self, buf: Buffer, path: Option<PathBuf>) {
        (self.buf, self.path) = (buf, path);
        (self.top, self.left, self.goal) = ((0, 0), 0, None);
    }

    fn load(&mut self, path: PathBuf) -> bool {
        // Refuse devices and pipes, which could block or never end.
        let result = match std::fs::metadata(&path) {
            Ok(m) if !m.is_file() => Err("not a regular file".into()),
            _ => std::fs::read_to_string(&path).map_err(|e| e.to_string()),
        };
        match result {
            Ok(s) => {
                self.set_document(Buffer::from_text(&s), Some(path));
                self.notice.clear();
                true
            }
            Err(e) => {
                self.notice = format!("Could not open: {e}");
                false
            }
        }
    }

    fn save(&mut self, path: PathBuf) -> bool {
        match write_atomic(&path, &self.buf.to_text()) {
            Ok(()) => {
                self.buf.mark_saved();
                self.notice = format!("Saved {}", path.display());
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.notice = format!("Could not save: {e}");
                false
            }
        }
    }

    fn ask_path(&mut self, prompt: Prompt) -> Task<Msg> {
        self.input = match (&self.path, prompt) {
            (Some(p), Prompt::SaveAs(_)) => p.display().to_string(),
            _ => std::env::current_dir().map_or_else(|_| String::new(), |d| format!("{}/", d.display())),
        };
        self.prompt = Some(prompt);
        self.overwrite = None;
        self.notice.clear();
        Task::batch([operation::focus("path"), operation::move_cursor_to_end("path")])
    }

    fn guard(&mut self, next: Pending) -> Task<Msg> {
        if self.buf.modified() {
            self.prompt = Some(Prompt::Unsaved(next));
            Task::none()
        } else {
            self.proceed(next)
        }
    }

    fn proceed(&mut self, next: Pending) -> Task<Msg> {
        self.prompt = None;
        match next {
            Pending::New => self.set_document(Buffer::default(), None),
            Pending::Open => return self.ask_path(Prompt::Open),
            Pending::Quit => return iced::exit(),
        }
        Task::none()
    }

    fn submit(&mut self) -> Task<Msg> {
        match self.prompt {
            Some(Prompt::Open) => {
                if self.load(expand(&self.input)) {
                    self.prompt = None;
                }
            }
            Some(Prompt::SaveAs(next)) => {
                let path = expand(&self.input);
                if path.exists() && self.path.as_ref() != Some(&path) && self.overwrite.as_ref() != Some(&path) {
                    self.notice = "File exists. Press Enter again to overwrite.".into();
                    self.overwrite = Some(path);
                } else if self.save(path) {
                    self.prompt = None;
                    if let Some(next) = next {
                        return self.proceed(next);
                    }
                }
            }
            // "Save" button of the unsaved-changes bar.
            Some(Prompt::Unsaved(next)) => match self.path.clone() {
                Some(path) => {
                    if self.save(path) {
                        return self.proceed(next);
                    }
                }
                None => return self.ask_path(Prompt::SaveAs(Some(next))),
            },
            None => {}
        }
        Task::none()
    }

    fn command(&mut self, command: Command) -> Task<Msg> {
        match command {
            Command::Cancel => self.prompt = None,
            Command::Submit => return self.submit(),
            Command::Discard => {
                if let Some(Prompt::Unsaved(next)) = self.prompt {
                    return self.proceed(next);
                }
            }
            Command::Quit => return self.guard(Pending::Quit),
            _ if self.prompt.is_some() => {}
            Command::New => return self.guard(Pending::New),
            Command::Open => return self.guard(Pending::Open),
            Command::Save => match self.path.clone() {
                Some(path) => {
                    self.save(path);
                }
                None => return self.ask_path(Prompt::SaveAs(None)),
            },
            Command::SaveAs => return self.ask_path(Prompt::SaveAs(None)),
            Command::Undo => self.edit(Buffer::undo),
            Command::Redo => self.edit(Buffer::redo),
            Command::Wrap => {
                self.wrap = !self.wrap;
                self.reveal();
            }
            Command::Find => {
                self.finding = true;
                return Task::batch([operation::focus("find"), operation::select_all("find")]);
            }
            Command::CloseFind => self.finding = false,
            Command::Next | Command::Previous => {
                let found = self.buf.find(&self.needle, matches!(command, Command::Next));
                self.notice = if found { String::new() } else { "No match".into() };
                self.reveal();
            }
        }
        Task::none()
    }

    fn edit(&mut self, f: impl FnOnce(&mut Buffer)) {
        f(&mut self.buf);
        self.goal = None;
        self.notice.clear();
        self.reveal();
    }

    fn zoom(&mut self, size: f32) {
        self.size = size.clamp(9.0, 40.0);
        self.cell = cell_width(self.size);
        self.reveal();
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Event(keyboard::Event::ModifiersChanged(m), _) => self.mods = m,
            Msg::Event(keyboard::Event::KeyPressed { key, modifiers, text, .. }, captured) => {
                self.mods = modifiers;
                return self.key(key, text.as_deref(), captured);
            }
            Msg::Event(..) => {}
            Msg::Click(p) | Msg::Drag(p) if self.prompt.is_none() => {
                self.buf.cursor = self.hit(p);
                if matches!(msg, Msg::Click(_)) && !self.mods.shift() {
                    self.buf.anchor = self.buf.cursor;
                }
                self.goal = None;
                self.reveal();
            }
            Msg::Click(_) | Msg::Drag(_) => {}
            Msg::Scroll(x, y) => {
                // Accumulate fractions for smooth touchpads.
                let (x, y) = (self.wheel.0 + x, self.wheel.1 + y);
                self.wheel = (x.fract(), y.fract());
                self.scroll(y as isize, x as isize);
            }
            Msg::Resized(size) => {
                self.area = size;
                self.clamp();
            }
            Msg::Do(command) => return self.command(command),
            Msg::Paste(Some(s)) if self.prompt.is_none() => {
                let s = s.replace("\r\n", "\n");
                self.edit(|b| b.insert(&s));
            }
            Msg::Paste(_) => {}
            Msg::PathInput(s) => self.input = s,
            Msg::FindInput(s) => self.needle = s,
            Msg::Skin(skin) => self.skin = skin,
        }
        Task::none()
    }

    fn key(&mut self, key: Key, typed: Option<&str>, captured: bool) -> Task<Msg> {
        let ctrl = self.mods.control() && !self.mods.alt();
        let shift = self.mods.shift();
        if key == Key::Named(Named::Escape) {
            if self.prompt.take().is_none() {
                self.finding = false;
            }
            return Task::none();
        }
        if self.prompt.is_some() {
            return Task::none();
        }
        // Shortcuts that work even while the find box has focus.
        if let (true, Key::Character(c)) = (ctrl, &key) {
            match c.to_lowercase().as_str() {
                "n" => return self.command(Command::New),
                "o" => return self.command(Command::Open),
                "s" => return self.command(if shift { Command::SaveAs } else { Command::Save }),
                "f" => return self.command(Command::Find),
                "+" | "=" => self.zoom(self.size + 1.0),
                "-" => self.zoom(self.size - 1.0),
                "0" => self.zoom(FONT_SIZE),
                _ => {}
            }
        }
        if key == Key::Named(Named::F3) {
            return self.command(if shift { Command::Previous } else { Command::Next });
        }
        if captured {
            return Task::none();
        }
        if let (true, Key::Character(c)) = (ctrl, &key) {
            match c.to_lowercase().as_str() {
                "a" => (self.buf.anchor, self.buf.cursor) = (0, self.buf.rope.len_chars()),
                "c" | "x" => {
                    let s = self.buf.selected();
                    if !s.is_empty() {
                        if c.eq_ignore_ascii_case("x") {
                            self.edit(|b| b.insert(""));
                        }
                        return clipboard::write(s);
                    }
                }
                "v" => return clipboard::read().map(Msg::Paste),
                "z" => return self.command(if shift { Command::Redo } else { Command::Undo }),
                "y" => return self.command(Command::Redo),
                _ => {}
            }
            return Task::none();
        }
        let Key::Named(named) = key else {
            self.type_text(typed);
            return Task::none();
        };

        let len = self.buf.rope.len_chars();
        let cur = self.buf.cursor;
        let line = self.buf.rope.char_to_line(cur);
        let start = self.buf.rope.line_to_char(line);
        let end = if line + 1 < self.buf.rope.len_lines() { self.buf.rope.line_to_char(line + 1) - 1 } else { len };
        let (a, b) = self.buf.selection();
        match named {
            Named::Enter => self.edit(|b| b.insert("\n")),
            Named::Tab => self.edit(|b| b.insert("\t")),
            Named::Space => self.type_text(Some(" ")),
            Named::Backspace if a == b => self.edit(|buf| buf.replace(a.saturating_sub(1), a, "")),
            Named::Delete if a == b => self.edit(|buf| buf.replace(a, (a + 1).min(len), "")),
            Named::Backspace | Named::Delete => self.edit(|b| b.insert("")),
            Named::ArrowLeft | Named::ArrowRight | Named::Home | Named::End => {
                self.buf.cursor = match named {
                    Named::ArrowLeft if a < b && !shift => a,
                    Named::ArrowRight if a < b && !shift => b,
                    Named::ArrowLeft if ctrl => self.word(cur, false),
                    Named::ArrowRight if ctrl => self.word(cur, true),
                    Named::ArrowLeft => cur.saturating_sub(1),
                    Named::ArrowRight => (cur + 1).min(len),
                    Named::Home if ctrl => 0,
                    Named::End if ctrl => len,
                    Named::Home => start,
                    _ => end,
                };
                self.goal = None;
                self.moved(shift);
            }
            Named::ArrowUp | Named::ArrowDown | Named::PageUp | Named::PageDown => {
                let page = self.page() as isize;
                self.move_rows(match named {
                    Named::ArrowUp => -1,
                    Named::ArrowDown => 1,
                    Named::PageUp => -page,
                    _ => page,
                });
                self.moved(shift);
            }
            _ => {}
        }
        Task::none()
    }

    fn type_text(&mut self, typed: Option<&str>) {
        if self.mods.control() || self.mods.logo() {
            return;
        }
        if let Some(s) = typed.filter(|s| !s.chars().any(char::is_control)) {
            self.edit(|b| b.insert(s));
        }
    }

    fn moved(&mut self, extend: bool) {
        if !extend {
            self.buf.anchor = self.buf.cursor;
        }
        self.reveal();
    }

    fn word(&self, mut i: usize, forward: bool) -> usize {
        let rope = &self.buf.rope;
        let mut seen = false;
        loop {
            if (forward && i == rope.len_chars()) || (!forward && i == 0) {
                return i;
            }
            let c = rope.char(if forward { i } else { i - 1 });
            let word = c.is_alphanumeric() || c == '_';
            if seen && !word {
                return i;
            }
            seen |= word;
            i = if forward { i + 1 } else { i - 1 };
        }
    }

    fn view(&self) -> Element<'_, Msg> {
        let skin = self.skin;
        let btn = move |label: &'static str, command: Command| {
            button(text(label).size(13))
                .padding([4, 10])
                .on_press(Msg::Do(command))
                .style(move |_, status| button::Style {
                    background: Some(match status {
                        button::Status::Hovered => skin.sel,
                        button::Status::Pressed => skin.line,
                        _ => skin.panel,
                    }.into()),
                    text_color: skin.text,
                    border: iced::border::rounded(4),
                    ..Default::default()
                })
        };
        let bar = move |content: Element<'static, Msg>| {
            container(content).padding([4, 8]).width(Length::Fill).style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                ..Default::default()
            })
        };
        let toolbar = row![
            btn("New", Command::New),
            btn("Open", Command::Open),
            btn("Save", Command::Save),
            btn("Save As", Command::SaveAs),
            btn("Undo", Command::Undo),
            btn("Redo", Command::Redo),
            btn(if self.wrap { "Wrap: On" } else { "Wrap: Off" }, Command::Wrap),
            space::horizontal(),
            pick_list(&SKINS[..], Some(skin), Msg::Skin).text_size(13).padding([4, 8]),
        ]
        .spacing(2);
        let mut page = column![bar(toolbar.into())];

        if let Some(prompt) = self.prompt {
            let body: Element<'_, Msg> = match prompt {
                Prompt::Unsaved(_) => row![
                    text("Save changes to this document?").size(14),
                    space::horizontal(),
                    btn("Save", Command::Submit),
                    btn("Discard", Command::Discard),
                    btn("Cancel", Command::Cancel),
                ]
                .spacing(6)
                .into(),
                _ => row![
                    text(if matches!(prompt, Prompt::Open) { "Open file:" } else { "Save as:" }).size(14),
                    text_input("/path/to/file", &self.input)
                        .id("path")
                        .on_input(Msg::PathInput)
                        .on_submit(Msg::Do(Command::Submit))
                        .size(14),
                    btn("OK", Command::Submit),
                    btn("Cancel", Command::Cancel),
                ]
                .spacing(6)
                .into(),
            };
            page = page.push(container(body).padding(8).width(Length::Fill));
        }

        page = page.push(canvas(view::Surface(self)).width(Length::Fill).height(Length::Fill));

        if self.finding {
            let find = row![
                text_input("Find", &self.needle)
                    .id("find")
                    .on_input(Msg::FindInput)
                    .on_submit(Msg::Do(if self.mods.shift() { Command::Previous } else { Command::Next }))
                    .size(14),
                btn("Previous", Command::Previous),
                btn("Next", Command::Next),
                btn("Close", Command::CloseFind),
            ]
            .spacing(6);
            page = page.push(container(find).padding([4, 8]));
        }

        let rope = &self.buf.rope;
        let line = rope.char_to_line(self.buf.cursor);
        let col = self.buf.cursor - rope.line_to_char(line);
        let status = row![
            text(format!("Ln {}, Col {}", line + 1, col + 1)).size(12),
            text(format!("{} lines", rope.len_lines())).size(12),
            text(&self.notice).size(12),
            space::horizontal(),
            text(if self.buf.crlf { "CRLF" } else { "LF" }).size(12),
            text("UTF-8").size(12),
            text(if self.buf.modified() { "Modified" } else { "Saved" }).size(12),
        ]
        .spacing(18);
        page.push(container(status).padding([3, 10]).width(Length::Fill).style(move |_| container::Style {
            background: Some(skin.panel.into()),
            text_color: Some(skin.text),
            ..Default::default()
        }))
        .into()
    }

    fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            iced::event::listen_with(|event, status, _| match event {
                iced::Event::Keyboard(k) => Some(Msg::Event(k, status == iced::event::Status::Captured)),
                _ => None,
            }),
            window::close_requests().map(|_| Msg::Do(Command::Quit)),
        ])
    }
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(|app: &App| app.skin.iced())
        .subscription(App::subscription)
        .window(window::Settings {
            size: Size::new(900.0, 620.0),
            exit_on_close_request: false,
            platform_specific: window::settings::PlatformSpecific {
                application_id: "inkpad".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}
