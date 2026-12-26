# Inkpad

A software-rendered (tiny-skia + wl_shm) text editor for Wayland.

## Build (Rust 1.88 or newer, plus gcc as linker)

    cargo build --release --locked
    install -Dm755 target/release/inkpad /usr/local/bin/inkpad

The release profile already strips symbols and enables LTO.
Run with `inkpad [file]`.

## Runtime requirements on your OS

- `libwayland-client.so.0` and `libxkbcommon.so.0` (loaded at runtime, so `ldd` does not list them)
- fontconfig-style font directories (e.g. `/usr/share/fonts`) with a sans and a monospace font,
  such as DejaVu. Without fonts no text is drawn.
- Link against glibc or a dynamic musl; a fully static binary cannot load the Wayland libraries.

## Keys

Ctrl+N/O/S, Ctrl+Shift+S (save as), Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z, Ctrl+A/C/X/V,
Ctrl+F, F3 / Shift+F3, Esc, Ctrl +/-/0, Shift+wheel (sideways scroll).

## Limits

- Wide glyphs (CJK, emoji) and combining marks can misalign the caret on their line.
- No input-method (IME) support in the editor area.
- Find ignores case for ASCII letters only.
- UTF-8 files only. Multi-megabyte single lines will feel slow.
