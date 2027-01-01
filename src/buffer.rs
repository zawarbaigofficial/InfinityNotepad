//! Rope-backed text buffer with selection, encodings, search and undo history.
use ropey::Rope;
use unicode_segmentation::UnicodeSegmentation;

/// Text encoding used to store the file on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Windows1252 => "Windows-1252",
        }
    }

    /// Decode file bytes, detecting common encodings from BOMs and byte validity.
    pub fn decode(bytes: &[u8]) -> (String, Encoding) {
        if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            return (String::from_utf8_lossy(rest).into_owned(), Encoding::Utf8Bom);
        }
        if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
            return (decode_utf16(rest, true), Encoding::Utf16Le);
        }
        if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
            return (decode_utf16(rest, false), Encoding::Utf16Be);
        }
        match std::str::from_utf8(bytes) {
            Ok(text) => (text.to_owned(), Encoding::Utf8),
            Err(_) => {
                let (decoded, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
                (decoded.into_owned(), Encoding::Windows1252)
            }
        }
    }

    /// Encode text for saving. If the text cannot be represented in the selected
    /// legacy encoding, it falls back to UTF-8 and returns the new encoding.
    pub fn encode(self, text: &str) -> (Vec<u8>, Encoding) {
        match self {
            Encoding::Utf8 => (text.as_bytes().to_vec(), Encoding::Utf8),
            Encoding::Utf8Bom => {
                let mut out = Vec::with_capacity(text.len() + 3);
                out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
                out.extend_from_slice(text.as_bytes());
                (out, Encoding::Utf8Bom)
            }
            Encoding::Utf16Le => {
                let mut out = Vec::with_capacity(text.len() * 2 + 2);
                out.extend_from_slice(&[0xFF, 0xFE]);
                for unit in text.encode_utf16() {
                    out.extend_from_slice(&unit.to_le_bytes());
                }
                (out, Encoding::Utf16Le)
            }
            Encoding::Utf16Be => {
                let mut out = Vec::with_capacity(text.len() * 2 + 2);
                out.extend_from_slice(&[0xFE, 0xFF]);
                for unit in text.encode_utf16() {
                    out.extend_from_slice(&unit.to_be_bytes());
                }
                (out, Encoding::Utf16Be)
            }
            Encoding::Windows1252 => {
                let (encoded, _, had_errors) = encoding_rs::WINDOWS_1252.encode(text);
                if had_errors {
                    (text.as_bytes().to_vec(), Encoding::Utf8)
                } else {
                    (encoded.into_owned(), Encoding::Windows1252)
                }
            }
        }
    }
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

struct Edit {
    at: usize,
    old: String,
    new: String,
    before: (usize, usize),
    id: u64,
}

struct SearchCache {
    revision: u64,
    raw: String,
    lower: String,
    /// Byte offset in `lower` where each original char starts (one extra entry at the end).
    lower_offsets: Vec<usize>,
    /// For each byte of `lower`, the original char index that produced it.
    start: Vec<u32>,
    /// Whether a byte of `lower` is the first byte of an original char's lowercase form.
    orig_start: Vec<bool>,
    total_chars: usize,
}

impl SearchCache {
    fn end_char(&self, lower_byte: usize) -> usize {
        if lower_byte >= self.lower.len() {
            return self.total_chars;
        }
        let ci = self.start[lower_byte] as usize;
        if self.orig_start[lower_byte] { ci } else { ci + 1 }
    }
}

#[derive(Default)]
pub struct Buffer {
    pub rope: Rope,
    pub cursor: usize,
    pub anchor: usize,
    pub crlf: bool,
    pub encoding: Encoding,
    /// First line touched by the last edit. Used for incremental syntax cache updates.
    pub changed_line: usize,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    next_id: u64,
    saved: u64,
    search: Option<SearchCache>,
}

