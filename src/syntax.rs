//! Lightweight, dependency-free syntax highlighting for common languages.
//!
//! Highlighting is line based. Multi-line constructs (block comments, template
//! strings, Python triple strings, Markdown fences) carry a small state value
//! from one line to the next.
use crate::theme::TokenKind;
use std::path::Path;
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Plain,
    Rust,
    Python,
    JavaScript,
    TypeScript,
    C,
    Cpp,
    CSharp,
    Java,
    Go,
    Shell,
    Json,
    Toml,
    Yaml,
    Html,
    Css,
    Markdown,
    Sql,
    Lua,
    Ruby,
    Php,
}

impl Language {
    pub fn name(self) -> &'static str {
        match self {
            Language::Plain => "Plain Text",
            Language::Rust => "Rust",
            Language::Python => "Python",
            Language::JavaScript => "JavaScript",
            Language::TypeScript => "TypeScript",
            Language::C => "C",
            Language::Cpp => "C++",
            Language::CSharp => "C#",
            Language::Java => "Java",
            Language::Go => "Go",
            Language::Shell => "Shell Script",
            Language::Json => "JSON",
            Language::Toml => "TOML",
            Language::Yaml => "YAML",
            Language::Html => "HTML / XML",
            Language::Css => "CSS",
            Language::Markdown => "Markdown",
            Language::Sql => "SQL",
            Language::Lua => "Lua",
            Language::Ruby => "Ruby",
            Language::Php => "PHP",
        }
    }

    pub fn detect(path: Option<&Path>, first_line: &str) -> Self {
        if let Some(path) = path {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                let lower = name.to_ascii_lowercase();
                match lower.as_str() {
                    "cargo.toml" | "pyproject.toml" | "config.toml" => return Language::Toml,
                    "dockerfile" | "containerfile" => return Language::Shell,
                    "makefile" | "gnumakefile" => return Language::Shell,
                    ".bashrc" | ".profile" | ".zshrc" => return Language::Shell,
                    _ => {}
                }
            }
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let ext = ext.to_ascii_lowercase();
                let lang = match ext.as_str() {
                    "rs" => Language::Rust,
                    "py" | "pyi" | "pyw" => Language::Python,
                    "js" | "mjs" | "cjs" | "jsx" => Language::JavaScript,
                    "ts" | "tsx" | "mts" | "cts" => Language::TypeScript,
                    "c" | "h" => Language::C,
                    "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Language::Cpp,
                    "cs" => Language::CSharp,
                    "java" => Language::Java,
                    "go" => Language::Go,
                    "sh" | "bash" | "zsh" | "ksh" | "fish" => Language::Shell,
                    "json" | "jsonc" => Language::Json,
                    "toml" => Language::Toml,
                    "yml" | "yaml" => Language::Yaml,
                    "html" | "htm" | "xhtml" | "xml" | "svg" => Language::Html,
                    "css" | "scss" | "sass" | "less" => Language::Css,
                    "md" | "markdown" => Language::Markdown,
                    "sql" => Language::Sql,
                    "lua" => Language::Lua,
                    "rb" | "gemspec" => Language::Ruby,
                    "php" => Language::Php,
                    _ => Language::Plain,
                };
                if lang != Language::Plain {
                    return lang;
                }
            }
        }
        let trimmed = first_line.trim();
        if let Some(rest) = trimmed.strip_prefix("#!") {
            let rest = rest.to_ascii_lowercase();
            if rest.contains("python") {
                return Language::Python;
            }
            if rest.contains("bash") || rest.contains("zsh") || rest.contains("ksh") || rest.contains("/sh") {
                return Language::Shell;
            }
            if rest.contains("node") {
                return Language::JavaScript;
            }
            if rest.contains("ruby") {
                return Language::Ruby;
            }
            if rest.contains("lua") {
                return Language::Lua;
            }
            if rest.contains("php") {
                return Language::Php;
            }
        }
        if trimmed.starts_with('{') && trimmed.ends_with('}') {
            return Language::Json;
        }
        if trimmed.starts_with("<?xml") || trimmed.starts_with("<!DOCTYPE html") || trimmed.starts_with("<html") {
            return Language::Html;
        }
        Language::Plain
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

