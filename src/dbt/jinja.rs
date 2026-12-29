//! The Jinja half of a dbt file: where its tags are, how they nest, and what they say.
use super::node::Node;

/// Blocks and brackets that nest deeper than this are no real model, and a component has a small
/// stack.
pub const MAX_DEPTH: usize = 60;
/// The same inside one tag, where each level takes more of the stack. The words of a deeper
/// expression are listed one by one.
const MAX_EXPRESSION_DEPTH: usize = 20;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Everything that is not Jinja.
    Text,
    /// `{{ ... }}`
    Expr,
    /// `{% ... %}`
    Tag,
    /// `{# ... #}`
    Comment,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum JKind {
    Name,
    Number,
    Str,
    Op,
}

#[derive(Clone, Copy, Debug)]
pub struct JTok {
    pub kind: JKind,
    pub start: usize,
    pub end: usize,
}

/// A run of text, or one tag. The pieces of a file cover it from end to end.
#[derive(Debug)]
pub struct Piece {
    pub kind: Kind,
    pub start: usize,
    pub end: usize,
    /// What Jinja leaves of a text once the `-` of its neighbours has eaten the space.
    pub text: (usize, usize),
    pub toks: Vec<JTok>,
    /// `-` or `+` after the opening mark, and before the closing one.
    pub marks: (Option<char>, Option<char>),
}

impl Piece {
    /// The first word of a tag: `if`, `endif`, `macro`.
    pub fn word<'a>(&self, source: &'a str) -> &'a str {
        match self.toks.first() {
            Some(tok) if self.kind == Kind::Tag && tok.kind == JKind::Name => &source[tok.start..tok.end],
            _ => "",
        }
    }

    /// `{{ config(...) }}` writes nothing, so no word touches it.
    pub fn is_config(&self, source: &str) -> bool {
        self.kind == Kind::Expr && self.toks.first().is_some_and(|tok| &source[tok.start..tok.end] == "config")
    }
}

fn word_length(rest: &str) -> usize {
    rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len())
}

/// The next token of Jinja at *at*, which is not a space.
fn token(source: &str, at: usize) -> Result<JTok, &'static str> {
    let rest = &source[at..];
    let first = rest.chars().next().ok_or("a Jinja tag does not end")?;
    let (kind, length) = if matches!(first, '\'' | '"') {
        let mut escaped = false;
        let end = rest.char_indices().skip(1).find(|(_, c)| {
            let ends = *c == first && !escaped;
            escaped = *c == '\\' && !escaped;
            ends
        });
        (JKind::Str, end.ok_or("a string in a Jinja tag does not end")?.0 + 1)
    } else if first.is_ascii_digit() {
        let mut length = word_length(rest);
        let fraction = &rest[length..];
        if fraction.starts_with('.') && fraction[1..].starts_with(|c: char| c.is_ascii_digit()) {
            length += 1 + word_length(&fraction[1..]);
        }
        (JKind::Number, length)
    } else if first.is_alphanumeric() || first == '_' {
        (JKind::Name, word_length(rest))
    } else {
        let two = ["==", "!=", "<=", ">=", "//", "**"].iter().any(|op| rest.starts_with(op));
        (JKind::Op, if two { 2 } else { first.len_utf8() })
    };
    Ok(JTok { kind, start: at, end: at + length })
}

/// Reads a tag from after its opening mark. Returns its tokens and where it ends.
fn inside(source: &str, mut at: usize, close: &str) -> Result<(Vec<JTok>, Option<char>, usize), &'static str> {
    let (mut toks, mut open) = (Vec::new(), Vec::new());
    loop {
        at += source[at..].len() - source[at..].trim_start().len();
        let rest = &source[at..];
        if open.is_empty() {
            let mark = rest.chars().next().filter(|c| matches!(c, '-' | '+'));
            if rest.starts_with(close) {
                return Ok((toks, None, at + 2));
            }
            if mark.is_some() && rest[1..].starts_with(close) {
                return Ok((toks, mark, at + 3));
            }
        }
        let tok = token(source, at)?;
        match &source[tok.start..tok.end] {
            "(" => open.push(")"),
            "[" => open.push("]"),
            "{" => open.push("}"),
            close @ (")" | "]" | "}") if open.pop() != Some(close) => {
                return Err("a bracket in a Jinja tag does not match");
            }
            _ => {}
        }
        at = tok.end;
        toks.push(tok);
    }
}

