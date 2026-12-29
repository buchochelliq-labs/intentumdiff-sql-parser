//! The review tree of a dbt file.
//!
//! This does not check the SQL. It gives the tokens a shape: blocks and brackets, then the clauses
//! of a query, then the items of a clause. A token that fits nowhere stays where it is, so half a
//! clause in a branch is read like any other text, and no word is without a node.
use super::jinja::{self, JKind, JTok, Kind, Nesting, Piece, MAX_DEPTH};
use super::lexer::{joins, Lexed, Tok, K};
use super::node::Node;

/// Words of SQL, whose letter case says nothing. Those that are common as names are left out.
const KEYWORDS: &[&str] = &[
    "ALL", "AND", "ANY", "AS", "ASC", "BETWEEN", "BY", "CASE", "CROSS", "DESC", "DISTINCT", "ELSE", "END", "EXCEPT", "EXISTS",
    "FALSE", "FROM", "FULL", "GROUP", "HAVING", "ILIKE", "IN", "INNER", "INTERSECT", "INTO", "IS", "JOIN", "LATERAL",
    "LIKE", "LIMIT", "NATURAL", "NOT", "NULL", "NULLS", "ON", "OR", "ORDER", "OUTER", "OVER", "PARTITION", "QUALIFY",
    "SELECT", "THEN", "TRUE", "UNION", "USING", "WHEN", "WHERE", "WITH",
];

/// Functions whose name no mainstream dialect compares by letter case. The list of the engine.
const STANDARD_FUNCTIONS: &[&str] = &[
    "ABS", "AVG", "CAST", "CEIL", "CEILING", "COALESCE", "CONCAT", "COUNT", "CURRENT_DATE", "CURRENT_TIMESTAMP",
    "DATE_TRUNC", "DENSE_RANK", "EXTRACT", "FIRST_VALUE", "FLOOR", "GREATEST", "LAG", "LAST_VALUE", "LEAD", "LEAST",
    "LENGTH", "LOWER", "MAX", "MIN", "NOW", "NTILE", "NULLIF", "RANK", "REPLACE", "ROUND", "ROW_NUMBER", "SUBSTRING",
    "SUM", "TRIM", "UPPER",
];

/// Labels made of several words are cut here. The hash has the words themselves.
const MAX_LABEL_CHARS: usize = 60;

enum Item {
    Tok(usize),
    /// Brackets with what is in them.
    Group { open: usize, close: usize, items: Vec<Item> },
    /// A string with a tag in it.
    Quote { open: usize, close: usize, items: Vec<Item> },
    /// The branches of a block, each with the token of the tag that starts it.
    Block { branches: Vec<(usize, Vec<Item>)>, close: usize },
}

/// What a list of items is part of.
#[derive(Clone, Copy, PartialEq)]
enum In {
    File,
    With,
    Select,
    /// The tables of `FROM` and `JOIN`
    Tables,
    /// `WHERE`, `ON` and the like
    Condition,
    Order,
    Arguments,
    Other,
}

struct Clause {
    kind: &'static str,
    label: String,
    words: usize,
    content: In,
}

pub struct Builder<'a> {
    pub source: &'a str,
    pub pieces: &'a [Piece],
    pub nesting: &'a Nesting,
    pub lexed: &'a Lexed,
}

fn flat(nodes: &[Node]) -> String {
    fn words(nodes: &[Node], out: &mut String) {
        for node in nodes {
            if out.chars().count() > MAX_LABEL_CHARS {
                return;
            }
            if !node.label.is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(&node.label);
            }
            words(&node.children, out);
        }
    }
    let mut out = String::new();
    words(nodes, &mut out);
    if out.chars().count() > MAX_LABEL_CHARS {
        out = out.chars().take(MAX_LABEL_CHARS).chain(['…']).collect();
    }
    out
}