impl Buffer {
    pub fn from_decoded(text: &str, encoding: Encoding) -> Self {
        let crlf = text.contains("\r\n");
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let rope = Rope::from_str(&normalized);
        Self { rope, crlf, encoding, ..Self::default() }
    }

    pub fn from_text(text: &str) -> Self {
        Self::from_decoded(text, Encoding::Utf8)
    }

    pub fn to_text(&self) -> String {
        let text = self.rope.to_string();
        if self.crlf { text.replace('\n', "\r\n") } else { text }
    }

    pub fn encode_file(&self) -> (Vec<u8>, Encoding) {
        self.encoding.encode(&self.to_text())
    }

    pub fn revision(&self) -> u64 {
        self.undo.last().map_or(0, |e| e.id)
    }

    pub fn modified(&self) -> bool {
        self.revision() != self.saved
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.revision();
    }

    pub fn set_crlf(&mut self, crlf: bool) {
        if self.crlf != crlf {
            self.crlf = crlf;
            // Saving rewrites the line endings, so the document becomes modified.
            self.saved = u64::MAX;
        }
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }

    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.rope.slice(a..b).to_string()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn note_changed(&mut self, at: usize) {
        let len = self.rope.len_chars();
        self.changed_line = if len == 0 { 0 } else { self.rope.char_to_line(at.min(len - 1)) };
        self.search = None;
    }

    /// Replace `a..b` with `text`. Consecutive typing is merged into one undo step.
    pub fn replace(&mut self, a: usize, b: usize, text: &str) {
        if a == b && text.is_empty() {
            return;
        }
        let old = self.rope.slice(a..b).to_string();
        let before = (self.cursor, self.anchor);
        self.rope.remove(a..b);
        self.rope.insert(a, text);
        self.cursor = a + text.chars().count();
        self.anchor = self.cursor;
        self.redo.clear();
        self.next_id += 1;
        self.note_changed(a);

        let clean = self.revision() == self.saved;
        let typed = old.is_empty() && text.chars().count() == 1 && !text.contains(char::is_whitespace);
        match self.undo.last_mut() {
            Some(e) if typed && !clean && e.old.is_empty() && e.at + e.new.chars().count() == a => {
                e.new.push_str(text);
                e.id = self.next_id;
            }
            _ => self.undo.push(Edit { at: a, old, new: text.into(), before, id: self.next_id }),
        }
    }

    pub fn insert(&mut self, text: &str) {
        let (a, b) = self.selection();
        self.replace(a, b, text);
    }

    pub fn undo(&mut self) {
        if let Some(e) = self.undo.pop() {
            self.rope.remove(e.at..e.at + e.new.chars().count());
            self.rope.insert(e.at, &e.old);
            (self.cursor, self.anchor) = e.before;
            let at = e.at;
            self.redo.push(e.clone_id());
            self.note_changed(at);
        }
    }

    pub fn redo(&mut self) {
        if let Some(e) = self.redo.pop() {
            self.rope.remove(e.at..e.at + e.old.chars().count());
            self.rope.insert(e.at, &e.new);
            self.cursor = e.at + e.new.chars().count();
            self.anchor = self.cursor;
            self.note_changed(e.at);
            self.undo.push(e);
        }
    }

    fn build_search(&self) -> SearchCache {
        let raw = self.rope.to_string();
        let mut lower = String::with_capacity(raw.len());
        let mut lower_offsets = Vec::with_capacity(raw.chars().count() + 1);
        let mut start = Vec::with_capacity(raw.len());
        let mut orig_start = Vec::with_capacity(raw.len());
        let mut total_chars = 0usize;
        for (ci, ch) in raw.chars().enumerate() {
            lower_offsets.push(lower.len());
            let mut first = true;
            for lc in ch.to_lowercase() {
                for b in 0..lc.len_utf8() {
                    start.push(ci as u32);
                    orig_start.push(first && b == 0);
                }
                lower.push(lc);
                first = false;
            }
            total_chars = ci + 1;
        }
        lower_offsets.push(lower.len());
        SearchCache { revision: self.revision(), raw, lower, lower_offsets, start, orig_start, total_chars }
    }