/// Splits a file into text and tags.
pub fn pieces(source: &str) -> Result<Vec<Piece>, &'static str> {
    let mut out: Vec<Piece> = Vec::new();
    let mut at = 0;
    let mut raw = false;
    while at < source.len() {
        let mut open = at;
        // `{% raw %}` keeps everything up to its end as it is.
        let found = loop {
            let Some(next) = source[open..].find('{').map(|i| open + i) else { break None };
            let kind = match source.as_bytes().get(next + 1) {
                Some(b'{') if !raw => Some(Kind::Expr),
                Some(b'%') if !raw || is_endraw(&source[next + 2..]) => Some(Kind::Tag),
                Some(b'#') if !raw => Some(Kind::Comment),
                _ => None,
            };
            match kind {
                Some(kind) => break Some((next, kind)),
                None => open = next + 1,
            }
        };
        let text_end = found.map_or(source.len(), |(next, _)| next);
        if text_end > at {
            let text = (at, text_end);
            out.push(Piece { kind: Kind::Text, start: at, end: text_end, text, toks: Vec::new(), marks: (None, None) });
        }
        let Some((start, kind)) = found else { break };
        let mut body = start + 2;
        let first = source[body..].chars().next().filter(|c| *c == '-' || (*c == '+' && kind != Kind::Expr));
        body += first.map_or(0, char::len_utf8);
        let (toks, last, end) = match kind {
            Kind::Comment => {
                let end = body + source[body..].find("#}").ok_or("a Jinja comment does not end")?;
                let last = source[body..end].chars().next_back().filter(|c| matches!(c, '-' | '+'));
                (Vec::new(), last, end + 2)
            }
            Kind::Expr => inside(source, body, "}}")?,
            _ => inside(source, body, "%}")?,
        };
        let piece = Piece { kind, start, end, text: (start, end), toks, marks: (first, last) };
        match piece.word(source) {
            "raw" => raw = true,
            "endraw" => raw = false,
            _ => {}
        }
        out.push(piece);
        at = end;
    }
    for i in 0..out.len() {
        if out[i].kind != Kind::Text {
            continue;
        }
        let (mut start, mut end) = (out[i].start, out[i].end);
        if i > 0 && out[i - 1].marks.1 == Some('-') {
            start = end - source[start..end].trim_start().len();
        }
        if out.get(i + 1).is_some_and(|next| next.marks.0 == Some('-')) {
            end = start + source[start..end].trim_end().len();
        }
        out[i].text = (start, end);
    }
    Ok(out)
}

fn is_endraw(rest: &str) -> bool {
    let rest = rest.trim_start_matches(['-', '+']).trim_start();
    rest.strip_prefix("endraw").is_some_and(|rest| rest.trim_start().trim_start_matches(['-', '+']).starts_with("%}"))
}

/// A tag with an end, and the branches in between.
#[derive(Clone, Debug, Default)]
pub struct Block {
    pub name: String,
    pub open: usize,
    /// `elif` and `else`
    pub middle: Vec<usize>,
    pub has_else: bool,
    pub close: usize,
}

impl Block {
    /// The text inside is not written here, but kept for somewhere else.
    pub fn captures(&self) -> bool {
        !matches!(self.name.as_str(), "if" | "for" | "raw" | "with" | "autoescape")
    }

    /// What stands here in the end is made by a macro or a filter.
    pub fn writes_unknown(&self) -> bool {
        matches!(self.name.as_str(), "call" | "filter" | "block")
    }
}

/// How the tags of a file nest.
pub struct Nesting {
    pub blocks: Vec<Block>,
    /// For each piece, the block that it opens, divides or closes.
    pub block_of: Vec<Option<usize>>,
}

/// Tags that stand alone.
const SINGLE: &[&str] = &["do", "include", "import", "from", "extends", "break", "continue", "debug", "return", "log"];
/// Tags that have an end, in Jinja and in dbt.
const PAIRED: &[&str] = &[
    "if", "for", "macro", "call", "filter", "block", "with", "autoescape", "raw", "snapshot", "test", "data_test",
    "materialization", "docs", "trans",
];

