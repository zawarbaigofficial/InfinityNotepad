# InfinityNotepad

InfinityNotepad is a modern, software-rendered text and code editor for Wayland desktops.
It runs natively on Ubuntu with labwc (wlroots), uses a dark theme by default, and keeps the
familiar Windows Notepad style menu bar.

Built with Rust, iced (tiny-skia + wl_shm) and ropey. No GPU or OpenGL is needed.

## Features

- **Windows Notepad style GUI**: menu bar (File, Edit, Format, View, Help), quick toolbar,
  find/replace bar and a status bar with line/column, selection, language, zoom, line ending,
  encoding and modified state.
- **Line numbers**: a dedicated gutter with the active line number highlighted, and the current
  line highlighted across the editor.
- **Modern code editor features**:
  - Syntax highlighting for Rust, Python, JavaScript, TypeScript, C, C++, C#, Java, Go, Shell,
    JSON, TOML, YAML, HTML/XML, CSS, Markdown, SQL, Lua, Ruby and PHP (auto-detected from the
    file name, extension or shebang).
  - 11 built-in colour themes (dark and light), switchable from **View** or the toolbar:
    Infinity Dark (default), Slate Dark, Nord, One Dark, Monokai, Gruvbox Dark, Tokyo Night,
    GitHub Light, Solarized Light, Paper Light and Warm Mono.
  - Find, Find Next/Previous, Replace, Replace All, Go To Line, match case option.
  - Word wrap toggle, auto-indent on Enter, smart Tab/Shift+Tab indentation with spaces.
  - Zoom with Ctrl `+`/`-`/`0` or Ctrl + mouse wheel.
  - CRLF/LF line ending switch and atomic, permission-preserving saves.
- **Unicode done right**: wide (CJK, emoji) glyphs and combining marks are measured with
  Unicode display width, so the caret and selection stay aligned. Cursor movement and
  Backspace/Delete work on grapheme clusters.
- **Input method (IME) support** in the editor area, with pre-edit text drawn at the caret.
- **Unicode search**: case-insensitive search uses Unicode lowercasing, not only ASCII.
- **File encodings**: UTF-8, UTF-8 with BOM, UTF-16 LE/BE and Windows-1252 are detected on open
  and preserved on save. If text no longer fits a legacy encoding, saving falls back to UTF-8.
- **Large files**: line layout and search indexes are cached, only visible rows are drawn, and
  tokenising is skipped for gigantic single lines (over 200,000 characters) so typing stays
  responsive.

## Build on Ubuntu (Rust 1.88 or newer, plus gcc as linker)

Install the build tools and runtime libraries:

    sudo apt update
    sudo apt install -y build-essential curl libwayland-client0 libxkbcommon0 fonts-dejavu-core

Install Rust (if it is not installed yet):

    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
    . "$HOME/.cargo/env"

Build and install:

    cargo build --release --locked
    sudo install -Dm755 target/release/InfinityNotepad /usr/local/bin/InfinityNotepad

Install the desktop entry for labwc / application launchers:

    install -Dm644 infinity-notepad.desktop ~/.local/share/applications/infinity-notepad.desktop
    update-desktop-database ~/.local/share/applications 2>/dev/null || true

Run with `InfinityNotepad [file]`.

## labwc setup

InfinityNotepad is a normal Wayland client, so labwc tiles and manages it like any other window.
To put it in the labwc root menu, add this item to `~/.config/labwc/menu.xml`:

    <item label="InfinityNotepad">
      <action name="Execute" command="InfinityNotepad" />
    </item>

Then run `openbox --reconfigure` (labwc reloads the menu) or restart labwc.
The window uses the Wayland application id `infinity-notepad`, which matches the desktop file.

For an input method (for example fcitx5 or ibus), start it from labwc's autostart
(`~/.config/labwc/autostart`) as usual, and set the environment variables your IME needs.
InfinityNotepad shows the pre-edit text at the caret while you compose.

## Runtime requirements

- Wayland compositor (tested target: labwc on Ubuntu). X11 is not supported.
- `libwayland-client.so.0` and `libxkbcommon.so.0` (loaded at runtime, so `ldd` does not list them).
- Fontconfig font directories (for example `/usr/share/fonts`) with a monospace font such as
  DejaVu Sans Mono. Without fonts no text is drawn.
- Link against glibc or a dynamic musl. A fully static binary cannot load the Wayland libraries.

## Keys

| Action | Shortcut |
| --- | --- |
| New / New window | Ctrl+N / Ctrl+Shift+N |
| Open / Save / Save As | Ctrl+O / Ctrl+S / Ctrl+Shift+S |
| Undo / Redo | Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z |
| Cut / Copy / Paste | Ctrl+X / Ctrl+C / Ctrl+V |
| Select all / Time and date | Ctrl+A / F5 |
| Find / Find next / Find previous | Ctrl+F / F3 / Shift+F3 |
| Replace / Go to line | Ctrl+H / Ctrl+G |
| Indent / Outdent | Tab / Shift+Tab |
| Zoom in / out / reset | Ctrl `+` / Ctrl `-` / Ctrl `0`, Ctrl + mouse wheel |
| Sideways scroll | Shift + mouse wheel |
| Close panel, menu or dialog | Esc |

## Notes

- InfinityNotepad uses a monospace editor font like a code editor; proportional-font editing is
  not offered.
- Multi-megabyte single lines keep full editing and scrolling, but syntax highlighting is skipped
  above 200,000 characters per line to keep input responsive.
- IME behaviour depends on the compositor and input method framework you run under labwc.
- Printing and page setup are not included.