struct Spec {
    line_comments: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    strings: &'static [char],
    multiline: &'static str,
    keywords: &'static [&'static str],
    case_insensitive: bool,
    func_calls: bool,
    types: bool,
}

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
    "use", "where", "while", "yield", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16",
    "u32", "u64", "u128", "usize", "f32", "f64", "bool", "char", "str", "macro_rules",
];
const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield", "match", "case", "self", "cls",
];
const JS_KEYWORDS: &[&str] = &[
    "async", "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default",
    "delete", "do", "else", "export", "extends", "finally", "for", "from", "function", "get", "if",
    "import", "in", "instanceof", "let", "new", "of", "return", "set", "static", "super", "switch",
    "this", "throw", "try", "typeof", "var", "void", "while", "with", "yield", "true", "false",
    "null", "undefined", "NaN", "Infinity", "as",
];
const TS_KEYWORDS: &[&str] = &[
    "abstract", "any", "as", "asserts", "async", "await", "bigint", "boolean", "break", "case",
    "catch", "class", "const", "constructor", "continue", "debugger", "declare", "default",
    "delete", "do", "else", "enum", "export", "extends", "false", "finally", "for", "from",
    "function", "get", "if", "implements", "import", "in", "infer", "instanceof", "interface", "is",
    "keyof", "let", "module", "namespace", "never", "new", "null", "number", "object", "of",
    "override", "private", "protected", "public", "readonly", "return", "satisfies", "set",
    "static", "string", "super", "switch", "symbol", "this", "throw", "true", "try", "type",
    "typeof", "undefined", "unique", "unknown", "var", "void", "while", "with", "yield",
];
const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum",
    "extern", "float", "for", "goto", "if", "inline", "int", "long", "register", "restrict",
    "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef", "union",
    "unsigned", "void", "volatile", "while", "bool", "true", "false", "NULL", "size_t", "ssize_t",
    "uint8_t", "uint16_t", "uint32_t", "uint64_t", "int8_t", "int16_t", "int32_t", "int64_t",
];
const CPP_KEYWORDS: &[&str] = &[
    "alignas", "alignof", "and", "asm", "auto", "break", "case", "catch", "char", "class", "const",
    "constexpr", "const_cast", "continue", "decltype", "default", "delete", "do", "double",
    "dynamic_cast", "else", "enum", "explicit", "export", "extern", "false", "float", "for",
    "friend", "goto", "if", "inline", "int", "long", "mutable", "namespace", "new", "noexcept",
    "nullptr", "operator", "or", "private", "protected", "public", "register", "reinterpret_cast",
    "return", "short", "signed", "sizeof", "static", "static_assert", "static_cast", "struct",
    "switch", "template", "this", "thread_local", "throw", "true", "try", "typedef", "typeid",
    "typename", "union", "unsigned", "using", "virtual", "void", "volatile", "wchar_t", "while",
    "bool", "not", "xor",
];
const CSHARP_KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "base", "bool", "break", "byte", "case", "catch", "char",
    "checked", "class", "const", "continue", "decimal", "default", "delegate", "do", "double",
    "else", "enum", "event", "explicit", "extern", "false", "finally", "fixed", "float", "for",
    "foreach", "get", "goto", "if", "implicit", "in", "init", "int", "interface", "internal", "is",
    "lock", "long", "namespace", "new", "null", "object", "operator", "out", "override", "params",
    "private", "protected", "public", "readonly", "record", "ref", "return", "sbyte", "sealed",
    "set", "short", "sizeof", "stackalloc", "static", "string", "struct", "switch", "this",
    "throw", "true", "try", "typeof", "uint", "ulong", "unchecked", "unsafe", "ushort", "using",
    "var", "virtual", "void", "volatile", "while", "yield",
];
const JAVA_KEYWORDS: &[&str] = &[
    "abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const",
    "continue", "default", "do", "double", "else", "enum", "extends", "false", "final", "finally",
    "float", "for", "goto", "if", "implements", "import", "instanceof", "int", "interface", "long",
    "native", "new", "null", "package", "private", "protected", "public", "record", "return",
    "sealed", "short", "static", "strictfp", "super", "switch", "synchronized", "this", "throw",
    "throws", "transient", "true", "try", "var", "void", "volatile", "while", "yield",
];
const GO_KEYWORDS: &[&str] = &[
    "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "for",
    "func", "go", "goto", "if", "import", "interface", "map", "package", "range", "return",
    "select", "struct", "switch", "type", "var", "true", "false", "nil", "iota", "make", "new",
    "len", "cap", "append", "copy", "delete", "panic", "recover", "string", "int", "int8", "int16",
    "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64", "uintptr", "byte", "rune",
    "float32", "float64", "complex64", "complex128", "bool", "error", "any",
];
const SH_KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "in",
    "function", "select", "time", "coproc", "return", "exit", "break", "continue", "local",
    "export", "readonly", "declare", "typeset", "unset", "shift", "source", "alias", "echo",
    "printf", "cd", "pwd", "test", "read", "set", "trap", "eval", "exec", "true", "false",
];
const JSON_KEYWORDS: &[&str] = &["true", "false", "null"];
const TOML_KEYWORDS: &[&str] = &["true", "false", "inf", "nan"];
const YAML_KEYWORDS: &[&str] = &["true", "false", "null", "yes", "no", "on", "off"];
const SQL_KEYWORDS: &[&str] = &[
    "select", "from", "where", "insert", "into", "values", "update", "set", "delete", "create",
    "table", "alter", "drop", "index", "view", "join", "inner", "left", "right", "outer", "on",
    "as", "and", "or", "not", "null", "is", "in", "like", "between", "group", "by", "order",
    "having", "limit", "offset", "union", "all", "distinct", "case", "when", "then", "else", "end",
    "begin", "commit", "rollback", "primary", "key", "foreign", "references", "default", "unique",
    "check", "exists", "if", "replace", "trigger", "procedure", "function", "returns", "declare",
    "true", "false", "int", "integer", "text", "varchar", "date", "timestamp", "boolean",
];
const LUA_KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];
const RUBY_KEYWORDS: &[&str] = &[
    "BEGIN", "END", "alias", "and", "begin", "break", "case", "class", "def", "defined?", "do",
    "else", "elsif", "end", "ensure", "false", "for", "if", "in", "module", "next", "nil", "not",
    "or", "redo", "rescue", "retry", "return", "self", "super", "then", "true", "undef", "unless",
    "until", "when", "while", "yield", "require", "attr_accessor", "attr_reader", "puts",
];
const PHP_KEYWORDS: &[&str] = &[
    "abstract", "and", "array", "as", "break", "callable", "case", "catch", "class", "clone", "const",
    "continue", "declare", "default", "do", "echo", "else", "elseif", "empty", "enddeclare",
    "endfor", "endforeach", "endif", "endswitch", "endwhile", "eval", "exit", "extends", "final",
    "finally", "fn", "for", "foreach", "function", "global", "goto", "if", "implements", "include",
    "include_once", "instanceof", "insteadof", "interface", "isset", "list", "match", "namespace",
    "new", "or", "print", "private", "protected", "public", "readonly", "require", "require_once",
    "return", "static", "switch", "throw", "trait", "try", "unset", "use", "var", "while", "xor",
    "yield", "true", "false", "null",
];
const CSS_KEYWORDS: &[&str] = &["important", "media", "import", "keyframes", "supports", "charset", "font-face", "page", "layer", "container", "property"];