/// `{% ##### %}`, a line between two macros. Its words are read as they are.
fn is_note(piece: &Piece, source: &str) -> bool {
    piece.toks.first().is_some_and(|tok| &source[tok.start..tok.end] == "#")
}

/// `{% set a = 1 %}` stands alone and `{% set a %}...{% endset %}` does not.
fn assigns(piece: &Piece, source: &str) -> bool {
    let mut depth = 0;
    piece.toks.iter().any(|tok| {
        match &source[tok.start..tok.end] {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            "=" => return depth == 0,
            _ => {}
        }
        false
    })
}

impl Nesting {
    pub fn of(pieces: &[Piece], source: &str) -> Result<Self, &'static str> {
        let mut nesting = Self { blocks: Vec::new(), block_of: vec![None; pieces.len()] };
        let mut open: Vec<usize> = Vec::new();
        for (at, piece) in pieces.iter().enumerate().filter(|(_, piece)| piece.kind == Kind::Tag) {
            let word = piece.word(source);
            if PAIRED.contains(&word) || (word == "set" && !assigns(piece, source)) {
                if open.len() >= MAX_DEPTH {
                    return Err("Jinja blocks nest too deeply");
                }
                open.push(nesting.blocks.len());
                nesting.block_of[at] = Some(nesting.blocks.len());
                nesting.blocks.push(Block { name: word.to_owned(), open: at, ..Block::default() });
            } else if word == "elif" || word == "else" {
                let block = *open.last().ok_or("a Jinja else has no if")?;
                let name = nesting.blocks[block].name.as_str();
                if name != "if" && !(name == "for" && word == "else") {
                    return Err("a Jinja else has no if");
                }
                if nesting.blocks[block].has_else {
                    return Err("a Jinja block has a branch after its else");
                }
                nesting.blocks[block].has_else = word == "else";
                nesting.blocks[block].middle.push(at);
                nesting.block_of[at] = Some(block);
            } else if let Some(name) = word.strip_prefix("end") {
                let block = open.pop().ok_or("a Jinja end tag closes nothing")?;
                if nesting.blocks[block].name != name {
                    return Err("a Jinja end tag closes another block");
                }
                nesting.blocks[block].close = at;
                nesting.block_of[at] = Some(block);
            } else if word != "set" && !SINGLE.contains(&word) && !is_note(piece, source) {
                return Err("unknown Jinja tag");
            }
        }
        if open.is_empty() { Ok(nesting) } else { Err("a Jinja block does not end") }
    }

    /// Where a walk through what is rendered can go from piece *at*. A walk reaches an `elif` or an
    /// `else` either from the branch before, which ends there, or by *skipping* that branch.
    /// [`Nesting::unknown`] stands for "whatever is around it": the text of a macro is used
    /// somewhere else.
    pub fn next(&self, at: usize, skipping: bool) -> Vec<(usize, bool)> {
        let Some(block) = self.block_of[at].map(|block| &self.blocks[block]) else { return vec![(at + 1, false)] };
        let (body, after) = ((at + 1, false), (block.close + 1, false));
        let branch = block.middle.iter().position(|middle| *middle == at);
        match block.name.as_str() {
            "if" if at == block.close || (branch.is_some() && !skipping) => vec![after],
            "if" => match block.middle.get(branch.map_or(0, |branch| branch + 1)) {
                Some(other) => vec![body, (*other, true)],
                None if branch.is_some() && block.has_else => vec![body],
                None => vec![body, after],
            },
            // The `else` of a loop runs when the loop had nothing to do.
            "for" => {
                let start = (block.open + 1, false);
                match branch {
                    Some(_) if skipping => vec![body],
                    None if at == block.open => vec![body, block.middle.first().map_or(after, |other| (*other, true))],
                    Some(_) => vec![start, after],
                    None if block.middle.is_empty() => vec![start, after],
                    None => vec![after],
                }
            }
            "raw" | "with" | "autoescape" => vec![body],
            _ if at == block.open && !block.writes_unknown() => vec![after],
            _ => vec![(self.unknown(), false)],
        }
    }

    /// No piece has this number. The one before it is the end of the file.
    pub fn unknown(&self) -> usize {
        self.block_of.len() + 1
    }
}