    fn ensure_search(&mut self) {
        let stale = self.search.as_ref().is_none_or(|c| c.revision != self.revision());
        if stale {
            let cache = self.build_search();
            self.search = Some(cache);
        }
    }

    /// Unicode-aware search that wraps around. Selects the match.
    pub fn find(&mut self, needle: &str, forward: bool, match_case: bool) -> bool {
        if needle.is_empty() {
            return false;
        }
        self.ensure_search();
        let (a, b) = self.selection();
        let found = {
            let cache = self.search.as_ref().expect("search cache");
            if match_case {
                let byte = if forward {
                    let from = self.rope.char_to_byte(b);
                    cache.raw[from..].find(needle).map(|i| i + from).or_else(|| cache.raw.find(needle))
                } else {
                    let to = self.rope.char_to_byte(a);
                    cache.raw[..to].rfind(needle).or_else(|| cache.raw.rfind(needle))
                };
                byte.map(|start| {
                    (self.rope.byte_to_char(start), self.rope.byte_to_char(start + needle.len()))
                })
            } else {
                let needle = needle.to_lowercase();
                let byte = if forward {
                    let from = cache.lower_offsets[b.min(cache.total_chars)];
                    cache.lower[from..].find(&needle).map(|i| i + from).or_else(|| cache.lower.find(&needle))
                } else {
                    let to = cache.lower_offsets[a.min(cache.total_chars)];
                    cache.lower[..to].rfind(&needle).or_else(|| cache.lower.rfind(&needle))
                };
                byte.map(|start| (cache.start[start] as usize, cache.end_char(start + needle.len())))
            }
        };
        match found {
            Some((start, end)) => {
                self.anchor = start;
                self.cursor = end;
                true
            }
            None => false,
        }
    }

    fn all_matches(&mut self, needle: &str, match_case: bool) -> Vec<(usize, usize)> {
        if needle.is_empty() {
            return Vec::new();
        }
        self.ensure_search();
        let cache = self.search.as_ref().expect("search cache");
        let mut matches = Vec::new();
        if match_case {
            let mut from = 0usize;
            while let Some(pos) = cache.raw[from..].find(needle) {
                let start = from + pos;
                let end = start + needle.len();
                matches.push((self.rope.byte_to_char(start), self.rope.byte_to_char(end)));
                from = end;
            }
        } else {
            let lower_needle = needle.to_lowercase();
            let mut from = 0usize;
            while from <= cache.lower.len() {
                let Some(pos) = cache.lower[from..].find(&lower_needle) else { break };
                let start = from + pos;
                let end = start + lower_needle.len();
                matches.push((cache.start[start] as usize, cache.end_char(end)));
                from = end;
            }
        }
        matches
    }

    /// Replace every match in one pass. Returns the number of replacements.
    pub fn replace_all(&mut self, needle: &str, replacement: &str, match_case: bool) -> usize {
        let matches = self.all_matches(needle, match_case);
        let count = matches.len();
        for (start, end) in matches.into_iter().rev() {
            self.replace(start, end, replacement);
        }
        count
    }

    /// Character range of the logical line containing `idx`, excluding its newline.
    pub fn line_content(&self, idx: usize) -> (usize, usize) {
        let len = self.rope.len_chars();
        let line = self.rope.char_to_line(idx.min(len));
        let start = self.rope.line_to_char(line);
        let end = if line + 1 < self.rope.len_lines() {
            (self.rope.line_to_char(line + 1) - 1).max(start)
        } else {
            len
        };
        (start, end)
    }

    fn line_string(&self, line: usize) -> String {
        let mut text = self.rope.line(line).to_string();
        if text.ends_with('\n') {
            text.pop();
        }
        text
    }