impl<'a> Builder<'a> {
    pub fn file(&self) -> Result<Vec<Node>, &'static str> {
        let mut at = 0;
        let items = self.items(&mut at, 0)?;
        Ok(self.clauses(&items, In::File, true))
    }

    // ── Brackets and blocks ────────────────────────────────────────────────────────────────

    /// The items up to the tag that ends this branch. A bracket or a string that does not close
    /// in its own branch is left as a sign among the others.
    fn items(&self, at: &mut usize, depth: usize) -> Result<Vec<Item>, &'static str> {
        let toks = &self.lexed.toks;
        let mut stack: Vec<(usize, Vec<Item>)> = vec![(usize::MAX, Vec::new())];
        while let Some(tok) = toks.get(*at) {
            if depth + stack.len() > MAX_DEPTH {
                return Err("the file nests too deeply");
            }
            let here = *at;
            let mut item = Item::Tok(here);
            match tok.kind {
                K::Open | K::QuoteOpen => {
                    stack.push((here, Vec::new()));
                    *at += 1;
                    continue;
                }
                K::Close | K::QuoteClose => {
                    if let Some(open) = (1..stack.len()).rev().find(|open| self.matches(stack[*open].0, here)) {
                        spill(&mut stack, open + 1);
                        if let Some((open, items)) = stack.pop() {
                            let close = here;
                            item = if tok.kind == K::Close {
                                Item::Group { open, close, items }
                            } else {
                                Item::Quote { open, close, items }
                            };
                        }
                    }
                }
                K::Tag => {
                    if let Some(block) = self.nesting.block_of[tok.piece].map(|block| &self.nesting.blocks[block]) {
                        if tok.piece != block.open {
                            break;
                        }
                        let mut branches = Vec::new();
                        let mut tag = here;
                        while toks[tag].piece != block.close {
                            *at = tag + 1;
                            branches.push((tag, self.items(at, depth + stack.len())?));
                            tag = *at;
                            if tag >= toks.len() {
                                return Err("a Jinja block does not end");
                            }
                        }
                        item = Item::Block { branches, close: tag };
                    }
                }
                _ => {}
            }
            if let Some((_, items)) = stack.last_mut() {
                items.push(item);
            }
            *at += 1;
        }
        spill(&mut stack, 1);
        Ok(stack.pop().map(|(_, items)| items).unwrap_or_default())
    }

    fn matches(&self, open: usize, close: usize) -> bool {
        let (open, close) = (self.text(open), self.text(close));
        matches!((open, close), ("(", ")") | ("[", "]") | ("{", "}")) || (open == close && open != "(")
    }

    // ── Looking at items ───────────────────────────────────────────────────────────────────

    fn text(&self, tok: usize) -> &'a str {
        let tok = &self.lexed.toks[tok];
        &self.source[tok.start..tok.end]
    }

    fn kind(&self, item: &Item) -> Option<K> {
        match item {
            Item::Tok(tok) => Some(self.lexed.toks[*tok].kind),
            _ => None,
        }
    }

    fn is(&self, items: &[Item], at: usize, kind: K) -> bool {
        items.get(at).is_some_and(|item| self.kind(item) == Some(kind))
    }

    fn is_op(&self, items: &[Item], at: usize, op: &str) -> bool {
        matches!(items.get(at), Some(Item::Tok(tok)) if self.lexed.toks[*tok].kind == K::Op && self.text(*tok) == op)
    }

    fn first(&self, item: &Item) -> &'a Tok {
        match item {
            Item::Tok(tok) | Item::Group { open: tok, .. } | Item::Quote { open: tok, .. } => &self.lexed.toks[*tok],
            Item::Block { branches, close } => &self.lexed.toks[branches.first().map_or(*close, |branch| branch.0)],
        }
    }

    fn last(&self, item: &Item) -> &'a Tok {
        match item {
            Item::Tok(tok) => &self.lexed.toks[*tok],
            Item::Group { close, .. } | Item::Quote { close, .. } | Item::Block { close, .. } => &self.lexed.toks[*close],
        }
    }

    /// The word at *at* in capitals, or nothing when a name or a tag is part of it.
    fn word(&self, items: &[Item], at: usize) -> String {
        let Some(Item::Tok(tok)) = items.get(at) else { return String::new() };
        let is_part = |at: usize, next: bool| {
            let neighbour = if next { items.get(at + 1) } else { at.checked_sub(1).and_then(|at| items.get(at)) };
            let Some(item) = neighbour else { return false };
            let touches = !if next { self.first(item) } else { self.first(&items[at]) }.spaced;
            (touches && matches!(self.kind(item), Some(K::Expr | K::Word)))
                || (!next && matches!(item, Item::Tok(dot) if self.text(*dot) == "."))
        };
        if self.lexed.toks[*tok].kind != K::Word || is_part(at, false) || is_part(at, true) {
            return String::new();
        }
        self.text(*tok).to_ascii_uppercase()
    }

    /// Something that stands outside the SQL around it: a tag, or an expression in a comment.
    fn is_aside(&self, item: &Item) -> bool {
        match item {
            Item::Tok(tok) => {
                let tok = &self.lexed.toks[*tok];
                tok.kind == K::Tag || tok.kind == K::Note || tok.commented
            }
            Item::Block { branches, .. } => {
                let first = branches.first().map(|(tag, _)| &self.lexed.toks[*tag]);
                first.is_some_and(|tag| {
                    tag.commented || !matches!(self.pieces[tag.piece].word(self.source), "if" | "for" | "raw")
                }) || branches.iter().all(|(_, items)| items.iter().all(|item| self.is_aside(item)))
            }
            _ => false,
        }
    }

    fn ends_with_comma(&self, items: &[Item]) -> bool {
        match items.iter().rev().find(|item| !self.is_aside(item)) {
            Some(Item::Block { branches, .. }) => branches.iter().any(|(_, items)| self.ends_with_comma(items)),
            Some(item) => self.kind(item) == Some(K::Comma),
            None => false,
        }
    }

    fn starts_with_comma(&self, items: &[Item]) -> bool {
        match items.iter().find(|item| !self.is_aside(item)) {
            Some(Item::Block { branches, .. }) => branches.iter().any(|(_, items)| self.starts_with_comma(items)),
            Some(item) => self.kind(item) == Some(K::Comma),
            None => false,
        }
    }

    /// Whether a branch starts or ends with `AND` or `OR`.
    fn joins_conditions(&self, items: &[Item]) -> bool {
        let is_join = |at: usize| matches!(self.word(items, at).as_str(), "AND" | "OR");
        !items.is_empty() && (is_join(0) || is_join(items.len() - 1))
    }

    /// Whether a block holds whole clauses: `{% if a %} where b {% endif %}`.
    fn has_clause(&self, items: &[Item], from: bool) -> bool {
        match items.iter().position(|item| !self.is_aside(item)) {
            Some(at) => match &items[at] {
                Item::Block { branches, .. } => branches.iter().any(|(_, items)| self.has_clause(items, from)),
                _ => self.clause(&items[at..], 0, from).is_some(),
            },
            None => false,
        }
    }

    /// The clause that starts at *at*. *from*: a `FROM` here is that of a query, and not that of
    /// `extract(day from a)`.
    fn clause(&self, items: &[Item], at: usize, from: bool) -> Option<Clause> {
        let word = |offset: usize| self.word(items, at + offset);
        let first = word(0);
        if first.is_empty() {
            return None;
        }
        let before = if at == 0 { String::new() } else { self.word(items, at - 1) };
        if before == "AS" {
            return None;
        }
        let some = |kind, words: usize, content| {
            let label = (0..words).map(word).collect::<Vec<_>>().join(" ");
            Some(Clause { kind, label, words, content })
        };
        let is_first = at == 0 || self.is_aside(&items[at - 1]) || matches!(self.kind(&items[at - 1]), Some(K::Semicolon | K::Expr))
            || matches!(items[at - 1], Item::Block { .. });
        match first.as_str() {
            "WITH" if is_first => some("with", if word(1) == "RECURSIVE" { 2 } else { 1 }, In::With),
            "SELECT" => some("select", 1, In::Select),
            "FROM" if from && before != "DISTINCT" => some("from", 1, In::Tables),
            "WHERE" => some("where", 1, In::Condition),
            "HAVING" => some("having", 1, In::Condition),
            "QUALIFY" => some("qualify", 1, In::Condition),
            "GROUP" if word(1) == "BY" => some("group_by", 2, In::Other),
            "ORDER" if word(1) == "BY" => some("order_by", 2, In::Order),
            "PARTITION" | "CLUSTER" | "DISTRIBUTE" | "SORT" if word(1) == "BY" => some("partition_by", 2, In::Other),
            "LIMIT" if at > 0 && !self.is(items, at - 1, K::Comma) => some("limit", 1, In::Other),
            "UNION" | "INTERSECT" | "EXCEPT" | "MINUS" => {
                let follows = word(1);
                let all = matches!(follows.as_str(), "ALL" | "DISTINCT");
                let is_columns = at > 0 && (self.is_op(items, at - 1, "*") || self.is(items, at - 1, K::Expr) && matches!(items.get(at + 1), Some(Item::Group { .. })));
                let ends = at + 1 == items.len() || matches!(items[at + 1], Item::Group { .. }) || self.is_aside(&items[at + 1]);
                let ends = ends || self.is(items, at + 1, K::Expr) || matches!(items[at + 1], Item::Block { .. });
                if is_columns || !(all || ends || matches!(follows.as_str(), "SELECT" | "WITH" | "FROM")) {
                    return None;
                }
                some("set_operation", if all { 2 } else { 1 }, In::Other)
            }
            "SET" if before == "UPDATE" || (at > 1 && self.word(items, 0) == "UPDATE") => some("set", 1, In::Other),
            "CREATE" | "INSERT" | "UPDATE" | "DELETE" | "MERGE" | "ALTER" | "DROP" | "TRUNCATE" | "GRANT" | "COPY" | "CALL"
                if is_first && !matches!(items.get(at + 1), None | Some(Item::Group { .. })) && !self.is(items, at + 1, K::Comma) =>
            {
                some("command", 1, In::Other)
            }
            "JOIN" | "NATURAL" | "INNER" | "LEFT" | "RIGHT" | "FULL" | "CROSS" | "OUTER" | "SEMI" | "ANTI" | "ASOF" | "LATERAL" => {
                let words = (0..4).find(|offset| word(*offset) == "JOIN");
                let known = ["NATURAL", "INNER", "LEFT", "RIGHT", "FULL", "CROSS", "OUTER", "SEMI", "ANTI", "ASOF"];
                let words = words.filter(|words| (0..*words).all(|offset| known.contains(&word(offset).as_str())));
                if words.is_none() && first == "LATERAL" && word(1) == "VIEW" {
                    return some("join", 2, In::Tables);
                }
                let words = words? + 1;
                let sided = (0..words).any(|offset| matches!(word(offset).as_str(), "LEFT" | "RIGHT" | "FULL"));
                // `INNER JOIN` is `JOIN`, and `LEFT OUTER JOIN` is `LEFT JOIN`.
                let label = (0..words).map(word).filter(|word| word != "INNER" && !(sided && word == "OUTER"));
                let label = label.collect::<Vec<_>>().join(" ");
                Some(Clause { kind: "join", label, words, content: In::Tables })
            }
            _ => None,
        }
    }

    // ── Clauses and items ──────────────────────────────────────────────────────────────────

    fn clauses(&self, items: &[Item], context: In, from: bool) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut start = 0;
        let mut open: Option<Clause> = None;
        let mut at = 0;
        let close = |open: &mut Option<Clause>, start: usize, end: usize, out: &mut Vec<Node>| {
            let content = &items[start..end];
            match open.take() {
                Some(clause) => out.push(self.clause_node(items, start, end, clause, from)),
                None => out.extend(self.elements(content, context, from)),
            }
        };
        while at < items.len() {
            if self.is(items, at, K::Semicolon) {
                close(&mut open, start, at, &mut out);
                out.push(self.token(&items[at], "separator"));
                at += 1;
                start = at;
            } else if let Some(clause) = self.clause(items, at, from) {
                close(&mut open, start, at, &mut out);
                start = at;
                at += clause.words;
                open = Some(clause);
            } else if matches!(&items[at], Item::Block { branches, .. }
                if !self.is_aside(&items[at]) && branches.iter().any(|(_, items)| self.has_clause(items, from)))
            {
                close(&mut open, start, at, &mut out);
                out.push(self.block(&items[at], context, from));
                at += 1;
                start = at;
            } else {
                at += 1;
            }
        }
        close(&mut open, start, items.len(), &mut out);
        out
    }

    fn clause_node(&self, items: &[Item], start: usize, end: usize, clause: Clause, from: bool) -> Node {
        let content = &items[start + clause.words..end];
        let mut children = Vec::new();
        // `ON` and `USING` end the table of a join.
        let mut rest = content;
        if clause.kind == "join" {
            let on = (0..content.len()).find(|at| matches!(self.word(content, *at).as_str(), "ON" | "USING"));
            if let Some(on) = on {
                children.extend(self.elements(&content[..on], In::Tables, from));
                let condition = self.elements(&content[on + 1..], In::Condition, from);
                let word = self.first(&content[on]);
                let end = condition.last().map_or(word.end, |node| node.end);
                let kind = if self.word(content, on) == "ON" { "on" } else { "using" };
                children.push(Node::new(kind, self.word(content, on), word.start, end, condition));
                rest = &[];
            }
        }
        children.extend(self.elements(rest, clause.content, from));
        let end = children.last().map_or(0, |node| node.end).max(self.last(&items[start + clause.words - 1]).end);
        Node::new(clause.kind, clause.label, self.first(&items[start]).start, end, children)
    }

    /// The items of a list. A comma between two of them is what makes a list. Beside a block it
    /// can be one too many or one too few, so there it is a node.
    fn elements(&self, items: &[Item], context: In, from: bool) -> Vec<Node> {
        enum Element {
            Item(Vec<Node>),
            Block(Vec<Node>),
            Comma(Node),
        }
        let mut out: Vec<Element> = Vec::new();
        let mut start = 0;
        let close = |start: usize, end: usize, out: &mut Vec<Element>| {
            if start < end {
                out.push(Element::Item(self.element(&items[start..end], context, from)));
            }
        };
        for (at, item) in items.iter().enumerate() {
            let stands_alone = match item {
                Item::Tok(tok) if self.lexed.toks[*tok].kind == K::Expr => {
                    let alone = |other: Option<&Item>| other.is_none_or(|other| {
                        self.is_aside(other) || self.kind(other) == Some(K::Expr) || matches!(other, Item::Block { .. })
                    });
                    let glued = !self.first(item).spaced || items.get(at + 1).is_some_and(|next| !self.first(next).spaced);
                    let before = at.checked_sub(1).and_then(|at| items.get(at));
                    self.is_aside(item) && at == start
                        || (context == In::File && !glued && alone(before) && alone(items.get(at + 1)))
                }
                Item::Tok(_) => at == start && self.is_aside(item),
                Item::Block { branches, .. } => {
                    let comma = branches.iter().any(|(_, items)| self.starts_with_comma(items));
                    let ends = branches.iter().any(|(_, items)| self.ends_with_comma(items));
                    let next = items.get(at + 1);
                    let is_last = next.is_none_or(|next| matches!(self.kind(next), Some(K::Comma)) || self.is_aside(next));
                    comma || (at == start && (ends || is_last || context == In::File || self.is_aside(item)))
                }
                _ => false,
            };
            if stands_alone {
                close(start, at, &mut out);
                out.push(Element::Block(self.expression(&items[at..=at], context, from)));
                start = at + 1;
            } else if self.kind(item) == Some(K::Comma) {
                close(start, at, &mut out);
                out.push(Element::Comma(self.token(item, "separator")));
                start = at + 1;
            }
        }
        close(start, items.len(), &mut out);
        let is_item: Vec<bool> = out.iter().map(|element| matches!(element, Element::Item(_))).collect();
        let is_item = |at: Option<usize>| at.and_then(|at| is_item.get(at)).is_some_and(|is| *is);
        let mut nodes = Vec::new();
        for (at, element) in out.into_iter().enumerate() {
            match element {
                Element::Item(item) | Element::Block(item) => nodes.extend(item),
                Element::Comma(_) if is_item(at.checked_sub(1)) && is_item(Some(at + 1)) => {}
                Element::Comma(comma) => nodes.push(comma),
            }
        }
        nodes
    }

    fn element(&self, items: &[Item], context: In, from: bool) -> Vec<Node> {
        match context {
            In::With => self.cte(items),
            In::Select | In::Tables => {
                let mut rest = items;
                let mut out = Vec::new();
                while context == In::Select && matches!(self.word(rest, 0).as_str(), "DISTINCT" | "ALL") && rest.len() > 1 {
                    out.push(self.token(&rest[0], "keyword").labelled(self.word(rest, 0)));
                    rest = &rest[1..];
                }
                let (value, alias) = self.alias(rest);
                let mut nodes = self.expression(value, context, from);
                let Some(alias) = alias else {
                    if nodes.len() == 1 {
                        out.append(&mut nodes);
                    } else if !nodes.is_empty() {
                        out.push(Node::wrap(if context == In::Select { "term" } else { "relation" }, nodes));
                    }
                    return out;
                };
                let name = self.name(alias, from).0;
                let is_plain = name.children.is_empty();
                let node = Node::wrap(if context == In::Select { "term" } else { "relation" }, nodes);
                let end = name.end;
                let mut node = if is_plain && context == In::Select {
                    node.labelled(name.label)
                } else {
                    let mut node = node;
                    node.children.push(Node::new("alias", name.label.clone(), name.start, name.end, name.children));
                    node
                };
                node.end = end;
                node.own = "as".to_owned();
                out.push(node);
                out
            }
            In::Condition => {
                // `a AND b OR c`, but not the `AND` of `BETWEEN 1 AND 2`
                let (mut out, mut start, mut between) = (Vec::new(), 0, false);
                for at in 0..=items.len() {
                    let word = self.word(items, at);
                    let splits = at < items.len() && matches!(word.as_str(), "AND" | "OR") && !(between && word == "AND");
                    // `{% if x %} and b {% endif %}` is a condition more, and no part of the one before.
                    let is_block = matches!(items.get(at), Some(Item::Block { branches, .. })
                        if branches.iter().any(|(_, items)| self.joins_conditions(items)));
                    if splits || is_block || at == items.len() {
                        let nodes = self.expression(&items[start..at], context, from);
                        match nodes.len() {
                            0 => {}
                            1 => out.extend(nodes),
                            _ => out.push(Node::wrap("condition", nodes)),
                        }
                        if splits {
                            out.push(self.token(&items[at], "operator").labelled(word.clone()));
                        } else if is_block {
                            out.push(self.block(&items[at], context, from));
                        }
                        start = at + 1;
                    }
                    between = word == "BETWEEN" || (between && word != "AND");
                }
                out
            }
            In::Order => {
                let mut nodes = self.expression(items, context, from);
                // Ascending is the default order.
                let ascending = nodes.iter().rposition(|node| node.kind == "keyword" && node.label == "ASC");
                if let Some(at) = ascending.filter(|at| *at > 0) {
                    nodes.remove(at);
                }
                one(nodes, "order_target")
            }
            In::File | In::Arguments | In::Other => one(self.expression(items, context, from), "expression"),
        }
    }

    /// `name as ( ... )`
    fn cte(&self, items: &[Item]) -> Vec<Node> {
        let nodes = self.expression(items, In::With, false);
        let is_name = nodes.first().is_some_and(|node| matches!(node.kind, "identifier" | "templated_name" | "invocation"));
        let has_as = nodes.iter().any(|node| node.kind == "keyword" && node.label == "AS");
        if !is_name || !has_as {
            return one(nodes, "expression");
        }
        let mut nodes = nodes;
        let mut node = Node::wrap("cte", Vec::new());
        (node.start, node.end) = (nodes[0].start, nodes[nodes.len() - 1].end);
        if nodes[0].children.is_empty() && nodes[0].own.is_empty() {
            node.label = nodes.remove(0).label;
        } else if nodes[0].kind == "invocation" {
            // `name (a, b) as (...)`: the names of the columns
            node.label = std::mem::take(&mut nodes[0].label);
            nodes[0].kind = "columns";
        }
        nodes.retain(|node| !(node.kind == "keyword" && node.label == "AS"));
        node.children = nodes;
        vec![node]
    }

    /// Splits `value as name` and `value name`. The second only where the name cannot be part of
    /// the value, as in `a::double precision`.
    fn alias<'i>(&self, items: &'i [Item]) -> (&'i [Item], Option<&'i [Item]>) {
        let is_name = |from: usize| {
            from < items.len()
                && (matches!(self.kind(&items[from]), Some(K::Word | K::Expr | K::Quoted)) || matches!(items[from], Item::Quote { .. }))
                && !self.first(&items[from]).commented
                && self.path_length(&items[from..]) == items.len() - from
        };
        for at in 1..items.len() {
            if self.word(items, at) == "AS" && is_name(at + 1) {
                return (&items[..at], Some(&items[at + 1..]));
            }
        }
        let Some(last) = items.len().checked_sub(1).filter(|last| *last > 0) else { return (items, None) };
        let is_word = self.kind(&items[last]) == Some(K::Word) && !KEYWORDS.contains(&self.word(items, last).as_str())
            && !self.word(items, last).is_empty();
        let before = &items[last - 1];
        let casts = |from: usize| (0..from).any(|at| self.is_op(items, at, "::"));
        let ends_value = match before {
            Item::Group { .. } => true,
            // `a b`, where `a` is a name of its own: not `interval '1' day` or `timestamp x`
            Item::Tok(tok) => {
                let is_plain = self.lexed.toks[*tok].kind == K::Word && !KEYWORDS.contains(&self.word(items, last - 1).as_str());
                (is_plain && self.path_length(items) == last) || self.word(items, last - 1) == "END"
            }
            _ => false,
        };
        if is_word && ends_value && !casts(last) {
            return (&items[..last], Some(&items[last..]));
        }
        (items, None)
    }

    // ── Values ─────────────────────────────────────────────────────────────────────────────

    /// The number of items in the name at the start: `a.b`, `{{ x }}_total`, `"a"."b"`.
    fn path_length(&self, items: &[Item]) -> usize {
        let is_part = |at: usize| match items.get(at) {
            Some(Item::Quote { open, .. }) => !matches!(self.text(*open), "'" | "'''") && !self.text(*open).starts_with('$'),
            Some(item @ Item::Tok(tok)) => match self.kind(item) {
                Some(K::Word | K::Expr) => !self.lexed.toks[*tok].commented,
                Some(K::Quoted) => self.text(*tok).starts_with(['"', '`']),
                _ => false,
            },
            _ => false,
        };
        if !is_part(0) {
            return 0;
        }
        let mut length = 1;
        loop {
            let touches = |at: usize| items.get(at).is_some_and(|item| !self.first(item).spaced);
            if self.is_op(items, length, ".") && (is_part(length + 1) || self.is_op(items, length + 1, "*")) {
                length += 2;
            } else if touches(length)
                && (is_part(length) || self.is(items, length, K::Number))
                && (self.is(items, length, K::Expr) || !matches!(self.kind(&items[length]), Some(K::Quoted) | None)
                    || self.is(items, length - 1, K::Expr))
            {
                length += 1;
            } else {
                return length;
            }
        }
    }

    /// The name at the start of *items*, and the number of items in it.
    fn name(&self, items: &[Item], from: bool) -> (Node, usize) {
        let length = self.path_length(items).max(1).min(items.len());
        let parts = &items[..length];
        let (start, end) = (self.first(&parts[0]).start, self.last(&parts[length - 1]).end);
        if length == 1 && !matches!(self.kind(&parts[0]), Some(K::Word | K::Quoted)) {
            return (self.single(&parts[0], from), 1);
        }
        if parts.iter().all(|part| matches!(self.kind(part), Some(K::Word | K::Quoted | K::Op | K::Number))) {
            let label = parts.iter().map(|part| match part {
                Item::Tok(tok) => self.text(*tok),
                _ => "",
            });
            // `foo{# #}bar` is one word.
            return (Node::leaf("identifier", label.collect(), start, end), length);
        }
        let children: Vec<Node> = parts.iter().map(|part| match self.kind(part) {
            Some(K::Word | K::Quoted | K::Number) => self.token(part, "identifier"),
            _ => self.single(part, from),
        }).collect();
        (Node::new("templated_name", String::new(), start, end, children), length)
    }

    fn token(&self, item: &Item, kind: &'static str) -> Node {
        let tok = self.first(item);
        Node::leaf(kind, self.source[tok.start..tok.end].to_owned(), tok.start, tok.end)
    }

    /// One item by itself.
    fn single(&self, item: &Item, from: bool) -> Node {
        match item {
            Item::Tok(tok) => {
                let tok = &self.lexed.toks[*tok];
                match tok.kind {
                    K::Expr => {
                        let node = self.jinja_expression(tok.piece);
                        if tok.commented { Node::wrap("jinja_in_comment", vec![node]) } else { node }
                    }
                    K::Tag => self.tag(tok, None),
                    K::Number | K::Quoted => self.token(item, "literal"),
                    K::Note => self.token(item, "comment_text"),
                    K::QuoteText => self.token(item, "string_text"),
                    K::Comma | K::Semicolon | K::Open | K::Close | K::QuoteOpen | K::QuoteClose => self.token(item, "separator"),
                    K::Op => {
                        let node = self.token(item, "operator");
                        if node.label == "<>" { node.labelled("!=".to_owned()) } else { node }
                    }
                    K::Word => self.token(item, "identifier"),
                }
            }
            Item::Quote { open, close, items } => {
                let children = items.iter().map(|item| self.single(item, from)).collect();
                let (start, end) = (self.lexed.toks[*open].start, self.lexed.toks[*close].end);
                Node::new("templated_string", String::new(), start, end, children).owning(self.text(*open))
            }
            Item::Group { open, close, items } => {
                let first = (0..items.len()).find(|at| !self.is_aside(&items[*at]));
                let is_query = first.is_some_and(|at| matches!(self.word(items, at).as_str(), "SELECT" | "WITH" | "FROM")
                    || matches!(&items[at], Item::Block { branches, .. } if branches.iter().any(|(_, items)| self.has_clause(items, true))))
                    || (0..items.len()).any(|at| self.word(items, at) == "SELECT");
                let kind = match self.text(*open) {
                    "(" if is_query => "subquery",
                    "(" => "parentheses",
                    "[" => "brackets",
                    _ => "braces",
                };
                let children = self.clauses(items, In::Arguments, is_query);
                Node::new(kind, String::new(), self.lexed.toks[*open].start, self.lexed.toks[*close].end, children)
            }
            Item::Block { .. } => self.block(item, In::Other, from),
        }
    }

    fn expression(&self, items: &[Item], context: In, from: bool) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut at = 0;
        while at < items.len() {
            let word = self.word(items, at);
            let begins = out.len();
            let start = at;
            if let Item::Block { .. } = &items[at] {
                out.push(self.block(&items[at], context, from));
                at += 1;
            } else if word == "CASE" {
                let (node, length) = self.case(&items[at..], from);
                out.push(node);
                at += length;
            } else if self.is_keyword(items, at, &word) {
                let kind = if matches!(word.as_str(), "NULL" | "TRUE" | "FALSE") { "literal" } else { "keyword" };
                out.push(self.token(&items[at], kind).labelled(word));
                at += 1;
            } else if self.path_length(&items[at..]) > 0 {
                let (mut name, length) = self.name(&items[at..], from);
                at += length;
                if let Some(group @ Item::Group { open, .. }) = items.get(at) {
                    if self.text(*open) == "(" {
                        let mut group = self.single(group, from);
                        let own = if group.kind == "subquery" { "query" } else { "" };
                        let mut children = std::mem::take(&mut group.children);
                        let standard = name.label.to_ascii_uppercase();
                        if name.kind != "identifier" {
                            children.insert(0, Node::wrap("callee", vec![name.clone()]));
                            name.label = String::new();
                        } else if STANDARD_FUNCTIONS.contains(&standard.as_str()) {
                            name.label = standard;
                        }
                        name = Node::new("invocation", name.label, name.start, group.end, children).owning(own);
                        at += 1;
                    }
                }
                out.push(name);
            } else {
                out.push(self.single(&items[at], from));
                at += 1;
            }
            // `r'a'` is not `r 'a'`, and `-{{ a }}` may not be `- {{ a }}`.
            if start > 0 && self.touches(&items[start - 1], &items[start]) {
                out[begins].own.push_str(" joined");
            }
        }
        out
    }

    /// Whether two items side by side say something else than with a space between them.
    fn touches(&self, before: &Item, after: &Item) -> bool {
        let (a, b) = (self.last(before), self.first(after));
        if b.spaced || matches!(a.kind, K::Tag | K::Note) || matches!(b.kind, K::Tag | K::Note) {
            return false;
        }
        let (left, right) = (&self.source[a.start..a.end], &self.source[b.start..b.end]);
        let sign = |kind: K, text: &str| kind == K::Op && !["::", ",", "=", "<", ">", "<=", ">=", "!=", "<>", "+", "*", "||"].contains(&text);
        match (a.kind, b.kind) {
            (K::Expr, K::Op) => sign(b.kind, right),
            (K::Op, K::Expr) => sign(a.kind, left),
            (K::Op, K::Op) => !matches!(right, "-" | "+" | "*" | ".") && left != "*",
            (K::Word | K::Number | K::Expr | K::Quoted | K::QuoteClose, K::Quoted | K::QuoteOpen) => true,
            (K::Number, K::Expr) => true,
            (K::Quoted | K::QuoteClose, K::Word | K::Number | K::Expr) => true,
            _ => false,
        }
    }

    fn is_keyword(&self, items: &[Item], at: usize, word: &str) -> bool {
        let before = if at == 0 { String::new() } else { self.word(items, at - 1) };
        let next = |other: &str| self.word(items, at + 1) == other;
        if before == "AS" {
            return false;
        }
        match word {
            "" => false,
            "FIRST" | "LAST" => before == "NULLS",
            "VALUES" => matches!(items.get(at + 1), Some(Item::Group { .. })),
            "OFFSET" => at > 0 && matches!(self.kind(&items[at - 1]), Some(K::Number | K::Expr)),
            "ROW" => before == "CURRENT",
            "CURRENT" => next("ROW"),
            "ROWS" | "RANGE" => next("BETWEEN") || next("UNBOUNDED") || next("CURRENT"),
            "UNBOUNDED" => next("PRECEDING") || next("FOLLOWING"),
            "PRECEDING" | "FOLLOWING" => before == "UNBOUNDED" || (at > 0 && self.is(items, at - 1, K::Number)),
            _ => KEYWORDS.contains(&word),
        }
    }

    /// `case when a then b else c end`, and the number of its items. Without its `end` here, the
    /// words are left as they are.
    fn case(&self, items: &[Item], from: bool) -> (Node, usize) {
        let (mut depth, mut marks) = (0, Vec::new());
        let mut end = None;
        for at in 0..items.len() {
            match self.word(items, at).as_str() {
                "CASE" => depth += 1,
                "END" if depth == 1 => {
                    end = Some(at);
                    break;
                }
                "END" => depth -= 1,
                "WHEN" | "THEN" | "ELSE" if depth == 1 => marks.push(at),
                _ => {}
            }
        }
        let first = self.token(&items[0], "keyword").labelled("CASE".to_owned());
        let Some(end) = end else { return (first, 1) };
        let mut children = self.expression(&items[1..*marks.first().unwrap_or(&end)], In::Other, from);
        for (i, mark) in marks.iter().enumerate() {
            let stop = *marks.get(i + 1).unwrap_or(&end);
            let word = self.word(items, *mark);
            let context = if word == "WHEN" { In::Condition } else { In::Other };
            let content = self.element(&items[mark + 1..stop], context, from);
            let kind = match word.as_str() {
                "WHEN" => "when",
                "THEN" => "then",
                _ => "else",
            };
            let start = self.first(&items[*mark]);
            let last = content.last().map_or(start.end, |node| node.end);
            children.push(Node::new(kind, word, start.start, last, content));
        }
        (Node::new("case", String::new(), first.start, self.last(&items[end]).end, children), end + 1)
    }

    // ── Jinja ──────────────────────────────────────────────────────────────────────────────

    fn block(&self, item: &Item, context: In, from: bool) -> Node {
        let Item::Block { branches, close } = item else { return self.single(item, from) };
        let mut out: Option<Node> = None;
        for (tag, items) in branches {
            let tok = &self.lexed.toks[*tag];
            let is_code = matches!(self.pieces[tok.piece].word(self.source), "if" | "elif" | "else" | "for" | "raw");
            let inside = if items.iter().any(|item| self.kind(item) == Some(K::QuoteText)) {
                items.iter().map(|item| self.single(item, from)).collect()
            } else {
                self.clauses(items, if is_code { context } else { In::File }, from || !is_code)
            };
            let mut node = self.tag(tok, Some(inside));
            match &mut out {
                None => out = Some(node),
                Some(block) => {
                    node.end = node.children.last().map_or(node.end, |child| child.end.max(node.end));
                    block.children.push(node);
                }
            }
        }
        let close = &self.lexed.toks[*close];
        let mut node = out.unwrap_or_else(|| Node::leaf("jinja_tag", String::new(), close.start, close.end));
        node.children.extend(self.marks(close.piece));
        node.end = close.end;
        node
    }

    /// The `-` and `+` of a tag, and the texts that a tag has right beside each other.
    fn marks(&self, at: usize) -> Vec<Node> {
        let piece = &self.pieces[at];
        let (open, close) = if piece.kind == Kind::Expr { ("{{", "}}") } else { ("{%", "%}") };
        let mut out = Vec::new();
        if let Some(mark) = piece.marks.0 {
            out.push(Node::leaf("whitespace_control", format!("{open}{mark}"), piece.start, piece.start + 3));
        }
        if let Some(mark) = piece.marks.1 {
            out.push(Node::leaf("whitespace_control", format!("{mark}{close}"), piece.end - 3, piece.end));
        }
        if piece.kind == Kind::Tag {
            let label = self.joined(at);
            if !label.is_empty() {
                out.push(Node::leaf("joined_text", label, piece.start, piece.end));
            }
        }
        out
    }

    /// The words that end up beside a word before this tag without a space: in
    /// `a{% if b %}c{% endif %}_d` that is `a+_d, a+c` at the `if` and `c+_d` at the `endif`.
    /// A space there says something, and every other space beside a tag does not.
    fn joined(&self, at: usize) -> String {
        let mut found = Vec::new();
        // The text before the tag. If there is only another tag, that one has the words.
        let before = self.pieces[..at].iter().enumerate().rev()
            .find(|(_, piece)| piece.kind != Kind::Comment && !(piece.kind == Kind::Text && piece.text.0 == piece.text.1));
        match before {
            Some((_, piece)) if piece.is_config(self.source) => {}
            Some((before, piece)) if piece.kind == Kind::Expr && self.lexed.code[before].1 => {
                self.follow(at, None, "{{ }}", &mut found);
            }
            Some((before, piece)) if piece.kind == Kind::Text && self.lexed.code[before].1 => {
                let text = &self.source[piece.text.0..piece.text.1];
                if let Some(last) = text.chars().next_back().filter(|c| !c.is_whitespace()) {
                    let word = text.char_indices().rev().take_while(|(_, c)| joins(Some(*c), None)).last();
                    let start = word.map_or(text.len() - last.len_utf8(), |(start, _)| start);
                    self.follow(at, Some(last), &text[start..], &mut found);
                }
            }
            _ => {}
        }
        // Around the text of a macro stands whatever its caller writes.
        if let Some(block) = self.nesting.block_of[at].map(|block| &self.nesting.blocks[block]) {
            let starts = block.open == at && block.captures();
            if starts || (block.close == at && block.writes_unknown()) {
                self.follow(at + 1, None, "", &mut found);
            }
        }
        found.sort();
        found.dedup();
        found.join(", ")
    }

    /// Adds every text that can come after *from* at piece *at*, without a space between.
    fn follow(&self, at: usize, from: Option<char>, name: &str, found: &mut Vec<String>) {
        let mut seen = vec![(at, false)];
        let mut next = 0;
        while let Some((at, skipping)) = seen.get(next).copied() {
            next += 1;
            match self.pieces.get(at) {
                None if at == self.nesting.unknown() && joins(from, None) => found.push(format!("{}+", spelled(name))),
                None => {}
                Some(piece) if piece.kind == Kind::Expr => {
                    if self.lexed.code[at].0 && joins(from, None) {
                        found.push(format!("{}+{{{{ }}}}", spelled(name)));
                    }
                }
                Some(piece) if piece.kind == Kind::Text && piece.text.0 < piece.text.1 => {
                    let text = &self.source[piece.text.0..piece.text.1];
                    let Some(first) = text.chars().next() else { continue };
                    let is_comment = text.starts_with("--") || text.starts_with("/*");
                    if self.lexed.code[at].0 && !is_comment && joins(from, Some(first)) {
                        let length = text.find(|c: char| !joins(Some(c), None)).unwrap_or(text.len());
                        found.push(format!("{}+{}", spelled(name), spelled(&text[..length.max(first.len_utf8())])));
                    }
                }
                Some(_) => {
                    for state in self.nesting.next(at, skipping) {
                        if !seen.contains(&state) {
                            seen.push(state);
                        }
                    }
                }
            }
        }
    }

    fn jinja_expression(&self, at: usize) -> Node {
        let piece = &self.pieces[at];
        let mut nodes = jinja::expression(self.source, &piece.toks);
        nodes.extend(self.marks(at));
        if nodes.len() == 1 && nodes[0].kind != "whitespace_control" {
            return nodes.remove(0);
        }
        Node::new("jinja_expression", String::new(), piece.start, piece.end, nodes)
    }

    /// A tag, with what is *inside* the block that it opens.
    fn tag(&self, tok: &Tok, inside: Option<Vec<Node>>) -> Node {
        let (source, piece) = (self.source, &self.pieces[tok.piece]);
        let toks = &piece.toks;
        let text = |tok: &JTok| &source[tok.start..tok.end];
        let rest = toks.get(1..).unwrap_or_default();
        // The first place of a sign or a word outside brackets.
        let place = |toks: &[JTok], sign: &str| {
            let mut depth = 0;
            toks.iter().position(|tok| {
                match text(tok) {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth -= 1,
                    other => return depth == 0 && other == sign,
                }
                false
            })
        };
        let wrap = |kind: &'static str, nodes: Vec<Node>| if nodes.is_empty() { Vec::new() } else { vec![Node::wrap(kind, nodes)] };
        let name = |toks: &[JTok]| toks.first().filter(|tok| tok.kind == JKind::Name).map(|tok| text(tok).to_owned()).unwrap_or_default();
        let is_block = inside.is_some();
        let (kind, label, mut children) = match piece.word(source) {
            word @ ("if" | "elif") => {
                let condition = wrap("jinja_condition", jinja::expression(source, rest));
                (if word == "if" { "jinja_if" } else { "jinja_elif" }, String::new(), condition)
            }
            "else" => ("jinja_else", String::new(), rest.iter().map(|tok| jinja::leaf(source, tok)).collect()),
            "for" => {
                let at = place(rest, "in").unwrap_or(rest.len());
                let (target, values) = (&rest[..at], rest.get(at + 1..).unwrap_or_default());
                let label = flat(&target.iter().map(|tok| jinja::leaf(source, tok)).collect::<Vec<_>>());
                ("jinja_for", label, wrap("jinja_values", jinja::expression(source, values)))
            }
            "set" => {
                let at = if is_block { place(rest, "|") } else { place(rest, "=") }.unwrap_or(rest.len());
                let label = rest[..at].iter().map(text).collect::<Vec<_>>().join("");
                let values = if is_block { &rest[at..] } else { rest.get(at + 1..).unwrap_or_default() };
                ("jinja_set", label, jinja::expression(source, values))
            }
            word @ ("macro" | "test" | "data_test" | "snapshot" | "materialization" | "docs" | "block") => {
                let kind = match word {
                    "macro" => "jinja_macro",
                    "test" | "data_test" => "jinja_data_test",
                    "snapshot" => "jinja_snapshot",
                    "materialization" => "jinja_materialization",
                    "docs" => "jinja_docs",
                    _ => "jinja_block",
                };
                let label = name(rest);
                let rest = if label.is_empty() { rest } else { &rest[1..] };
                (kind, label, jinja::parameters(source, rest))
            }
            "call" => {
                let at = if rest.first().is_some_and(|tok| text(tok) == "(") { closing(rest, source) } else { 0 };
                let mut children = wrap("jinja_parameters", jinja::parameters(source, &rest[..at]));
                children.extend(jinja::expression(source, &rest[at..]));
                ("jinja_call_block", String::new(), children)
            }
            word => {
                let kind = match word {
                    "do" => "jinja_do",
                    "raw" => "jinja_raw",
                    "filter" => "jinja_filter_block",
                    "with" => "jinja_with",
                    _ => "jinja_tag",
                };
                let label = if kind == "jinja_tag" { word.to_owned() } else { String::new() };
                let said = if word.is_empty() { toks.iter().map(|tok| jinja::leaf(source, tok)).collect() } else { jinja::expression(source, rest) };
                (kind, label, said)
            }
        };
        children.extend(self.marks(tok.piece));
        // What a block says about itself and what it holds stay apart: `{% call a() %}b`.
        let head = children.len();
        children.extend(inside.unwrap_or_default());
        let node = Node::new(kind, label, tok.start, tok.end, children).owning(&head.to_string());
        if tok.commented { Node { own: format!("{} comment", node.own), ..node } } else { node }
    }
}

/// A keyword in capitals, and every other word as it is.
fn spelled(word: &str) -> String {
    let capitals = word.to_ascii_uppercase();
    if KEYWORDS.contains(&capitals.as_str()) { capitals } else { word.to_owned() }
}

/// The number of tokens up to the bracket that closes the first one.
fn closing(toks: &[JTok], source: &str) -> usize {
    let mut depth = 0;
    for (at, tok) in toks.iter().enumerate() {
        match &source[tok.start..tok.end] {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return at + 1;
        }
    }
    0
}

fn one(nodes: Vec<Node>, kind: &'static str) -> Vec<Node> {
    if nodes.len() < 2 { nodes } else { vec![Node::wrap(kind, nodes)] }
}

/// Puts brackets that do not close back among the items around them.
fn spill(stack: &mut Vec<(usize, Vec<Item>)>, keep: usize) {
    while stack.len() > keep {
        if let (Some((open, items)), Some((_, outer))) = (stack.pop(), stack.last_mut()) {
            outer.push(Item::Tok(open));
            outer.extend(items);
        }
    }
}
