//! Rope-backed text buffer with selection and undo history.
use ropey::Rope;

struct Edit {
    at: usize,
    old: String,
    new: String,
    before: (usize, usize),
    id: u64,
}

#[derive(Default)]
pub struct Buffer {
    pub rope: Rope,
    pub cursor: usize,
    pub anchor: usize,
    pub crlf: bool,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    next_id: u64,
    saved: u64,
}

impl Buffer {
    pub fn from_text(text: &str) -> Self {
        let crlf = text.contains("\r\n");
        let rope = Rope::from_str(&text.replace("\r\n", "\n"));
        Self { rope, crlf, ..Self::default() }
    }

    pub fn to_text(&self) -> String {
        let text = self.rope.to_string();
        if self.crlf { text.replace('\n', "\r\n") } else { text }
    }

    fn revision(&self) -> u64 {
        self.undo.last().map_or(0, |e| e.id)
    }
    pub fn modified(&self) -> bool {
        self.revision() != self.saved
    }
    pub fn mark_saved(&mut self) {
        self.saved = self.revision();
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.cursor.min(self.anchor), self.cursor.max(self.anchor))
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.rope.slice(a..b).to_string()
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
            self.redo.push(e);
        }
    }

    pub fn redo(&mut self) {
        if let Some(e) = self.redo.pop() {
            self.rope.remove(e.at..e.at + e.old.chars().count());
            self.rope.insert(e.at, &e.new);
            self.cursor = e.at + e.new.chars().count();
            self.anchor = self.cursor;
            self.undo.push(e);
        }
    }

    /// Case-insensitive (ASCII) search that wraps around. Selects the match.
    pub fn find(&mut self, needle: &str, forward: bool) -> bool {
        if needle.is_empty() {
            return false;
        }
        let hay = self.rope.to_string().to_ascii_lowercase();
        let needle = needle.to_ascii_lowercase();
        let (a, b) = self.selection();
        let found = if forward {
            let from = self.rope.char_to_byte(b);
            hay[from..].find(&needle).map(|i| i + from).or_else(|| hay.find(&needle))
        } else {
            let to = self.rope.char_to_byte(a);
            hay[..to].rfind(&needle).or_else(|| hay.rfind(&needle))
        };
        if let Some(byte) = found {
            self.anchor = self.rope.byte_to_char(byte);
            self.cursor = self.rope.byte_to_char(byte + needle.len());
        }
        found.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::Buffer;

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
        assert!(b.find("one", true));
        assert_eq!(b.selection(), (0, 3));
        assert!(b.find("one", false));
        assert_eq!(b.selection(), (4, 7));
    }
}
