//! The tokens of a dbt file: the SQL between its tags, and the tags among them.
//!
//! A string or a comment can go on across a tag, and a branch may hold any part of either. So the
//! reader keeps a state that follows the branches, and sets [`Lexed::unsure`] where two ways
//! through the file would read the text after them differently.
use super::jinja::{Kind, Nesting, Piece};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K {
    Word,
    Number,
    Op,
    Open,
    Close,
    Comma,
    Semicolon,
    /// A whole string or quoted name.
    Quoted,
    /// The parts of one that has a tag in it.
    QuoteOpen,
    QuoteText,
    QuoteClose,
    /// Words that may be a comment or not, or a comment that the database reads.
    Note,
    Expr,
    Tag,
}

#[derive(Clone, Debug)]
pub struct Tok {
    pub kind: K,
    pub start: usize,
    pub end: usize,
    /// The number of the piece it is in, or is.
    pub piece: usize,
    /// Whether a space, a comment or a tag stands before it.
    pub spaced: bool,
    /// A `{{ }}` in a comment. dbt runs it, the database does not see it.
    pub commented: bool,
}

/// Where dialects read a quote in different ways.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    /// `'\''` is a string of one quote, and not a string that ends at its second quote.
    pub backslash: bool,
    /// `'''a'b'''` is one string.
    pub triple: bool,
}

#[derive(Clone, PartialEq, Debug)]
enum State {
    Code,
    /// After `--`
    Line,
    /// After a `#` or `//` at the start of a line, which only some databases read as a comment.
    PerhapsLine,
    /// After `/*`
    Block,
    /// Up to this closing mark
    Quote(String),
}

pub struct Lexed {
    pub toks: Vec<Tok>,
    /// The meaning of a text depends on the branches before it, so its layout may count.
    pub unsure: bool,
    /// For each text piece, whether it starts and ends as code.
    pub code: Vec<(bool, bool)>,
}

/// Operators of more than one sign, the longest first.
const OPERATORS: &[&str] = &[
    "<=>", "->>", "!~*", "#>>", "<->", "||", "::", "<>", "!=", "<=", ">=", "->", "=>", ":=", "**", "|>", "~*", "!~",
    "==", "&&", "<<", ">>", "@>", "<@", "#>", "//", "?|", "?&",
];

struct Lexer<'a> {
    source: &'a str,
    rules: Rules,
    toks: Vec<Tok>,
    state: State,
    /// The comment has a tag before this point, and what the tag writes may end the comment.
    after_tag: bool,
    spaced: bool,
    piece: usize,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