fn spec(lang: Language) -> Spec {
    match lang {
        Language::Rust => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"'],
            multiline: "",
            keywords: RUST_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::Python => Spec {
            line_comments: &["#"],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: PYTHON_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::JavaScript => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "`",
            keywords: JS_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::TypeScript => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "`",
            keywords: TS_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::C => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "",
            keywords: C_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::Cpp => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "",
            keywords: CPP_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::CSharp => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "",
            keywords: CSHARP_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::Java => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "",
            keywords: JAVA_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::Go => Spec {
            line_comments: &["//"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "`",
            keywords: GO_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: false,
        },
        Language::Shell => Spec {
            line_comments: &["#"],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: SH_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: false,
        },
        Language::Json => Spec {
            line_comments: &[],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: JSON_KEYWORDS,
            case_insensitive: false,
            func_calls: false,
            types: false,
        },
        Language::Toml => Spec {
            line_comments: &["#"],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: TOML_KEYWORDS,
            case_insensitive: false,
            func_calls: false,
            types: false,
        },
        Language::Yaml => Spec {
            line_comments: &["#"],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: YAML_KEYWORDS,
            case_insensitive: false,
            func_calls: false,
            types: false,
        },
        Language::Html => Spec {
            line_comments: &[],
            block: Some(("<!--", "-->")),
            strings: &['"', '\''],
            multiline: "",
            keywords: &[],
            case_insensitive: false,
            func_calls: false,
            types: false,
        },
        Language::Css => Spec {
            line_comments: &[],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "",
            keywords: CSS_KEYWORDS,
            case_insensitive: true,
            func_calls: true,
            types: true,
        },
        Language::Markdown => Spec {
            line_comments: &[],
            block: None,
            strings: &[],
            multiline: "",
            keywords: &[],
            case_insensitive: false,
            func_calls: false,
            types: false,
        },
        Language::Sql => Spec {
            line_comments: &["--"],
            block: Some(("/*", "*/")),
            strings: &['\'', '"'],
            multiline: "",
            keywords: SQL_KEYWORDS,
            case_insensitive: true,
            func_calls: true,
            types: false,
        },
        Language::Lua => Spec {
            line_comments: &["--"],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: LUA_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: false,
        },
        Language::Ruby => Spec {
            line_comments: &["#"],
            block: None,
            strings: &['"', '\''],
            multiline: "",
            keywords: RUBY_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::Php => Spec {
            line_comments: &["//", "#"],
            block: Some(("/*", "*/")),
            strings: &['"', '\''],
            multiline: "",
            keywords: PHP_KEYWORDS,
            case_insensitive: false,
            func_calls: true,
            types: true,
        },
        Language::Plain => Spec {
            line_comments: &[],
            block: None,
            strings: &[],
            multiline: "",
            keywords: &[],
            case_insensitive: false,
            func_calls: false,
            types: false,
        },
    }
}

fn starts_with(chars: &[char], at: usize, pat: &str) -> bool {
    let mut i = at;
    for pc in pat.chars() {
        if i >= chars.len() || chars[i] != pc {
            return false;
        }
        i += 1;
    }
    true
}

fn find_seq(chars: &[char], from: usize, seq: &[char]) -> Option<usize> {
    if seq.is_empty() || chars.len() < seq.len() {
        return None;
    }
    let mut i = from;
    while i + seq.len() <= chars.len() {
        if chars[i..i + seq.len()].iter().zip(seq).all(|(a, b)| a == b) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn next_nonspace(chars: &[char], mut i: usize) -> Option<char> {
    while i < chars.len() {
        if !chars[i].is_whitespace() {
            return Some(chars[i]);
        }
        i += 1;
    }
    None
}

/// Scan a Rust-style nested block comment. Returns (end position, remaining depth).
fn scan_nested_comment(chars: &[char], mut i: usize, mut depth: usize) -> (usize, usize) {
    let n = chars.len();
    while i < n {
        if i + 1 < n && chars[i] == '/' && chars[i + 1] == '*' {
            depth += 1;
            i += 2;
        } else if i + 1 < n && chars[i] == '*' && chars[i + 1] == '/' {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return (i, 0);
            }
        } else {
            i += 1;
        }
    }
    (n, depth)
}

fn rust_char_literal_end(chars: &[char], i: usize) -> Option<usize> {
    let n = chars.len();
    if i + 2 >= n {
        return None;
    }
    let mut j = i + 1;
    if chars[j] == '\\' {
        j += 2;
    } else {
        j += 1;
    }
    if j < n && chars[j] == '\'' { Some(j + 1) } else { None }
}

fn is_operator(c: char) -> bool {
    matches!(c, '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' | '!' | '&' | '|' | '^' | '~' | '?')
}

fn highlight_markdown(state: u8, chars: &[char]) -> (u8, Vec<Token>) {
    let n = chars.len();
    let line: String = chars.iter().collect();
    let trimmed = line.trim_start();
    let mut tokens = Vec::new();
    if state == 4 {
        if trimmed.starts_with("```") {
            tokens.push(Token { start: 0, end: n, kind: TokenKind::Keyword });
            return (0, tokens);
        }
        tokens.push(Token { start: 0, end: n, kind: TokenKind::String });
        return (4, tokens);
    }
    if trimmed.starts_with("```") {
        tokens.push(Token { start: 0, end: n, kind: TokenKind::Keyword });
        return (4, tokens);
    }
    if trimmed.starts_with('#') {
        tokens.push(Token { start: 0, end: n, kind: TokenKind::Keyword });
        return (0, tokens);
    }
    if trimmed.starts_with('>') {
        tokens.push(Token { start: 0, end: n, kind: TokenKind::Comment });
        return (0, tokens);
    }
    let mut i = 0usize;
    while i < n {
        let c = chars[i];
        if c == '`' {
            let start = i;
            i += 1;
            while i < n && chars[i] != '`' {
                i += 1;
            }
            if i < n {
                i += 1;
            }
            tokens.push(Token { start, end: i, kind: TokenKind::String });
            continue;
        }
        if (c == '*' || c == '_') && i + 1 < n && chars[i + 1] == c {
            let start = i;
            i += 2;
            while i + 1 < n && !(chars[i] == c && chars[i + 1] == c) {
                i += 1;
            }
            if i + 1 < n {
                i += 2;
            } else {
                i = n;
            }
            tokens.push(Token { start, end: i, kind: TokenKind::Type });
            continue;
        }
        i += 1;
    }
    (0, tokens)
}

/// Highlight one logical line. `state_in` is the state returned by the previous line.
pub fn highlight_line(lang: Language, state_in: u8, text: &str) -> (u8, Vec<Token>) {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut tokens = Vec::new();
    if lang == Language::Plain {
        return (0, tokens);
    }
    if lang == Language::Markdown {
        return highlight_markdown(state_in, &chars);
    }
    if n == 0 {
        return (state_in, tokens);
    }
    let spec = spec(lang);
    let mut state = state_in;
    let mut i = 0usize;

    // Continue an unfinished multi-line construct from the previous line.
    if state != 0 {
        match (lang, state) {
            (Language::Rust, depth) => {
                let (end, remaining) = scan_nested_comment(&chars, 0, depth as usize);
                tokens.push(Token { start: 0, end, kind: TokenKind::Comment });
                if remaining == 0 {
                    state = 0;
                    i = end;
                } else {
                    return (remaining.min(255) as u8, tokens);
                }
            }
            (Language::Python, 2) | (Language::Python, 3) => {
                let close: Vec<char> = if state == 2 { "\"\"\"".chars().collect() } else { "'''".chars().collect() };
                if let Some(pos) = find_seq(&chars, 0, &close) {
                    let end = pos + close.len();
                    tokens.push(Token { start: 0, end, kind: TokenKind::String });
                    state = 0;
                    i = end;
                } else {
                    tokens.push(Token { start: 0, end: n, kind: TokenKind::String });
                    return (state, tokens);
                }
            }
            (_, 1) => {
                let close: Vec<char> = spec.block.map(|b| b.1.chars().collect()).unwrap_or_default();
                if let Some(pos) = find_seq(&chars, 0, &close) {
                    let end = pos + close.len();
                    tokens.push(Token { start: 0, end, kind: TokenKind::Comment });
                    state = 0;
                    i = end;
                } else {
                    tokens.push(Token { start: 0, end: n, kind: TokenKind::Comment });
                    return (1, tokens);
                }
            }
            (_, 2) => {
                let close: Vec<char> = spec.multiline.chars().collect();
                if let Some(pos) = find_seq(&chars, 0, &close) {
                    let end = pos + close.len();
                    tokens.push(Token { start: 0, end, kind: TokenKind::String });
                    state = 0;
                    i = end;
                } else {
                    tokens.push(Token { start: 0, end: n, kind: TokenKind::String });
                    return (2, tokens);
                }
            }
            _ => state = 0,
        }
    }

    let mut decl: Option<TokenKind> = None;
    while i < n {
        let c = chars[i];

        if let Some(marker) = spec.line_comments.iter().find(|m| starts_with(&chars, i, m)) {
            let _ = marker;
            tokens.push(Token { start: i, end: n, kind: TokenKind::Comment });
            break;
        }

        if let Some((open, close)) = spec.block {
            if starts_with(&chars, i, open) {
                let start = i;
                let open_len = open.chars().count();
                i += open_len;
                let (end, remaining) = if lang == Language::Rust {
                    scan_nested_comment(&chars, i, 1)
                } else {
                    let close_chars: Vec<char> = close.chars().collect();
                    match find_seq(&chars, i, &close_chars) {
                        Some(pos) => (pos + close_chars.len(), 0),
                        None => (n, 1),
                    }
                };
                tokens.push(Token { start, end, kind: TokenKind::Comment });
                if remaining > 0 {
                    state = remaining.min(255) as u8;
                    return (state, tokens);
                }
                i = end;
                decl = None;
                continue;
            }
        }

        let ml: Option<(usize, u8, &str)> = match lang {
            Language::Python if starts_with(&chars, i, "\"\"\"") => Some((3, 2, "\"\"\"")),
            Language::Python if starts_with(&chars, i, "'''") => Some((3, 3, "'''")),
            Language::JavaScript | Language::TypeScript | Language::Go if c == '`' => Some((1, 2, "`")),
            _ => None,
        };
        if let Some((open_len, next_state, close)) = ml {
            let start = i;
            let close_chars: Vec<char> = close.chars().collect();
            if let Some(pos) = find_seq(&chars, i + open_len, &close_chars) {
                let end = pos + close_chars.len();
                tokens.push(Token { start, end, kind: TokenKind::String });
                i = end;
            } else {
                tokens.push(Token { start, end: n, kind: TokenKind::String });
                return (next_state, tokens);
            }
            decl = None;
            continue;
        }

        if lang == Language::Html && c == '<' {
            let start = i;
            let mut j = i + 1;
            while j < n && chars[j] != '>' {
                j += 1;
            }
            if j < n {
                j += 1;
            }
            tokens.push(Token { start, end: j, kind: TokenKind::Keyword });
            i = j;
            decl = None;
            continue;
        }

        if spec.strings.contains(&c) {
            if lang == Language::Rust && c == '\'' {
                if let Some(end) = rust_char_literal_end(&chars, i) {
                    tokens.push(Token { start: i, end, kind: TokenKind::String });
                    i = end;
                    continue;
                }
                i += 1;
                continue;
            }
            let start = i;
            let quote = c;
            let mut j = i + 1;
            while j < n {
                let ch = chars[j];
                if ch == '\\' {
                    j += 2;
                    continue;
                }
                if ch == quote {
                    j += 1;
                    break;
                }
                j += 1;
            }
            let end = j.min(n);
            tokens.push(Token { start, end, kind: TokenKind::String });
            i = end;
            decl = None;
            continue;
        }

        if c.is_ascii_digit() {
            let start = i;
            let mut j = i + 1;
            while j < n {
                let ch = chars[j];
                let digit_part = ch.is_ascii_alphanumeric() || ch == '_';
                let decimal_point = ch == '.' && j + 1 < n && chars[j + 1].is_ascii_digit();
                let exponent_sign = (ch == '+' || ch == '-') && matches!(chars[j - 1], 'e' | 'E' | 'p' | 'P');
                if digit_part || decimal_point || exponent_sign {
                    j += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token { start, end: j, kind: TokenKind::Number });
            i = j;
            decl = None;
            continue;
        }

        if lang == Language::Css && c == '@' {
            let start = i;
            let mut j = i + 1;
            while j < n && (chars[j].is_alphanumeric() || chars[j] == '-' || chars[j] == '_') {
                j += 1;
            }
            tokens.push(Token { start, end: j, kind: TokenKind::Keyword });
            i = j;
            continue;
        }
        if lang == Language::Css && c == '#' && i + 1 < n && chars[i + 1].is_ascii_hexdigit() {
            let start = i;
            let mut j = i + 1;
            while j < n && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            tokens.push(Token { start, end: j, kind: TokenKind::Number });
            i = j;
            continue;
        }

        let dollar_lang = matches!(lang, Language::Shell | Language::Php | Language::JavaScript | Language::TypeScript);
        if c.is_alphabetic() || c == '_' || (dollar_lang && c == '$') {
            let start = i;
            let mut j = i + 1;
            while j < n {
                let ch = chars[j];
                let combining = UnicodeWidthChar::width(ch) == Some(0) && !ch.is_control();
                if ch.is_alphanumeric() || ch == '_' || (dollar_lang && ch == '$') || combining {
                    j += 1;
                } else {
                    break;
                }
            }
            let word: String = chars[start..j].iter().collect();
            let lower = word.to_ascii_lowercase();
            let is_keyword = spec.keywords.iter().any(|k| {
                if spec.case_insensitive { k.eq_ignore_ascii_case(&word) } else { *k == word.as_str() }
            });
            let kind = if is_keyword {
                match lower.as_str() {
                    "fn" | "def" | "function" | "func" | "fun" | "sub" => decl = Some(TokenKind::Function),
                    "class" | "struct" | "enum" | "trait" | "type" | "interface" | "record" | "namespace" | "impl" | "object" | "module" => {
                        decl = Some(TokenKind::Type)
                    }
                    _ => decl = None,
                }
                TokenKind::Keyword
            } else if lang == Language::Rust && j < n && chars[j] == '!' {
                tokens.push(Token { start, end: j + 1, kind: TokenKind::Macro });
                i = j + 1;
                decl = None;
                continue;
            } else if let Some(declared) = decl.take() {
                declared
            } else if lang == Language::Css && next_nonspace(&chars, j) == Some(':') {
                TokenKind::Type
            } else if matches!(lang, Language::Toml | Language::Yaml)
                && next_nonspace(&chars, j).is_some_and(|nc| nc == '=' || nc == ':')
            {
                TokenKind::Type
            } else if spec.func_calls && next_nonspace(&chars, j) == Some('(') {
                TokenKind::Function
            } else if spec.types && word.chars().count() > 1 && word.chars().next().is_some_and(|ch| ch.is_uppercase()) && word.chars().any(|ch| ch.is_lowercase()) {
                TokenKind::Type
            } else if spec.types && word.chars().count() > 1 && word.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_') {
                TokenKind::Constant
            } else if dollar_lang && c == '$' {
                TokenKind::Constant
            } else {
                TokenKind::Plain
            };
            if kind != TokenKind::Plain {
                tokens.push(Token { start, end: j, kind });
            }
            i = j;
            continue;
        }

        if is_operator(c) {
            let start = i;
            let mut j = i + 1;
            while j < n && is_operator(chars[j]) {
                j += 1;
            }
            tokens.push(Token { start, end: j, kind: TokenKind::Operator });
            i = j;
            decl = None;
            continue;
        }

        if !c.is_whitespace() {
            decl = None;
        }
        i += 1;
    }
    (state, tokens)
}

#[cfg(test)]
mod tests {
    use super::{highlight_line, Language, TokenKind};

    #[test]
    fn detects_language_from_extension() {
        assert_eq!(Language::detect(Some(std::path::Path::new("a.rs")), ""), Language::Rust);
        assert_eq!(Language::detect(Some(std::path::Path::new("a.py")), ""), Language::Python);
        assert_eq!(Language::detect(None, "#!/usr/bin/env bash\n"), Language::Shell);
        assert_eq!(Language::detect(Some(std::path::Path::new("notes.txt")), ""), Language::Plain);
    }

    #[test]
    fn highlights_keywords_strings_and_comments() {
        let (state, tokens) = highlight_line(Language::Rust, 0, "fn main() { let x = \"hi\"; } // ok");
        assert_eq!(state, 0);
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Keyword && t.start == 0));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::String));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Comment));
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Function));
    }

    #[test]
    fn carries_multiline_comment_state() {
        let (state, tokens) = highlight_line(Language::C, 0, "int a; /* start");
        assert_eq!(state, 1);
        assert!(tokens.iter().any(|t| t.kind == TokenKind::Comment));
        let (state, tokens) = highlight_line(Language::C, state, "still comment");
        assert_eq!(state, 1);
        assert_eq!(tokens[0].kind, TokenKind::Comment);
        let (state, _) = highlight_line(Language::C, state, "end */ int b;");
        assert_eq!(state, 0);
    }
}