/// The nodes of what a tag says.
struct Parser<'a> {
    source: &'a str,
    toks: &'a [JTok],
    at: usize,
    depth: usize,
}

/// `'a'` and `"a"` are the same string. The first is how both are written here.
fn string_label(text: &str) -> String {
    match text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
        Some(inner) if !inner.contains(['\'', '\\']) => format!("'{inner}'"),
        _ => text.to_owned(),
    }
}

pub fn leaf(source: &str, tok: &JTok) -> Node {
    let text = &source[tok.start..tok.end];
    let (kind, label) = match tok.kind {
        JKind::Name => ("jinja_name", text.to_owned()),
        JKind::Number => ("jinja_number", text.to_owned()),
        JKind::Str => ("jinja_string", string_label(text)),
        JKind::Op => ("operator", text.to_owned()),
    };
    Node::leaf(kind, label, tok.start, tok.end)
}

/// What *toks* say, as a tree. Tokens that make no expression are listed as they are, so nothing
/// is lost: Jinja has extensions, and this reader has a limit of depth.
pub fn expression(source: &str, toks: &[JTok]) -> Vec<Node> {
    if toks.is_empty() {
        return Vec::new();
    }
    let mut parser = Parser { source, toks, at: 0, depth: 0 };
    match parser.tuple() {
        Some(node) if parser.at == toks.len() => vec![node],
        _ => toks.iter().map(|tok| leaf(source, tok)).collect(),
    }
}

/// The parameters of a macro: `(a, b=1)`. As in [`expression`], nothing is lost.
pub fn parameters(source: &str, toks: &[JTok]) -> Vec<Node> {
    let mut parser = Parser { source, toks, at: 0, depth: 0 };
    let read = |parser: &mut Parser| -> Option<Vec<Node>> {
        parser.take("(")?;
        let mut out = Vec::new();
        while parser.take(")").is_none() {
            let name = *parser.name()?;
            let default = if parser.take("=").is_some() { vec![parser.ternary()?] } else { Vec::new() };
            let end = default.last().map_or(name.end, |node| node.end);
            out.push(Node::new("jinja_parameter", source[name.start..name.end].to_owned(), name.start, end, default));
            if parser.take(",").is_none() && parser.peek() != ")" {
                return None;
            }
        }
        Some(out)
    };
    match read(&mut parser) {
        Some(out) if parser.at == toks.len() => out,
        _ => toks.iter().map(|tok| leaf(source, tok)).collect(),
    }
}

/// The lowest precedence first. `not` and the tests and filters are handled apart.
const BINARY: &[&[&str]] = &[
    &["or"],
    &["and"],
    &["==", "!=", "<", ">", "<=", ">=", "in", "not in"],
    &["+", "-"],
    &["~"],
    &["*", "/", "//", "%"],
    &["**"],
];
/// Where `not` stands among them: looser than a comparison.
const NOT_LEVEL: usize = 2;