impl Lexer<'_> {
    fn push(&mut self, kind: K, start: usize, end: usize) {
        let (piece, spaced) = (self.piece, self.spaced);
        self.toks.push(Tok { kind, start, end, piece, spaced, commented: false });
        self.spaced = false;
    }

    /// Every word of a text that may count.
    fn notes(&mut self, start: usize, end: usize) {
        let mut at = start;
        for word in self.source[start..end].split_whitespace() {
            let from = at + self.source[at..end].find(word).unwrap_or(0);
            self.spaced = true;
            self.push(K::Note, from, from + word.len());
            at = from + word.len();
        }
    }

    /// The length of the text of a string up to its closing mark, and whether that is there.
    fn quoted(&self, at: usize, end: usize, close: &str) -> (usize, bool) {
        let text = &self.source[at..end];
        let escapes = self.rules.backslash && !close.starts_with(['$', '`']);
        let mut i = 0;
        while let Some(c) = text[i..].chars().next() {
            if escapes && c == '\\' {
                i += 1 + text[i + 1..].chars().next().map_or(0, char::len_utf8);
            } else if text[i..].starts_with(close) {
                if close.len() == 1 && text[i + 1..].starts_with(close) {
                    i += 2; // `''` in a string is a quote
                } else {
                    return (i, true);
                }
            } else {
                i += c.len_utf8();
            }
        }
        (text.len(), false)
    }

    /// The mark that ends the string starting with *rest*, and the length of the one that opens it.
    fn quote(&self, rest: &str, before: &str) -> Option<(usize, String)> {
        let first = rest.chars().next()?;
        match first {
            '\'' | '"' => {
                let three = rest.starts_with(if first == '"' { "\"\"\"" } else { "'''" }) && !rest[3..].starts_with(first);
                let is_raw = before.ends_with(['r', 'R', 'b', 'B'])
                    && before.trim_end_matches(['r', 'R', 'b', 'B']).chars().next_back().is_none_or(|c| !is_word(c));
                if three && (first == '"' || is_raw || self.rules.triple) {
                    return Some((3, rest[..3].to_owned()));
                }
                Some((1, first.to_string()))
            }
            '`' => Some((1, "`".to_owned())),
            '$' if !before.chars().next_back().is_some_and(is_word) => {
                let name = rest[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len() - 1);
                let tag = &rest[1..1 + name];
                (rest[1 + name..].starts_with('$') && !tag.starts_with(|c: char| c.is_ascii_digit()))
                    .then(|| (name + 2, rest[..name + 2].to_owned()))
            }
            _ => None,
        }
    }

    fn text(&mut self, start: usize, end: usize) {
        let source = self.source;
        let mut at = start;
        while at < end {
            let rest = &source[at..end];
            match self.state.clone() {
                State::Line | State::PerhapsLine => {
                    let length = rest.find('\n').unwrap_or(rest.len());
                    if self.after_tag || self.state == State::PerhapsLine {
                        self.notes(at, at + length);
                    }
                    if length < rest.len() {
                        self.state = State::Code;
                    }
                    self.spaced = true;
                    at += length;
                }
                State::Block => {
                    let length = rest.find("*/").unwrap_or(rest.len());
                    // One inside another: some databases then look for two ends.
                    if self.after_tag || rest[..length].contains("/*") {
                        self.notes(at, at + length);
                    }
                    if length < rest.len() {
                        self.state = State::Code;
                    }
                    self.spaced = true;
                    at += (length + 2).min(rest.len());
                }
                State::Quote(close) => {
                    let (length, ends) = self.quoted(at, end, &close);
                    if length > 0 {
                        self.push(K::QuoteText, at, at + length);
                    }
                    at += length;
                    if ends {
                        self.push(K::QuoteClose, at, at + close.len());
                        self.state = State::Code;
                        at += close.len();
                    }
                }
                State::Code => at += self.code(at, end),
            }
        }
    }

    /// Reads one token of code and returns its length.
    fn code(&mut self, at: usize, end: usize) -> usize {
        let source = self.source;
        let rest = &source[at..end];
        let first = rest.chars().next().unwrap_or(' ');
        if first.is_whitespace() || first == '\u{feff}' {
            self.spaced = true;
            return first.len_utf8();
        }
        if rest.starts_with("--") {
            (self.state, self.after_tag) = (State::Line, false);
            return 2;
        }
        if rest.starts_with("/*") {
            if rest[2..].starts_with('+') {
                // A hint to the database.
                let length = rest.find("*/").map_or(rest.len(), |close| close + 2);
                self.notes(at, at + length);
                self.spaced = true;
                return length;
            }
            (self.state, self.after_tag) = (State::Block, false);
            return 2;
        }
        let starts_line = || source[..at].rsplit('\n').next().is_some_and(|line| line.trim().is_empty());
        if (first == '#' || rest.starts_with("//")) && starts_line() {
            (self.state, self.after_tag) = (State::PerhapsLine, false);
            return 0;
        }
        if let Some((open, close)) = self.quote(rest, &source[..at]) {
            let (length, ends) = self.quoted(at + open, end, &close);
            let total = open + length + if ends { close.len() } else { 0 };
            if ends {
                self.push(K::Quoted, at, at + total);
                return total;
            }
            self.push(K::QuoteOpen, at, at + open);
            self.state = State::Quote(close);
            return open;
        }
        let (kind, length) = if first.is_ascii_digit() {
            let mut length = rest.find(|c: char| !is_word(c)).unwrap_or(rest.len());
            if rest[length..].starts_with('.') {
                let fraction = &rest[length + 1..];
                length += 1 + fraction.find(|c: char| !is_word(c)).unwrap_or(fraction.len());
            }
            (K::Number, length)
        } else if is_word(first) {
            (K::Word, rest.find(|c: char| !is_word(c)).unwrap_or(rest.len()))
        } else {
            match first {
                '(' | '[' | '{' => (K::Open, 1),
                ')' | ']' | '}' => (K::Close, 1),
                ',' => (K::Comma, 1),
                ';' => (K::Semicolon, 1),
                _ => (K::Op, OPERATORS.iter().find(|op| rest.starts_with(**op)).map_or(first.len_utf8(), |op| op.len())),
            }
        };
        self.push(kind, at, at + length);
        length
    }
}

