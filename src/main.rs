//! InfinityNotepad: a modern software-rendered text and code editor for Wayland.
#![allow(private_interfaces)]
mod buffer;
mod syntax;
mod theme;
mod view;

use buffer::{Buffer, Encoding};
use syntax::Language;
use theme::{Skin, SKINS};
use view::{LineCache, SyntaxCache};
use iced::advanced::graphics::text::Paragraph;
use iced::advanced::input_method;
use iced::advanced::text::{Paragraph as _, Text};
use iced::keyboard::{self, Modifiers, key::Named, Key};
use iced::widget::{
    button, canvas, column, container, mouse_area, opaque, operation, pick_list, row, space, stack,
    text, text_input,
};
use iced::{alignment, clipboard, window, Color, Element, Font, Length, Padding, Point, Size, Subscription, Task, Theme};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const FONT_SIZE: f32 = 15.0;
const APP_NAME: &str = "InfinityNotepad";
const MENU_WIDTH: f32 = 64.0;
const MENU_TOP: f32 = 34.0;

/// An action that would discard the current document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    New,
    Open,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prompt {
    Open,
    SaveAs(Option<Pending>),
    Unsaved(Pending),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Panel {
    None,
    Find,
    Replace,
    Goto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    File,
    Edit,
    Format,
    View,
    Help,
}

impl Menu {
    fn index(self) -> usize {
        match self {
            Menu::File => 0,
            Menu::Edit => 1,
            Menu::Format => 2,
            Menu::View => 3,
            Menu::Help => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    About,
    Shortcuts,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Pick {
    Skin(Skin),
    Dialog(Dialog),
}

#[derive(Debug, Clone)]
enum Msg {
    Event(keyboard::Event, bool),
    Ime(input_method::Event),
    Click(Point),
    Drag(Point),
    /// Right-click on the editor: (surface-relative, absolute) points.
    ContextMenu(Point, Point),
    ContextClose,
    Scroll(f32, f32),
    ZoomBy(f32),
    Resized(Size),
    Do(Command),
    Pick(Pick),
    MenuToggle(Menu),
    MenuClose,
    DialogClose,
    Paste(Option<String>),
    PathInput(String),
    OpenPicked(Option<PathBuf>),
    SavePicked(Option<PathBuf>, Option<Pending>),
    FindInput(String),
    ReplaceInput(String),
    GotoInput(String),
    Skin(Skin),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    New,
    NewWindow,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Delete,
    SelectAll,
    TimeDate,
    Find,
    FindNext,
    FindPrevious,
    Replace,
    ReplaceAll,
    ReplaceOne,
    ToggleMatchCase,
    Goto,
    GotoLine,
    ClosePanel,
    ToggleWrap,
    ToggleSyntax,
    ToggleLineNumbers,
    ToggleAutoIndent,
    LineEnding(bool),
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Submit,
    Discard,
    Cancel,
    Quit,
}

struct Entry {
    label: String,
    hint: &'static str,
    action: Option<Msg>,
    checked: bool,
}

enum MenuRow {
    Item(Entry),
    Separator,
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
    notice: String,
    menu: Option<Menu>,
    /// Open right-click context menu, at this absolute window point.
    context: Option<Point>,
    panel: Panel,
    needle: String,
    replace: String,
    goto: String,
    match_case: bool,
    show_line_numbers: bool,
    syntax: bool,
    auto_indent: bool,
    preedit: String,
    dialog: Option<Dialog>,
    doc_id: u64,
    lang_override: Option<Language>,
    lines: RefCell<LineCache>,
    syn: RefCell<SyntaxCache>,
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

/// Write through a temporary file so a failed save never truncates the original.
fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let mut tmp = target.clone().into_os_string();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let result = (|| {
        if let Ok(meta) = std::fs::metadata(&target) {
            file.set_permissions(meta.permissions())?;
        }
        file.write_all(data)?;
        file.sync_all()?;
        std::fs::rename(&tmp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn local_datetime() -> String {
    // SAFETY: localtime_r writes into the zeroed `tm` and only reads `now`.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min
        )
    }
}

fn unfocus() -> Task<Msg> {
    iced::advanced::widget::operate(iced::advanced::widget::operation::focusable::unfocus())
}

/// Copy via wl-copy (persists after exit) plus iced's own clipboard.
fn clipboard_write(text: String) -> Task<Msg> {
    let payload = text.clone();
    std::thread::spawn(move || {
        use std::io::Write;
        if let Ok(mut child) = std::process::Command::new("wl-copy")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(payload.as_bytes());
            }
            let _ = child.wait();
        }
    });
    clipboard::write(text)
}

/// Fallback paste source when iced returns nothing (e.g. selection owned by
/// wl-copy / clipboard manager). Local and fast; bounded by process exit.
fn wl_paste_read() -> Option<String> {
    let out = std::process::Command::new("wl-paste")
        .arg("--no-newline")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (!text.is_empty()).then_some(text)
}

fn expand(input: &str) -> PathBuf {
    let input = input.trim();
    match (input.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => PathBuf::from(input),
    }
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            buf: Buffer::default(),
            path: None,
            skin: crate::theme::initial_skin_from_env(),
            wrap: false,
            size: FONT_SIZE,
            cell: cell_width(FONT_SIZE),
            area: Size::new(1000.0, 640.0),
            top: (0, 0),
            left: 0,
            goal: None,
            wheel: (0.0, 0.0),
            mods: Modifiers::default(),
            prompt: None,
            input: String::new(),
            overwrite: None,
            notice: String::new(),
            menu: None,
            context: None,
            panel: Panel::None,
            needle: String::new(),
            replace: String::new(),
            goto: String::new(),
            match_case: false,
            show_line_numbers: true,
            syntax: true,
            auto_indent: true,
            preedit: String::new(),
            dialog: None,
            doc_id: 0,
            lang_override: None,
            lines: RefCell::new(LineCache::default()),
            syn: RefCell::new(SyntaxCache::default()),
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
        let mark = if self.buf.modified() { "✎ " } else { "" };
        format!("{mark}{} - {APP_NAME}", name.as_deref().unwrap_or("Untitled"))
    }

    fn editor_focused(&self) -> bool {
        self.prompt.is_none() && self.panel == Panel::None && self.menu.is_none()
            && self.context.is_none() && self.dialog.is_none()
    }

    fn editor_active(&self) -> bool {
        self.prompt.is_none() && self.menu.is_none() && self.context.is_none() && self.dialog.is_none()
    }

    fn language(&self) -> Language {
        if let Some(lang) = self.lang_override {
            return lang;
        }
        let first: String = self.buf.rope.get_line(0).map(|l| l.chars().take(256).collect()).unwrap_or_default();
        Language::detect(self.path.as_deref(), &first)
    }

    fn set_document(&mut self, buf: Buffer, path: Option<PathBuf>) {
        (self.buf, self.path) = (buf, path);
        (self.top, self.left, self.goal) = ((0, 0), 0, None);
        self.doc_id += 1;
        self.preedit.clear();
        self.panel = Panel::None;
        self.menu = None;
        self.lang_override = None;
    }

    fn load(&mut self, path: PathBuf) -> bool {
        // Refuse devices and pipes, which could block or never end.
        let result = match std::fs::metadata(&path) {
            Ok(m) if !m.is_file() => Err("not a regular file".to_string()),
            _ => std::fs::read(&path).map_err(|e| e.to_string()),
        };
        match result {
            Ok(bytes) => {
                let (text, encoding) = Encoding::decode(&bytes);
                self.set_document(Buffer::from_decoded(&text, encoding), Some(path));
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
        let (bytes, encoding) = self.buf.encode_file();
        match write_atomic(&path, &bytes) {
            Ok(()) => {
                self.buf.mark_saved();
                if encoding != self.buf.encoding {
                    self.buf.encoding = encoding;
                    self.notice = format!("Saved as {} (text did not fit the old encoding)", encoding.label());
                } else {
                    self.notice = format!("Saved {}", path.display());
                }
                self.path = Some(path);
                true
            }
            Err(e) => {
                self.notice = format!("Could not save: {e}");
                false
            }
        }
    }

    fn open_dialog(&mut self) -> Task<Msg> {
        Task::perform(
            async { rfd::AsyncFileDialog::new().pick_file().await.map(|handle| handle.path().to_path_buf()) },
            Msg::OpenPicked,
        )
    }

    fn save_dialog(&mut self, pending: Option<Pending>) -> Task<Msg> {
        let suggested = self.path.clone();
        Task::perform(
            async move {
                let mut dialog = rfd::AsyncFileDialog::new();
                if let Some(path) = suggested {
                    if let Some(name) = path.file_name() {
                        dialog = dialog.set_file_name(name.to_string_lossy().into_owned());
                    }
                }
                dialog.save_file().await.map(|handle| handle.path().to_path_buf())
            },
            move |result| Msg::SavePicked(result, pending),
        )
    }

    fn ask_path(&mut self, prompt: Prompt) -> Task<Msg> {
        self.input = match (&self.path, prompt) {
            (Some(p), Prompt::SaveAs(_)) => p.display().to_string(),
            _ => {
                let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::new());
                let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
                crate::theme::prompt_start_dir(&cwd, home.as_deref())
            }
        };
        self.prompt = Some(prompt);
        self.overwrite = None;
        self.preedit.clear();
        self.notice.clear();
        Task::batch([operation::focus("path"), operation::select_all("path")])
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
            Pending::New => {
                self.set_document(Buffer::default(), None);
                unfocus()
            }
            Pending::Open => self.open_dialog(),
            Pending::Quit => iced::exit(),
        }
    }

    fn submit(&mut self) -> Task<Msg> {
        match self.prompt {
            Some(Prompt::Open) => {
                if self.load(expand(&self.input)) {
                    self.prompt = None;
                    return unfocus();
                }
            }
            Some(Prompt::SaveAs(next)) => {
                let path = expand(&self.input);
                if path.as_os_str().is_empty() {
                    self.notice = "Enter a file path".into();
                } else if path.exists() && self.path.as_ref() != Some(&path) && self.overwrite.as_ref() != Some(&path) {
                    self.notice = "File exists. Press Enter again to overwrite.".into();
                    self.overwrite = Some(path);
                } else if self.save(path) {
                    self.prompt = None;
                    if let Some(next) = next {
                        return self.proceed(next);
                    }
                    return unfocus();
                }
            }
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

    fn open_panel(&mut self, panel: Panel) -> Task<Msg> {
        self.panel = panel;
        self.preedit.clear();
        self.notice.clear();
        match panel {
            Panel::Goto => {
                if self.goto.is_empty() {
                    self.goto = (self.buf.rope.char_to_line(self.buf.cursor) + 1).to_string();
                }
                Task::batch([operation::focus("goto"), operation::select_all("goto")])
            }
            _ => Task::batch([operation::focus("find"), operation::select_all("find")]),
        }
    }

    fn find_step(&mut self, forward: bool) -> Task<Msg> {
        if self.needle.is_empty() {
            return self.open_panel(Panel::Find);
        }
        let found = self.buf.find(&self.needle, forward, self.match_case);
        self.notice = if found { String::new() } else { "No match".into() };
        self.goal = None;
        self.reveal();
        Task::none()
    }

    fn replace_one(&mut self) {
        if self.needle.is_empty() {
            return;
        }
        let (a, b) = self.buf.selection();
        let selected = self.buf.selected();
        let matches = !selected.is_empty()
            && if self.match_case { selected == self.needle } else { selected.to_lowercase() == self.needle.to_lowercase() };
        if matches {
            let replacement = self.replace.clone();
            self.edit(|buf| buf.replace(a, b, &replacement));
            let found = self.buf.find(&self.needle, true, self.match_case);
            self.notice = if found { String::new() } else { "No more matches".into() };
        } else {
            let found = self.buf.find(&self.needle, true, self.match_case);
            self.notice = if found { String::new() } else { "No match".into() };
        }
        self.goal = None;
        self.reveal();
    }

    fn goto_line(&mut self) -> Task<Msg> {
        let parsed = self.goto.trim().parse::<usize>();
        match parsed {
            Ok(n) if n >= 1 && n <= self.buf.rope.len_lines() => {
                let idx = self.buf.rope.line_to_char(n - 1);
                self.buf.cursor = idx;
                self.buf.anchor = idx;
                self.goal = None;
                self.panel = Panel::None;
                self.notice.clear();
                self.reveal();
                return unfocus();
            }
            _ => self.notice = "Enter a valid line number".into(),
        }
        Task::none()
    }

    fn command(&mut self, command: Command) -> Task<Msg> {
        match command {
            Command::Cancel => {
                self.prompt = None;
                return unfocus();
            }
            Command::ClosePanel => {
                self.panel = Panel::None;
                return unfocus();
            }
            Command::Submit => return self.submit(),
            Command::Discard => {
                if let Some(Prompt::Unsaved(next)) = self.prompt {
                    return self.proceed(next);
                }
            }
            Command::Quit => return self.guard(Pending::Quit),
            _ if self.prompt.is_some() => {}
            Command::New => return self.guard(Pending::New),
            Command::NewWindow => match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn().map(|_| ())) {
                Ok(()) => {}
                Err(e) => self.notice = format!("Could not open a new window: {e}"),
            },
            Command::Open => return self.guard(Pending::Open),
            Command::Save => match self.path.clone() {
                Some(path) => {
                    self.save(path);
                }
                None => return self.save_dialog(None),
            },
            Command::SaveAs => return self.save_dialog(None),
            Command::Undo => self.edit(Buffer::undo),
            Command::Redo => self.edit(Buffer::redo),
            Command::Copy => {
                let selection = self.buf.selected();
                if !selection.is_empty() {
                    self.notice = "Copied".into();
                    return clipboard_write(selection);
                }
            }
            Command::Cut => {
                let selection = self.buf.selected();
                if !selection.is_empty() {
                    self.edit(|b| b.insert(""));
                    self.notice = "Cut".into();
                    return clipboard_write(selection);
                }
            }
            Command::Paste => return clipboard::read().map(Msg::Paste),
            Command::Delete => {
                let (a, b) = self.buf.selection();
                if a != b {
                    self.edit(|buf| buf.insert(""));
                } else {
                    let to = self.buf.next_boundary(a);
                    self.edit(|buf| buf.replace(a, to, ""));
                }
            }
            Command::SelectAll => {
                self.buf.anchor = 0;
                self.buf.cursor = self.buf.rope.len_chars();
                self.goal = None;
                self.reveal();
            }
            Command::TimeDate => {
                let stamp = local_datetime();
                self.edit(|b| b.insert(&stamp));
            }
            Command::Find => return self.open_panel(Panel::Find),
            Command::Replace => return self.open_panel(Panel::Replace),
            Command::Goto => return self.open_panel(Panel::Goto),
            Command::FindNext => return self.find_step(true),
            Command::FindPrevious => return self.find_step(false),
            Command::ReplaceOne => self.replace_one(),
            Command::ReplaceAll => {
                let count = self.buf.replace_all(&self.needle, &self.replace, self.match_case);
                self.goal = None;
                self.notice = if count == 0 {
                    "No match".into()
                } else {
                    format!("Replaced {count} occurrence{}", if count == 1 { "" } else { "s" })
                };
                self.reveal();
            }
            Command::ToggleMatchCase => self.match_case = !self.match_case,
            Command::GotoLine => return self.goto_line(),
            Command::ToggleWrap => {
                self.wrap = !self.wrap;
                self.reveal();
            }
            Command::ToggleSyntax => self.syntax = !self.syntax,
            Command::ToggleLineNumbers => {
                self.show_line_numbers = !self.show_line_numbers;
                self.reveal();
            }
            Command::ToggleAutoIndent => self.auto_indent = !self.auto_indent,
            Command::LineEnding(crlf) => {
                self.buf.set_crlf(crlf);
                self.notice = format!("Line endings: {}", if crlf { "Windows (CRLF)" } else { "Unix (LF)" });
            }
            Command::ZoomIn => self.zoom(self.size + 1.0),
            Command::ZoomOut => self.zoom(self.size - 1.0),
            Command::ZoomReset => self.zoom(FONT_SIZE),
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

    fn ime(&mut self, event: input_method::Event) {
        if !self.editor_focused() {
            return;
        }
        match event {
            input_method::Event::Opened | input_method::Event::Closed => self.preedit.clear(),
            input_method::Event::Preedit(text, _) => {
                self.preedit = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
            }
            input_method::Event::Commit(text) => {
                self.preedit.clear();
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                if !text.is_empty() {
                    self.edit(|buf| buf.insert(&text));
                }
            }
        }
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Event(keyboard::Event::ModifiersChanged(m), _) => self.mods = m,
            Msg::Event(keyboard::Event::KeyPressed { key, modifiers, text, .. }, captured) => {
                self.mods = modifiers;
                return self.key(key, text.as_deref(), captured);
            }
            Msg::Event(..) => {}
            Msg::Ime(event) => self.ime(event),
            Msg::Click(p) | Msg::Drag(p) if self.editor_active() => {
                let mut task = Task::none();
                if matches!(msg, Msg::Click(_)) && self.panel != Panel::None {
                    self.panel = Panel::None;
                    task = unfocus();
                }
                self.preedit.clear();
                self.buf.cursor = self.hit(p);
                if matches!(msg, Msg::Click(_)) && !self.mods.shift() {
                    self.buf.anchor = self.buf.cursor;
                }
                self.goal = None;
                self.reveal();
                return task;
            }
            Msg::Click(_) | Msg::Drag(_) => {}
            Msg::ContextMenu(rel, abs) if self.prompt.is_none() && self.dialog.is_none() => {
                self.menu = None;
                let idx = self.hit(rel);
                let (a, b) = self.buf.selection();
                // Windows behaviour: right-click inside the selection keeps
                // it (so Copy acts on it); outside moves the cursor there.
                if !(a < b && a <= idx && idx <= b) {
                    self.buf.cursor = idx;
                    self.buf.anchor = idx;
                }
                self.goal = None;
                self.preedit.clear();
                // Clamp the ~252x260 menu inside the window (area = canvas).
                self.context = Some(Point::new(
                    abs.x.min((self.area.width - 256.0).max(0.0)),
                    abs.y.min((self.area.height - 200.0).max(0.0)),
                ));
                self.reveal();
                if self.panel != Panel::None {
                    self.panel = Panel::None;
                    return unfocus();
                }
            }
            Msg::ContextMenu(..) => {}
            Msg::ContextClose => self.context = None,
            Msg::Scroll(x, y) => {
                // Accumulate fractions for smooth touchpads.
                let (x, y) = (self.wheel.0 + x, self.wheel.1 + y);
                self.wheel = (x.fract(), y.fract());
                self.scroll(y as isize, x as isize);
            }
            Msg::ZoomBy(delta) => {
                if delta != 0.0 {
                    self.zoom(self.size + delta.signum());
                }
            }
            Msg::Resized(size) => {
                self.area = size;
                self.clamp();
            }
            Msg::Do(command) => {
                self.menu = None;
                self.context = None;
                return self.command(command);
            }
            Msg::Pick(pick) => {
                self.menu = None;
                match pick {
                    Pick::Skin(skin) => self.skin = skin,
                    Pick::Dialog(dialog) => {
                        self.dialog = Some(dialog);
                        self.preedit.clear();
                    }
                }
            }
            Msg::MenuToggle(menu) => {
                if self.dialog.is_none() {
                    self.context = None;
                    self.menu = if self.menu == Some(menu) { None } else { Some(menu) };
                    self.preedit.clear();
                }
            }
            Msg::MenuClose => self.menu = None,
            Msg::DialogClose => self.dialog = None,
            Msg::Paste(text)
                if self.prompt.is_none() && self.menu.is_none()
                    && self.context.is_none() && self.dialog.is_none() =>
            {
                let Some(s) = text.filter(|s| !s.is_empty()).or_else(wl_paste_read) else {
                    self.notice = "Clipboard is empty".into();
                    return Task::none();
                };
                let s = s.replace("\r\n", "\n").replace('\r', "\n");
                let had_panel = self.panel != Panel::None;
                self.panel = Panel::None;
                self.edit(|b| b.insert(&s));
                self.notice = "Pasted".into();
                if had_panel {
                    return unfocus();
                }
            }
            Msg::Paste(_) => {}
            Msg::PathInput(s) => self.input = s,
            Msg::OpenPicked(path) => {
                if let Some(path) = path {
                    self.load(path);
                } else {
                    self.notice = "Open cancelled".into();
                }
            }
            Msg::SavePicked(path, pending) => {
                if let Some(path) = path {
                    if self.save(path) {
                        if let Some(next) = pending {
                            return self.proceed(next);
                        }
                    }
                } else {
                    self.notice = "Save cancelled".into();
                }
            }
            Msg::FindInput(s) => self.needle = s,
            Msg::ReplaceInput(s) => self.replace = s,
            Msg::GotoInput(s) => self.goto = s,
            Msg::Skin(skin) => self.skin = skin,
        }
        Task::none()
    }

    fn key(&mut self, key: Key, typed: Option<&str>, captured: bool) -> Task<Msg> {
        let ctrl = self.mods.control() && !self.mods.alt();
        let shift = self.mods.shift();
        if key == Key::Named(Named::Escape) {
            if self.context.take().is_some() {
                return Task::none();
            }
            if self.dialog.take().is_some() {
                return Task::none();
            }
            if self.menu.take().is_some() {
                return Task::none();
            }
            if !self.preedit.is_empty() {
                self.preedit.clear();
                return Task::none();
            }
            if self.prompt.take().is_some() {
                return unfocus();
            }
            if self.panel != Panel::None {
                self.panel = Panel::None;
                return unfocus();
            }
            return Task::none();
        }
        if self.prompt.is_some() {
            return Task::none();
        }
        if self.dialog.is_some() {
            return Task::none();
        }
        if self.menu.is_some() {
            self.menu = None;
            return Task::none();
        }
        // Any other key dismisses the context menu, then is processed.
        self.context = None;
        if !self.preedit.is_empty() {
            // The input method owns the keyboard while composing.
            return Task::none();
        }
        // Shortcuts that work even while the find/goto box has focus.
        if let (true, Key::Character(c)) = (ctrl, &key) {
            match c.to_lowercase().as_str() {
                "n" => return self.command(if shift { Command::NewWindow } else { Command::New }),
                "o" => return self.command(Command::Open),
                "s" => return self.command(if shift { Command::SaveAs } else { Command::Save }),
                "f" => return self.command(Command::Find),
                "h" => return self.command(Command::Replace),
                "g" => return self.command(Command::Goto),
                "+" | "=" => return self.command(Command::ZoomIn),
                "-" => return self.command(Command::ZoomOut),
                "0" => return self.command(Command::ZoomReset),
                _ => {}
            }
        }
        if key == Key::Named(Named::F3) {
            return self.command(if shift { Command::FindPrevious } else { Command::FindNext });
        }
        if key == Key::Named(Named::F5) && !captured {
            return self.command(Command::TimeDate);
        }
        if captured {
            return Task::none();
        }
        if let (true, Key::Character(c)) = (ctrl, &key) {
            match c.to_lowercase().as_str() {
                "a" => return self.command(Command::SelectAll),
                "c" => return self.command(Command::Copy),
                "x" => return self.command(Command::Cut),
                "v" => return self.command(Command::Paste),
                "z" => return self.command(if shift { Command::Redo } else { Command::Undo }),
                "y" => return self.command(Command::Redo),
                _ => {}
            }
            return Task::none();
        }
        if self.mods.control() || self.mods.logo() || self.mods.alt() {
            return Task::none();
        }
        let Key::Named(named) = key else {
            self.type_text(typed);
            return Task::none();
        };

        let len = self.buf.rope.len_chars();
        let cur = self.buf.cursor;
        let line = self.buf.rope.char_to_line(cur.min(len));
        let start = self.buf.rope.line_to_char(line);
        let end = if line + 1 < self.buf.rope.len_lines() {
            self.buf.rope.line_to_char(line + 1) - 1
        } else {
            len
        };
        let (a, b) = self.buf.selection();
        match named {
            Named::Enter => {
                let mut insert = String::from("\n");
                if self.auto_indent {
                    let line_start = self.buf.rope.line_to_char(self.buf.rope.char_to_line(a));
                    let prefix: String = self.buf.rope.slice(line_start..a).chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                    let before: String = self.buf.rope.slice(line_start..a).to_string();
                    let trimmed = before.trim_end();
                    insert.push_str(&prefix);
                    if trimmed.ends_with('{') || trimmed.ends_with(':') || trimmed.ends_with('(') {
                        insert.push_str("    ");
                    }
                }
                self.edit(|buf| buf.insert(&insert));
            }
            Named::Tab => self.indent_selection(shift),
            Named::Space => self.type_text(Some(" ")),
            Named::Backspace if a == b => {
                let from = self.buf.prev_boundary(a);
                self.edit(|buf| buf.replace(from, a, ""));
            }
            Named::Delete if a == b => {
                let to = self.buf.next_boundary(a);
                self.edit(|buf| buf.replace(a, to, ""));
            }
            Named::Backspace | Named::Delete => self.edit(|b| b.insert("")),
            Named::ArrowLeft | Named::ArrowRight | Named::Home | Named::End => {
                self.buf.cursor = match named {
                    Named::ArrowLeft if a < b && !shift => a,
                    Named::ArrowRight if a < b && !shift => b,
                    Named::ArrowLeft if ctrl => self.word(cur, false),
                    Named::ArrowRight if ctrl => self.word(cur, true),
                    Named::ArrowLeft => self.buf.prev_boundary(cur),
                    Named::ArrowRight => self.buf.next_boundary(cur),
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

    fn selected_lines(&self) -> (usize, usize) {
        let (a, b) = self.buf.selection();
        let rope = &self.buf.rope;
        let start = rope.char_to_line(a.min(rope.len_chars()));
        let mut end_char = b;
        if b > a && end_char > 0 && rope.char(end_char - 1) == '\n' {
            end_char -= 1;
        }
        let max = rope.len_chars().saturating_sub(1);
        let end = rope.char_to_line(end_char.min(max));
        (start, end)
    }

    fn indent_selection(&mut self, unindent: bool) {
        let (a, b) = self.buf.selection();
        if !unindent && a == b {
            let line = self.buf.rope.char_to_line(a);
            let start = self.buf.rope.line_to_char(line);
            let prefix: Vec<char> = self.buf.rope.slice(start..a).chars().collect();
            let col = view::cells(&prefix);
            let n = view::TAB - col % view::TAB;
            let spaces = " ".repeat(n);
            self.edit(|buf| buf.insert(&spaces));
            return;
        }
        if unindent && a == b {
            let line = self.buf.rope.char_to_line(a);
            let start = self.buf.rope.line_to_char(line);
            let mut n = 0usize;
            while n < view::TAB && a - n > start && self.buf.rope.char(a - n - 1) == ' ' {
                n += 1;
            }
            if n > 0 {
                self.edit(|buf| buf.replace(a - n, a, ""));
            } else if a > start && self.buf.rope.char(start) == '\t' {
                self.edit(|buf| buf.replace(start, start + 1, ""));
            }
            return;
        }
        let (start_line, end_line) = self.selected_lines();
        for l in (start_line..=end_line).rev() {
            let s = self.buf.rope.line_to_char(l);
            if unindent {
                let chars: Vec<char> = self.buf.rope.line(l).chars().take(view::TAB).collect();
                let spaces = chars.iter().take_while(|&&c| c == ' ').count();
                if spaces > 0 {
                    self.buf.replace(s, s + spaces, "");
                } else if chars.first() == Some(&'\t') {
                    self.buf.replace(s, s + 1, "");
                }
            } else {
                self.buf.replace(s, s, "    ");
            }
        }
        if a != b {
            let start = self.buf.rope.line_to_char(start_line);
            let last_line = end_line.min(self.buf.rope.len_lines().saturating_sub(1));
            let end = if last_line + 1 < self.buf.rope.len_lines() {
                self.buf.rope.line_to_char(last_line + 1).saturating_sub(1)
            } else {
                self.buf.rope.len_chars()
            };
            self.buf.anchor = start;
            self.buf.cursor = end;
        }
        self.goal = None;
        self.notice.clear();
        self.reveal();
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

    fn subscription(&self) -> Subscription<Msg> {
        Subscription::batch([
            iced::event::listen_with(|event, status, _| match event {
                iced::Event::Keyboard(k) => Some(Msg::Event(k, status == iced::event::Status::Captured)),
                iced::Event::InputMethod(ime) => Some(Msg::Ime(ime)),
                _ => None,
            }),
            window::close_requests().map(|_| Msg::Do(Command::Quit)),
        ])
    }

    // ---------------------------------------------------------------- menus

    fn entries(&self, menu: Menu) -> Vec<MenuRow> {
        let item = |label: &str, hint: &'static str, command: Command| {
            MenuRow::Item(Entry { label: label.to_string(), hint, action: Some(Msg::Do(command)), checked: false })
        };
        let checked_item = |label: &str, hint: &'static str, command: Command, checked: bool| {
            MenuRow::Item(Entry { label: label.to_string(), hint, action: Some(Msg::Do(command)), checked })
        };
        match menu {
            Menu::File => vec![
                item("New", "Ctrl+N", Command::New),
                item("New Window", "Ctrl+Shift+N", Command::NewWindow),
                item("Open…", "Ctrl+O", Command::Open),
                item("Save", "Ctrl+S", Command::Save),
                item("Save As…", "Ctrl+Shift+S", Command::SaveAs),
                MenuRow::Separator,
                item("Exit", "Ctrl+Q", Command::Quit),
            ],
            Menu::Edit => vec![
                item("Undo", "Ctrl+Z", Command::Undo),
                item("Redo", "Ctrl+Y", Command::Redo),
                MenuRow::Separator,
                item("Cut", "Ctrl+X", Command::Cut),
                item("Copy", "Ctrl+C", Command::Copy),
                item("Paste", "Ctrl+V", Command::Paste),
                item("Delete", "Del", Command::Delete),
                MenuRow::Separator,
                item("Find…", "Ctrl+F", Command::Find),
                item("Find Next", "F3", Command::FindNext),
                item("Find Previous", "Shift+F3", Command::FindPrevious),
                item("Replace…", "Ctrl+H", Command::Replace),
                item("Go To…", "Ctrl+G", Command::Goto),
                MenuRow::Separator,
                item("Select All", "Ctrl+A", Command::SelectAll),
                item("Time/Date", "F5", Command::TimeDate),
            ],
            Menu::Format => vec![
                checked_item("Word Wrap", "", Command::ToggleWrap, self.wrap),
                checked_item("Auto Indent", "", Command::ToggleAutoIndent, self.auto_indent),
                MenuRow::Separator,
                checked_item("Windows (CRLF)", "", Command::LineEnding(true), self.buf.crlf),
                checked_item("Unix (LF)", "", Command::LineEnding(false), !self.buf.crlf),
                MenuRow::Separator,
                item("Zoom In", "Ctrl++", Command::ZoomIn),
                item("Zoom Out", "Ctrl+-", Command::ZoomOut),
                item("Reset Zoom", "Ctrl+0", Command::ZoomReset),
            ],
            Menu::View => {
                let mut rows = vec![
                    checked_item("Show Line Numbers", "", Command::ToggleLineNumbers, self.show_line_numbers),
                    checked_item("Syntax Highlighting", "", Command::ToggleSyntax, self.syntax),
                    MenuRow::Separator,
                ];
                for skin in SKINS {
                    rows.push(MenuRow::Item(Entry {
                        label: skin.name.to_string(),
                        hint: "",
                        action: Some(Msg::Pick(Pick::Skin(skin))),
                        checked: skin == self.skin,
                    }));
                }
                rows
            }
            Menu::Help => vec![
                MenuRow::Item(Entry {
                    label: "Keyboard Shortcuts".into(),
                    hint: "",
                    action: Some(Msg::Pick(Pick::Dialog(Dialog::Shortcuts))),
                    checked: false,
                }),
                MenuRow::Item(Entry {
                    label: format!("About {APP_NAME}"),
                    hint: "",
                    action: Some(Msg::Pick(Pick::Dialog(Dialog::About))),
                    checked: false,
                }),
            ],
        }
    }

    fn menu_bar(&self) -> Element<'_, Msg> {
        let skin = self.skin;
        let mut bar = row![].spacing(0).align_y(alignment::Vertical::Center);
        for (menu, label) in [
            (Menu::File, "File"),
            (Menu::Edit, "Edit"),
            (Menu::Format, "Format"),
            (Menu::View, "View"),
            (Menu::Help, "Help"),
        ] {
            let active = self.menu == Some(menu);
            bar = bar.push(
                button(text(label).size(13).color(skin.text))
                    .width(Length::Fixed(MENU_WIDTH))
                    .padding([6, 0])
                    .on_press(Msg::MenuToggle(menu))
                    .style(move |_: &Theme, status| {
                        let bg = match status {
                            button::Status::Hovered | button::Status::Pressed => Some(skin.sel.into()),
                            _ => if active { Some(skin.sel.into()) } else { None },
                        };
                        button::Style {
                            background: bg,
                            text_color: skin.text,
                            border: iced::border::rounded(3),
                            shadow: iced::Shadow::default(),
                            snap: true,
                        }
                    }),
            );
        }
        container(bar)
            .padding([2, 4])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                ..Default::default()
            })
            .into()
    }

    fn toolbar(&self) -> Element<'_, Msg> {
        let skin = self.skin;
        let btn = move |label: &'static str, command: Command| {
            button(text(label).size(12).color(skin.text))
                .padding([4, 10])
                .on_press(Msg::Do(command))
                .style(button_style(skin, false))
        };
        let toolbar = row![
            btn("New", Command::New),
            btn("Open", Command::Open),
            btn("Save", Command::Save),
            space::horizontal().width(Length::Fixed(8.0)),
            btn("Undo", Command::Undo),
            btn("Redo", Command::Redo),
            space::horizontal().width(Length::Fixed(8.0)),
            btn("Find", Command::Find),
            btn(if self.wrap { "Wrap: On" } else { "Wrap: Off" }, Command::ToggleWrap),
            space::horizontal(),
            pick_list(&SKINS[..], Some(skin), Msg::Skin)
                .text_size(12)
                .padding([4, 8])
                .style(move |_: &Theme, _: pick_list::Status| pick_list::Style {
                    text_color: skin.text,
                    placeholder_color: skin.dim,
                    handle_color: skin.dim,
                    background: skin.bg.into(),
                    border: iced::border::rounded(4).color(skin.border).width(1.0),
                }),
        ]
        .spacing(2)
        .align_y(alignment::Vertical::Center);
        container(toolbar)
            .padding([4, 8])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                ..Default::default()
            })
            .into()
    }

    fn menu_dropdown(&self, menu: Menu) -> Element<'_, Msg> {
        self.dropdown(self.entries(menu))
    }

    fn context_entries(&self) -> Vec<MenuRow> {
        let has_sel = !self.buf.selected().is_empty();
        let item = |label: &str, hint: &'static str, command: Command, enabled: bool| {
            MenuRow::Item(Entry {
                label: label.to_string(),
                hint,
                action: enabled.then_some(Msg::Do(command)),
                checked: false,
            })
        };
        vec![
            item("Undo", "Ctrl+Z", Command::Undo, self.buf.can_undo()),
            item("Redo", "Ctrl+Y", Command::Redo, self.buf.can_redo()),
            MenuRow::Separator,
            item("Cut", "Ctrl+X", Command::Cut, has_sel),
            item("Copy", "Ctrl+C", Command::Copy, has_sel),
            item("Paste", "Ctrl+V", Command::Paste, true),
            item("Delete", "Del", Command::Delete, has_sel),
            MenuRow::Separator,
            item("Select All", "Ctrl+A", Command::SelectAll, true),
        ]
    }

    fn dropdown(&self, rows: Vec<MenuRow>) -> Element<'_, Msg> {
        let skin = self.skin;
        let mut col = column![].spacing(1).padding(2);
        for row in rows {
            match row {
                MenuRow::Separator => {
                    col = col.push(
                        container(space::horizontal())
                            .width(Length::Fill)
                            .height(Length::Fixed(1.0))
                            .style(move |_| container::Style {
                                background: Some(skin.border.into()),
                                ..Default::default()
                            }),
                    );
                }
                MenuRow::Item(entry) => {
                    let enabled = entry.action.is_some();
                    let check = if entry.checked { "✓" } else { "" };
                    let content = row![
                        text(check).size(12).width(Length::Fixed(16.0)).color(skin.accent),
                        text(entry.label).size(13).color(if enabled { skin.text } else { skin.dim }),
                        space::horizontal(),
                        text(entry.hint).size(11).color(skin.dim),
                    ]
                    .spacing(4)
                    .align_y(alignment::Vertical::Center);
                    let mut btn = button(content)
                        .width(Length::Fill)
                        .padding([6, 8])
                        .style(move |_: &Theme, status| {
                            if enabled {
                                flat_button(skin, false, status)
                            } else {
                                button::Style {
                                    background: None,
                                    text_color: skin.dim,
                                    border: iced::border::rounded(6),
                                    shadow: iced::Shadow::default(),
                                    snap: true,
                                }
                            }
                        });
                    if let Some(action) = entry.action {
                        btn = btn.on_press(action);
                    }
                    col = col.push(btn);
                }
            }
        }
        container(col)
            .width(Length::Fixed(252.0))
            .padding(2)
            .style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                border: iced::border::rounded(8).color(skin.border).width(1.0),
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
                    offset: iced::Vector::new(0.0, 2.0),
                    blur_radius: 4.0,
                },
                ..Default::default()
            })
            .into()
    }

    fn panel_bar(&self) -> Element<'_, Msg> {
        let skin = self.skin;
        let input_style = move |_: &Theme, _: text_input::Status| text_input::Style {
            background: skin.bg.into(),
            border: iced::border::rounded(6).color(skin.border).width(1.0),
            icon: skin.accent,
            placeholder: skin.dim,
            value: skin.text,
            selection: skin.sel,
        };
        let btn = move |label: &'static str, command: Command| {
            button(text(label).size(12).color(skin.text))
                .padding([4, 9])
                .on_press(Msg::Do(command))
                .style(button_style(skin, false))
        };
        let body: Element<'_, Msg> = match self.panel {
            Panel::None => return space::horizontal().into(),
            Panel::Goto => row![
                text("Go to line:").size(13).color(skin.text),
                text_input("Line number", &self.goto)
                    .id("goto")
                    .on_input(Msg::GotoInput)
                    .on_submit(Msg::Do(Command::GotoLine))
                    .size(13)
                    .width(Length::Fixed(120.0))
                    .style(input_style),
                btn("Go", Command::GotoLine),
                space::horizontal(),
                btn("Close", Command::ClosePanel),
            ]
            .spacing(6)
            .align_y(alignment::Vertical::Center)
            .into(),
            Panel::Find | Panel::Replace => {
                let mut bar = row![
                    text("Find:").size(13).color(skin.text),
                    text_input("Search text", &self.needle)
                        .id("find")
                        .on_input(Msg::FindInput)
                        .on_submit(Msg::Do(if self.mods.shift() { Command::FindPrevious } else { Command::FindNext }))
                        .size(13)
                        .width(Length::Fixed(190.0))
                        .style(input_style),
                    button(text("Aa").size(12).color(if self.match_case { skin.bg } else { skin.text }))
                        .padding([4, 8])
                        .on_press(Msg::Do(Command::ToggleMatchCase))
                        .style(button_style(skin, self.match_case)),
                ]
                .spacing(6)
                .align_y(alignment::Vertical::Center);
                if self.panel == Panel::Replace {
                    bar = bar.push(text("Replace:").size(13).color(skin.text)).push(
                        text_input("Replacement text", &self.replace)
                            .id("replace")
                            .on_input(Msg::ReplaceInput)
                            .on_submit(Msg::Do(Command::ReplaceOne))
                            .size(13)
                            .width(Length::Fixed(170.0))
                            .style(input_style),
                    );
                    bar = bar.push(btn("Replace", Command::ReplaceOne)).push(btn("Replace All", Command::ReplaceAll));
                }
                bar = bar
                    .push(space::horizontal())
                    .push(btn("Previous", Command::FindPrevious))
                    .push(btn("Next", Command::FindNext))
                    .push(btn("Close", Command::ClosePanel));
                bar.into()
            }
        };
        container(body)
            .padding([6, 10])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                border: iced::border::rounded(0).color(skin.border).width(0.0),
                ..Default::default()
            })
            .into()
    }

    fn status_bar(&self) -> Element<'_, Msg> {
        let skin = self.skin;
        let rope = &self.buf.rope;
        let line = rope.char_to_line(self.buf.cursor.min(rope.len_chars()));
        let col = self.buf.cursor - rope.line_to_char(line);
        let (a, b) = self.buf.selection();
        let selected = b.saturating_sub(a);
        let zoom = (self.size / FONT_SIZE * 100.0).round() as i32;
        let language = self.language();
        let status = row![
            text(format!("Ln {}, Col {}", line + 1, col + 1)).size(12).color(skin.text),
            if selected > 0 { text(format!("{selected} selected")).size(12).color(skin.accent) } else { text("").size(12) },
            text(format!("{} lines", rope.len_lines())).size(12).color(skin.dim),
            text(&self.notice).size(12).color(skin.accent),
            space::horizontal(),
            text(language.name()).size(12).color(skin.dim),
            text(format!("{zoom}%")).size(12).color(skin.dim),
            text(if self.buf.crlf { "Windows (CRLF)" } else { "Unix (LF)" }).size(12).color(skin.dim),
            text(self.buf.encoding.label()).size(12).color(skin.dim),
            text(if self.buf.modified() { "✎ Modified" } else { "✓ Saved" }).size(12).color(if self.buf.modified() { skin.accent } else { skin.dim }),
        ]
        .spacing(16)
        .align_y(alignment::Vertical::Center);
        container(status)
            .padding([4, 12])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                ..Default::default()
            })
            .into()
    }

    fn prompt_bar(&self) -> Option<Element<'_, Msg>> {
        let prompt = self.prompt?;
        let skin = self.skin;
        let btn = move |label: &'static str, command: Command, primary: bool| {
            button(text(label).size(12).color(if primary { skin.bg } else { skin.text }))
                .padding([5, 12])
                .on_press(Msg::Do(command))
                .style(move |_: &Theme, status| {
                    if primary { accent_button(skin, status) } else { flat_button(skin, false, status) }
                })
        };
        let body: Element<'_, Msg> = match prompt {
            Prompt::Unsaved(_) => row![
                text("Save changes to this document?").size(14).color(skin.text),
                space::horizontal(),
                btn("Save", Command::Submit, true),
                btn("Discard", Command::Discard, false),
                btn("Cancel", Command::Cancel, false),
            ]
            .spacing(8)
            .align_y(alignment::Vertical::Center)
            .into(),
            _ => row![
                text(if matches!(prompt, Prompt::Open) { "Open file:" } else { "Save as:" }).size(14).color(skin.text),
                text_input("/path/to/file", &self.input)
                    .id("path")
                    .on_input(Msg::PathInput)
                    .on_submit(Msg::Do(Command::Submit))
                    .size(13)
                    .style(move |_: &Theme, _: text_input::Status| text_input::Style {
                        background: skin.bg.into(),
                        border: iced::border::rounded(6).color(skin.border).width(1.0),
                        icon: skin.accent,
                        placeholder: skin.dim,
                        value: skin.text,
                        selection: skin.sel,
                    }),
                btn("OK", Command::Submit, true),
                btn("Cancel", Command::Cancel, false),
            ]
            .spacing(8)
            .align_y(alignment::Vertical::Center)
            .into(),
        };
        Some(
            container(body)
                .padding([7, 10])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(skin.panel.into()),
                    text_color: Some(skin.text),
                    border: iced::border::rounded(0).color(skin.border).width(0.0),
                    ..Default::default()
                })
                .into(),
        )
    }

    fn dialog_card(&self, dialog: Dialog) -> Element<'_, Msg> {
        let skin = self.skin;
        let content: Element<'_, Msg> = match dialog {
            Dialog::About => column![
                text(APP_NAME).size(24).color(skin.accent),
                text(format!("Version {}", env!("CARGO_PKG_VERSION"))).size(13).color(skin.dim),
                space::vertical().height(Length::Fixed(8.0)),
                text("A modern text and code editor for Wayland desktops such as labwc on Ubuntu.").size(13).color(skin.text),
                space::vertical().height(Length::Fixed(6.0)),
                text("✓ Line numbers and word wrap").size(13).color(skin.text),
                text("✓ Syntax highlighting for 20+ languages").size(13).color(skin.text),
                text(format!("✓ {} dark and light colour themes", SKINS.len())).size(13).color(skin.text),
                text("✓ Find, replace and go to line").size(13).color(skin.text),
                text("✓ Unicode, IME and UTF-8/UTF-16/Windows-1252 support").size(13).color(skin.text),
                text("✓ Auto-indent, smart tabs and safe atomic saves").size(13).color(skin.text),
            ]
            .spacing(4)
            .into(),
            Dialog::Shortcuts => column![
                text("Keyboard Shortcuts").size(20).color(skin.accent),
                space::vertical().height(Length::Fixed(6.0)),
                shortcut_row(skin, "New / New Window", "Ctrl+N / Ctrl+Shift+N"),
                shortcut_row(skin, "Open / Save / Save As", "Ctrl+O / Ctrl+S / Ctrl+Shift+S"),
                shortcut_row(skin, "Undo / Redo", "Ctrl+Z / Ctrl+Y"),
                shortcut_row(skin, "Cut / Copy / Paste", "Ctrl+X / Ctrl+C / Ctrl+V"),
                shortcut_row(skin, "Select All / Time-Date", "Ctrl+A / F5"),
                shortcut_row(skin, "Find / Replace / Go To", "Ctrl+F / Ctrl+H / Ctrl+G"),
                shortcut_row(skin, "Find Next / Previous", "F3 / Shift+F3"),
                shortcut_row(skin, "Complete word/line", "Tab / Shift+Tab"),
                shortcut_row(skin, "Zoom In / Out / Reset", "Ctrl++ / Ctrl+- / Ctrl+0"),
                shortcut_row(skin, "Zoom with mouse", "Ctrl + mouse wheel"),
                shortcut_row(skin, "Close panel or dialog", "Esc"),
            ]
            .spacing(4)
            .into(),
        };
        let card = container(content)
            .width(Length::Fixed(520.0))
            .padding(22)
            .style(move |_| container::Style {
                background: Some(skin.panel.into()),
                text_color: Some(skin.text),
                border: iced::border::rounded(12).color(skin.border).width(1.0),
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                    offset: iced::Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                },
                ..Default::default()
            });
        column![
            card,
            space::vertical().height(Length::Fixed(12.0)),
            button(text("Close").size(13).color(skin.bg))
                .padding([6, 18])
                .on_press(Msg::DialogClose)
                .style(accent_button_style(skin)),
        ]
        .align_x(alignment::Horizontal::Right)
        .into()
    }

    fn view(&self) -> Element<'_, Msg> {
        let mut page = column![self.menu_bar(), self.toolbar()].spacing(0).width(Length::Fill).height(Length::Fill);
        if let Some(prompt) = self.prompt_bar() {
            page = page.push(prompt);
        }
        let surface = view::ImeSurface {
            app: self,
            canvas: canvas(view::Surface(self)).width(Length::Fill).height(Length::Fill),
        };
        page = page.push(Element::from(surface));
        if self.panel != Panel::None {
            page = page.push(self.panel_bar());
        }
        page = page.push(self.status_bar());

        let mut layers: Vec<Element<'_, Msg>> = vec![page.into()];
        if let Some(menu) = self.menu {
            let catcher = container(
                mouse_area(container(space::horizontal()).width(Length::Fill).height(Length::Fill))
                    .on_press(Msg::MenuClose),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding { top: MENU_TOP, right: 0.0, bottom: 0.0, left: 0.0 });
            layers.push(catcher.into());
            let left = 4.0 + menu.index() as f32 * MENU_WIDTH;
            let positioned = container(opaque(self.menu_dropdown(menu)))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding { top: MENU_TOP, right: 0.0, bottom: 0.0, left })
                .align_x(alignment::Horizontal::Left)
                .align_y(alignment::Vertical::Top);
            layers.push(positioned.into());
        }
        if let Some(pos) = self.context {
            let backdrop = mouse_area(container(space::horizontal()).width(Length::Fill).height(Length::Fill))
                .on_press(Msg::ContextClose);
            layers.push(backdrop.into());
            let positioned = container(opaque(self.dropdown(self.context_entries())))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding { top: pos.y, left: pos.x, bottom: 0.0, right: 0.0 })
                .align_x(alignment::Horizontal::Left)
                .align_y(alignment::Vertical::Top);
            layers.push(positioned.into());
        }
        if let Some(dialog) = self.dialog {
            let backdrop = mouse_area(container(space::horizontal()).width(Length::Fill).height(Length::Fill))
                .on_press(Msg::DialogClose);
            layers.push(backdrop.into());
            let centered = container(opaque(self.dialog_card(dialog)))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(24)
                .align_x(alignment::Horizontal::Center)
                .align_y(alignment::Vertical::Center);
            layers.push(centered.into());
        }
        stack(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

fn flat_button(skin: Skin, active: bool, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => Some(skin.sel.into()),
        button::Status::Pressed => Some(skin.line.into()),
        _ => if active { Some(skin.accent.into()) } else { None },
    };
    button::Style {
        background,
        text_color: if active { skin.bg } else { skin.text },
        border: iced::border::rounded(6),
        shadow: iced::Shadow::default(),
        snap: true,
    }
}

fn accent_button(skin: Skin, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => Some(skin.accent.scale_alpha(0.90).into()),
        button::Status::Pressed => Some(skin.accent.scale_alpha(0.75).into()),
        _ => Some(skin.accent.into()),
    };
    button::Style {
        background,
        text_color: skin.bg,
        border: iced::border::rounded(6),
        shadow: iced::Shadow::default(),
        snap: true,
    }
}

fn button_style(skin: Skin, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_: &Theme, status| flat_button(skin, active, status)
}

fn accent_button_style(skin: Skin) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_: &Theme, status| accent_button(skin, status)
}

fn shortcut_row(skin: Skin, label: &'static str, keys: &'static str) -> Element<'static, Msg> {
    row![
        text(label).size(13).color(skin.text).width(Length::Fixed(230.0)),
        text(keys).size(13).color(skin.accent),
    ]
    .spacing(10)
    .into()
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .theme(|app: &App| app.skin.iced())
        .subscription(App::subscription)
        .window(window::Settings {
            size: Size::new(1100.0, 720.0),
            exit_on_close_request: false,
            platform_specific: window::settings::PlatformSpecific {
                application_id: "infinity-notepad".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}
