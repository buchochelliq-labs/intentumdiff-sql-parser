//! SQL with Jinja in it, as dbt models and macros are written.
//!
//! No SQL grammar can read such a file: a branch may hold half a clause, and both branches of an
//! `if` stand one after the other. Taking the tags out loses them, and putting names in their
//! place gives SQL that nobody wrote. So this reader takes Jinja and SQL together, and gives a
//! shape to every token without asking whether the SQL is right.
//!
//! What it must not do is lose a difference. Each hash covers all tokens of its node, so two files
//! with one hash have the same tokens in the same order. Left out are only layout, comments that
//! no tag can end, the letter case of SQL keywords, and a few words that say nothing
//! (`INNER`, `ASC`, the `AS` of a name). A space beside a tag counts where two words would touch
//! without it.
mod build;
mod jinja;
mod lexer;
mod node;

use jinja::{Kind, Nesting};
use lexer::Rules;
use node::{Lines, Node};

pub const LANGUAGE: &str = "dbt-sql";

/// Whether a file is written for dbt: Jinja stands in its code, where no SQL has a `{{`, `{%` or
/// `{#`, or a comment has a `{{ ref(...) }}`. dbt runs that one too, and people write it to say
/// what a model depends on.
///
/// Databases differ in whether `'\\'` is a whole string. Only what is true both ways counts here:
/// taking the text of a string for a tag would send ordinary SQL to this reader.
pub fn is_template(source: &str) -> bool {
    has_tag(source, false) && (!source.contains('\\') || has_tag(source, true))
}

fn has_tag(source: &str, escapes: bool) -> bool {
    let refers = |comment: &str| {
        comment.split("{{").skip(1).any(|rest| {
            let rest = rest.trim_start_matches('-').trim_start();
            let rest = rest.strip_prefix("ref").or_else(|| rest.strip_prefix("source"));
            rest.is_some_and(|rest| rest.trim_start().starts_with('('))
        })
    };
    let mut at = 0;
    while let Some(first) = source[at..].chars().next() {
        let rest = &source[at..];
        let skip = |open: usize, close: &str| rest[open..].find(close).map_or(rest.len(), |end| open + end + close.len());
        let comment = if rest.starts_with("--") {
            skip(2, "\n")
        } else if rest.starts_with("/*") {
            skip(2, "*/")
        } else {
            0
        };
        if refers(&rest[..comment]) {
            return true;
        }
        at += match first {
            _ if comment > 0 => comment,
            '{' if rest[1..].starts_with(['{', '%', '#']) => return true,
            '\'' | '"' | '`' if escapes => {
                let mut escaped = false;
                let end = rest.char_indices().skip(1).find(|(_, c)| {
                    let ends = *c == first && !escaped;
                    escaped = *c == '\\' && !escaped;
                    ends
                });
                end.map_or(rest.len(), |(end, _)| end + 1)
            }
            '\'' | '"' | '`' => skip(1, &first.to_string()),
            '$' if !source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '$') => {
                // `$$` or `$name$`, but not the parameter `$1`
                let name = rest[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(rest.len(), |end| end + 1);
                let is_quote = rest[name..].starts_with('$') && !rest[1..].starts_with(|c: char| c.is_ascii_digit());
                if is_quote { skip(name + 1, &rest[..=name]) } else { 1 }
            }
            _ => first.len_utf8(),
        };
    }
    false
}

/// The review tree under one set of rules for quotes. `None` when a string does not end.
fn read(source: &str, pieces: &[jinja::Piece], nesting: &Nesting, rules: Rules) -> Option<Result<Node, &'static str>> {
    let lexed = lexer::lex(source, pieces, nesting, rules)?;
    let children = match (build::Builder { source, pieces, nesting, lexed: &lexed }).file() {
        Ok(children) => children,
        Err(error) => return Some(Err(error)),
    };
    let mut root = Node::new("program", String::new(), 0, source.len(), children);
    if lexed.unsure {
        // The tokens do not say what is a comment here. The lines do.
        for piece in pieces.iter().filter(|piece| piece.kind != Kind::Comment) {
            for line in source[piece.text.0..piece.text.1].split_inclusive('\n') {
                root.own.push_str(&line.split_whitespace().collect::<Vec<_>>().join(" "));
                root.own.push_str(if line.ends_with('\n') { "\n" } else { " " });
            }
        }
    }
    Some(Ok(root))
}

fn tree(source: &str) -> Result<Node, &'static str> {
    let pieces = jinja::pieces(source)?;
    let nesting = Nesting::of(&pieces, source)?;
    // Databases differ in what `\'` and `'''` are, and nothing in the file says which one it is
    // for. The first way to read it gives the tree, and the others count too.
    let mut ways = vec![Rules { backslash: true, triple: false }];
    if ["\\'", "\\\""].iter().any(|mark| source.contains(mark)) {
        ways.push(Rules { backslash: false, triple: false });
    }
    if source.contains("'''") {
        ways.push(Rules { backslash: true, triple: true });
    }
    let mut trees = Vec::new();
    for rules in ways {
        trees.extend(read(source, &pieces, &nesting, rules).transpose()?);
    }
    let mut trees = trees.into_iter();
    let mut first = trees.next().ok_or("a string or a comment does not end")?;
    let lines = Lines::of(source);
    for other in trees {
        let (own, other) = (first.export("0", &lines).structural_hash, other.export("0", &lines).structural_hash);
        if own != other {
            first.own.push_str(&other);
        }
    }
    Ok(first)
}

/// The tree as JSON, or the error envelope.
pub fn process(source: &str) -> String {
    tree(source)
        .and_then(|root| serde_json::to_string(&root.export("0", &Lines::of(source))).map_err(|_| "the tree cannot be written"))
        .unwrap_or_else(|error| serde_json::json!({ "error": error }).to_string())
}

#[cfg(test)]
mod tests;