/// `None` when a string or a comment does not end, so these are not the rules of the file.
pub fn lex(source: &str, pieces: &[Piece], nesting: &Nesting, rules: Rules) -> Option<Lexed> {
    /// The state before a block, and at the end of each of its branches.
    struct Open {
        before: State,
        ends: Vec<State>,
        /// The text of the block is used somewhere else: a macro.
        captured: bool,
    }
    let mut lexer =
        Lexer { source, rules, toks: Vec::new(), state: State::Code, after_tag: false, spaced: true, piece: 0 };
    let mut open: Vec<Open> = Vec::new();
    let (mut unsure, mut code) = (false, vec![(true, true); pieces.len()]);
    for (at, piece) in pieces.iter().enumerate() {
        lexer.piece = at;
        match piece.kind {
            Kind::Text => {
                let starts = lexer.state == State::Code;
                lexer.text(piece.text.0, piece.text.1);
                code[at] = (starts, lexer.state == State::Code);
            }
            // Jinja takes it out, with nothing in its place.
            Kind::Comment => {}
            Kind::Expr | Kind::Tag => {
                let commented = matches!(lexer.state, State::Line | State::PerhapsLine | State::Block);
                lexer.push(if piece.kind == Kind::Expr { K::Expr } else { K::Tag }, piece.start, piece.end);
                if let Some(tok) = lexer.toks.last_mut() {
                    tok.commented = commented;
                }
                lexer.after_tag |= commented;
                lexer.spaced = piece.is_config(source);
                code[at] = (!commented, !commented);
                // A comment that goes on after a block goes on after a tag.
                lexer.after_tag |= nesting.block_of[at].is_some();
                let Some(block) = nesting.block_of[at].map(|block| &nesting.blocks[block]) else { continue };
                if at == block.open {
                    let captured = block.captures();
                    open.push(Open { before: lexer.state.clone(), ends: Vec::new(), captured });
                    if captured {
                        lexer.state = State::Code;
                    }
                } else if at == block.close {
                    let mut this = open.pop()?;
                    this.ends.push(lexer.state.clone());
                    if this.captured {
                        unsure |= this.ends.iter().any(|end| *end != State::Code);
                        lexer.state = this.before;
                        continue;
                    }
                    if !block.has_else || block.name == "for" {
                        this.ends.push(this.before);
                    }
                    unsure |= this.ends.iter().any(|end| *end != this.ends[0]);
                } else {
                    let this = open.last_mut()?;
                    this.ends.push(lexer.state.clone());
                    lexer.state = this.before.clone();
                }
            }
        }
    }
    matches!(lexer.state, State::Code | State::Line | State::PerhapsLine)
        .then_some(Lexed { toks: lexer.toks, unsure, code })
}

/// Two characters that say something else side by side than with a space between them.
/// `None` stands for whatever a tag writes, or for what is around a macro.
pub fn joins(before: Option<char>, after: Option<char>) -> bool {
    let word = |c: Option<char>| c.is_none_or(|c| is_word(c) || "'\"`.@-/:".contains(c));
    let sign = |c: Option<char>| c.is_some_and(|c| "<>=!|:*/&~".contains(c));
    (word(before) && word(after)) || (sign(before) && sign(after))
}