    /// Previous grapheme cluster boundary before `idx`.
    pub fn prev_boundary(&self, idx: usize) -> usize {
        if idx == 0 {
            return 0;
        }
        let line = self.rope.char_to_line(idx.min(self.rope.len_chars()));
        let line_start = self.rope.line_to_char(line);
        if idx == line_start {
            return idx - 1;
        }
        let text = self.line_string(line);
        let off = idx - line_start;
        let mut pos = 0usize;
        let mut last = 0usize;
        for grapheme in text.graphemes(true) {
            let next = pos + grapheme.chars().count();
            if next >= off {
                return line_start + last;
            }
            last = next;
            pos = next;
        }
        line_start + last
    }

    /// Next grapheme cluster boundary after `idx`.
    pub fn next_boundary(&self, idx: usize) -> usize {
        let len = self.rope.len_chars();
        if idx >= len {
            return len;
        }
        let line = self.rope.char_to_line(idx);
        let line_start = self.rope.line_to_char(line);
        let (start, end) = self.line_content(idx);
        if idx >= end {
            return (idx + 1).min(len);
        }
        let text = self.line_string(line);
        let off = idx.saturating_sub(start);
        let mut pos = 0usize;
        for grapheme in text.graphemes(true) {
            let next = pos + grapheme.chars().count();
            if pos <= off && off < next {
                return (line_start + next).min(len);
            }
            pos = next;
        }
        (start + end.min(len)).min(len)
    }
}

trait CloneId {
    fn clone_id(&self) -> Edit;
}

impl CloneId for Edit {
    fn clone_id(&self) -> Edit {
        Edit { at: self.at, old: self.old.clone(), new: self.new.clone(), before: self.before, id: self.id }
    }
}

#[cfg(test)]
mod tests {
    use super::{Buffer, Encoding};

    #[test]
    fn undo_redo_and_saved_state() {
        let mut b = Buffer::from_text("a\r\nb");
        b.insert("x");
        b.insert("y");
        assert_eq!(b.to_text(), "xya\r\nb");
        assert!(b.modified());
        b.undo();
        assert_eq!(b.to_text(), "a\r\nb");
        assert!(!b.modified());
        b.redo();
        assert_eq!(b.to_text(), "xya\r\nb");
    }

    #[test]
    fn find_wraps_both_ways() {
        let mut b = Buffer::from_text("One one");
        assert!(b.find("one", true, false));
        assert_eq!(b.selection(), (0, 3));
        assert!(b.find("one", false, false));
        assert_eq!(b.selection(), (4, 7));
    }

    #[test]
    fn find_is_unicode_aware() {
        let mut b = Buffer::from_text("CAFÉ café Straße");
        assert!(b.find("café", true, false));
        assert_eq!(b.selection(), (0, 4));
        assert!(b.find("café", true, true));
        assert_eq!(b.selection(), (5, 9));
        assert!(b.find("CAFÉ", false, true));
        assert_eq!(b.selection(), (0, 4));
        assert!(b.find("straße", true, false));
        assert_eq!(b.selection(), (10, 16));
    }

    #[test]
    fn replace_all_and_encodings() {
        let mut b = Buffer::from_text("a1 b2 a3");
        assert_eq!(b.replace_all("a", "X", false), 2);
        assert_eq!(b.to_text(), "X1 b2 X3");
        let (bytes, enc) = Encoding::Utf16Le.encode("hi\r\n");
        assert_eq!(enc, Encoding::Utf16Le);
        let (text, enc) = Encoding::decode(&bytes);
        assert_eq!((text.as_str(), enc), ("hi\r\n", Encoding::Utf16Le));
    }

    #[test]
    fn grapheme_boundaries() {
        let b = Buffer::from_text("e\u{301}x");
        assert_eq!(b.next_boundary(0), 2);
        assert_eq!(b.prev_boundary(2), 0);
    }
}