impl<'a> Parser<'a> {
    fn text(&self, at: usize) -> &'a str {
        self.toks.get(at).filter(|tok| tok.kind != JKind::Str).map_or("", |tok| &self.source[tok.start..tok.end])
    }

    fn peek(&self) -> &'a str {
        self.text(self.at)
    }

    fn take(&mut self, text: &str) -> Option<&'a JTok> {
        let toks = self.toks;
        (self.peek() == text).then(|| {
            self.at += 1;
            &toks[self.at - 1]
        })
    }

    fn name(&mut self) -> Option<&'a JTok> {
        let toks = self.toks;
        let tok = toks.get(self.at).filter(|tok| tok.kind == JKind::Name)?;
        self.at += 1;
        Some(tok)
    }

    /// `a, b` without brackets
    fn tuple(&mut self) -> Option<Node> {
        let first = self.ternary()?;
        if self.peek() != "," {
            return Some(first);
        }
        let mut parts = vec![first];
        while self.take(",").is_some() {
            if self.at == self.toks.len() {
                break;
            }
            parts.push(self.ternary()?);
        }
        let (start, end) = (parts[0].start, self.toks[self.at - 1].end);
        Some(Node::new("jinja_tuple", String::new(), start, end, parts))
    }

    fn ternary(&mut self) -> Option<Node> {
        self.depth += 1;
        if self.depth > MAX_EXPRESSION_DEPTH {
            return None;
        }
        let value = self.binary(0)?;
        let node = if self.take("if").is_some() {
            let condition = self.binary(0)?;
            let mut parts = vec![value, Node::wrap("jinja_condition", vec![condition])];
            if self.take("else").is_some() {
                parts.push(Node::wrap("jinja_else", vec![self.ternary()?]));
            }
            let (start, end) = (parts[0].start, parts[parts.len() - 1].end);
            Node::new("jinja_choice", String::new(), start, end, parts)
        } else {
            value
        };
        self.depth -= 1;
        Some(node)
    }

    fn operator(&mut self, level: usize) -> Option<Node> {
        let (first, second) = (self.peek(), self.text(self.at + 1));
        let words = if first == "not" && second == "in" { 2 } else { 1 };
        let label = if words == 2 { "not in" } else { first };
        if !BINARY[level].contains(&label) {
            return None;
        }
        let (start, end) = (self.toks[self.at].start, self.toks[self.at + words - 1].end);
        self.at += words;
        Some(Node::leaf("operator", label.to_owned(), start, end))
    }

    fn binary(&mut self, level: usize) -> Option<Node> {
        if level == BINARY.len() {
            return self.unary();
        }
        if level == NOT_LEVEL && self.peek() == "not" {
            self.depth += 1;
            if self.depth > MAX_EXPRESSION_DEPTH {
                return None;
            }
            let not = *self.take("not")?;
            let value = self.binary(level)?;
            self.depth -= 1;
            let end = value.end;
            return Some(Node::new("jinja_not", "not".to_owned(), not.start, end, vec![value]));
        }
        let mut parts = vec![self.binary(level + 1)?];
        while let Some(operator) = self.operator(level) {
            parts.push(operator);
            parts.push(self.binary(level + 1)?);
        }
        if parts.len() == 1 {
            return parts.pop();
        }
        Some(Node::wrap("jinja_operation", parts))
    }

    fn unary(&mut self) -> Option<Node> {
        if let Some(sign) = self.take("-").or_else(|| self.take("+")) {
            self.depth += 1;
            if self.depth > MAX_EXPRESSION_DEPTH {
                return None;
            }
            let sign = leaf(self.source, sign);
            let value = self.unary()?;
            self.depth -= 1;
            return Some(Node::wrap("jinja_operation", vec![sign, value]));
        }
        let value = self.primary()?;
        self.postfix(value)
    }

    fn primary(&mut self) -> Option<Node> {
        let toks = self.toks;
        let tok = toks.get(self.at)?;
        let text = &self.source[tok.start..tok.end];
        if tok.kind != JKind::Op {
            if tok.kind == JKind::Name && ["if", "else", "and", "or", "not", "in", "is"].contains(&text) {
                return None;
            }
            self.at += 1;
            // `'a' 'b'` is one string.
            let mut parts = vec![leaf(self.source, tok)];
            while tok.kind == JKind::Str && toks.get(self.at).is_some_and(|next| next.kind == JKind::Str) {
                parts.push(leaf(self.source, &toks[self.at]));
                self.at += 1;
            }
            return if parts.len() == 1 { parts.pop() } else { Some(Node::wrap("jinja_strings", parts)) };
        }
        self.at += 1;
        let (kind, close) = match text {
            "(" => ("jinja_parentheses", ")"),
            "[" => ("jinja_list", "]"),
            "{" => ("jinja_dict", "}"),
            _ => return None,
        };
        let (mut parts, mut commas) = (Vec::new(), 0);
        let end = loop {
            if let Some(end) = self.take(close) {
                break end.end;
            }
            let value = self.ternary()?;
            if text == "{" {
                self.take(":")?;
                let name = value.children.is_empty().then(|| value.label.clone()).unwrap_or_default();
                parts.push(Node::wrap("jinja_pair", vec![value, self.ternary()?]).labelled(name));
            } else {
                parts.push(value);
            }
            if self.take(",").is_some() {
                commas += 1;
            } else if self.peek() != close {
                return None;
            }
        };
        // `(a)` is `a`, and `(a,)` is a list. In the other brackets the last comma says nothing.
        let node = Node::new(kind, String::new(), tok.start, end, parts);
        Some(if text == "(" && commas > 0 { node.owning("tuple") } else { node })
    }

    fn arguments(&mut self) -> Option<(Vec<Node>, usize)> {
        let mut parts = Vec::new();
        loop {
            if let Some(end) = self.take(")") {
                return Some((parts, end.end));
            }
            let start = self.toks.get(self.at)?.start;
            let stars = ["*", "**"].into_iter().find(|stars| self.take(stars).is_some());
            if stars.is_none() && self.text(self.at + 1) == "=" {
                let name = self.name()?;
                self.at += 1;
                let value = self.ternary()?;
                let label = self.source[name.start..name.end].to_owned();
                let end = value.end;
                parts.push(Node::new("jinja_argument", label, start, end, vec![value]));
            } else {
                let value = self.ternary()?;
                parts.push(match stars {
                    Some(stars) => {
                        let end = value.end;
                        Node::new("jinja_argument", stars.to_owned(), start, end, vec![value])
                    }
                    None => value,
                });
            }
            if self.take(",").is_none() && self.peek() != ")" {
                return None;
            }
        }
    }

    fn postfix(&mut self, mut value: Node) -> Option<Node> {
        for _ in 0..MAX_EXPRESSION_DEPTH {
            let start = value.start;
            if self.take(".").is_some() {
                let tok = self.toks.get(self.at).filter(|tok| tok.kind != JKind::Str && tok.kind != JKind::Op)?;
                self.at += 1;
                let name = &self.source[tok.start..tok.end];
                // `dbt_utils.star` is one name.
                value = if value.kind == "jinja_name" {
                    Node::leaf("jinja_name", format!("{}.{name}", value.label), start, tok.end)
                } else {
                    let name = Node::leaf("jinja_name", name.to_owned(), tok.start, tok.end);
                    Node::new("jinja_attribute", name.label.clone(), start, tok.end, vec![value, name])
                };
            } else if self.take("(").is_some() {
                let (mut parts, end) = self.arguments()?;
                let named = value.kind == "jinja_name";
                let label = if named { value.label.clone() } else { String::new() };
                if !named {
                    parts.insert(0, Node::wrap("jinja_callee", vec![value]));
                }
                value = Node::new("jinja_call", label, start, end, parts);
            } else if self.take("[").is_some() {
                let mut parts = vec![value];
                let mut end = None;
                while end.is_none() {
                    end = self.take("]").map(|tok| tok.end);
                    if end.is_none() {
                        parts.push(match self.take(":").or_else(|| self.take(",")) {
                            Some(sign) => leaf(self.source, sign),
                            None => self.ternary()?,
                        });
                    }
                }
                value = Node::new("jinja_index", String::new(), start, end?, parts);
            } else if self.take("|").is_some() {
                value = self.named("jinja_filter", value)?;
            } else if self.take("is").is_some() {
                let not = self.take("not").map(|tok| leaf(self.source, tok));
                value = self.named("jinja_test", value)?;
                if let Some(not) = not {
                    value.children.insert(1, not);
                }
            } else {
                return Some(value);
            }
        }
        None
    }

    /// A filter or a test after *value*: `x | default('a')`, `x is divisibleby 3`
    fn named(&mut self, kind: &'static str, value: Node) -> Option<Node> {
        let tok = self.name()?;
        let (start, mut end) = (value.start, tok.end);
        let mut label = self.source[tok.start..tok.end].to_owned();
        while self.take(".").is_some() {
            let tok = self.name()?;
            label = format!("{label}.{}", &self.source[tok.start..tok.end]);
            end = tok.end;
        }
        let mut parts = vec![value];
        if self.take("(").is_some() {
            let (arguments, close) = self.arguments()?;
            parts.extend(arguments);
            end = close;
        } else if kind == "jinja_test"
            && self.toks.get(self.at).is_some_and(|tok| {
                let text = &self.source[tok.start..tok.end];
                tok.kind != JKind::Op && !["if", "else", "and", "or", "not", "in", "is"].contains(&text)
            })
        {
            let argument = self.primary()?;
            end = argument.end;
            parts.push(argument);
        }
        Some(Node::new(kind, label, start, end, parts))
    }
}
