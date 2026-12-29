//! A node of the review tree while it is being built, by byte offsets.
use intentumdiff_plugin_sdk::{
    cst::CstNode,
    hash::structural_hash,
    tree::{SemanticNode, SemanticNodeBuilder},
};

/// The engine reads the tree as JSON, up to about 60 levels. Below this one a node says all its
/// words in its label.
const MAX_TREE_DEPTH: usize = 48;

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: &'static str,
    /// Spelled in one way for all that mean the same. Leaves hold their whole text here.
    pub label: String,
    pub start: usize,
    pub end: usize,
    /// What the node says beyond its kind, its label and its children. Only the hash has it.
    pub own: String,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(kind: &'static str, label: String, start: usize, end: usize, children: Vec<Node>) -> Self {
        Self { kind, label, start, end, own: String::new(), children }
    }

    pub fn leaf(kind: &'static str, label: String, start: usize, end: usize) -> Self {
        Self::new(kind, label, start, end, Vec::new())
    }

    /// A node around *children*, of which there is at least one.
    pub fn wrap(kind: &'static str, children: Vec<Node>) -> Self {
        let start = children.iter().map(|child| child.start).min().unwrap_or(0);
        let end = children.iter().map(|child| child.end).max().unwrap_or(0);
        Self::new(kind, String::new(), start, end, children)
    }

    pub fn labelled(mut self, label: String) -> Self {
        self.label = label;
        self
    }

    pub fn owning(mut self, own: &str) -> Self {
        self.own = own.to_owned();
        self
    }

    fn words(&self) -> String {
        let below: Vec<String> = self.children.iter().map(Node::words).collect();
        std::iter::once(self.label.clone()).chain(below).filter(|words| !words.is_empty()).collect::<Vec<_>>().join(" ")
    }

    /// The semantic node, whose hash covers the kind, the label and everything below. Two trees
    /// with one hash therefore say the same, word for word.
    pub fn export(&self, id: &str, lines: &Lines) -> SemanticNode {
        let children: Vec<SemanticNode> =
            self.children.iter().enumerate().map(|(i, child)| child.export(&format!("{id}.{i}"), lines)).collect();
        // Lengths keep `a` + `bc` apart from `ab` + `c`.
        let mut text = format!("{}:{}{}:{}", self.label.len(), self.label, self.own.len(), self.own);
        for child in &children {
            text.push(' ');
            text.push_str(&child.structural_hash);
        }
        let hash = structural_hash(&CstNode {
            node_type: self.kind.to_owned(),
            named: true,
            text: Some(text),
            start_line: 0,
            start_col: 0,
            end_line: 0,
            end_col: 0,
            children: Vec::new(),
        });
        let is_last = id.matches('.').count() >= MAX_TREE_DEPTH && !children.is_empty();
        let words = if is_last { self.words() } else { String::new() };
        let children = if is_last { Vec::new() } else { children };
        let label = match (words.is_empty(), self.label.is_empty()) {
            (false, _) => &words,
            (true, true) => self.kind,
            (true, false) => &self.label,
        };
        let ((start_line, start_col), (end_line, end_col)) = (lines.position(self.start), lines.position(self.end));
        SemanticNodeBuilder::new(id, self.kind, label, start_line, start_col, end_line, end_col, hash)
            .children(children)
            .build()
    }
}

/// Where the lines of a source start.
pub struct Lines(Vec<usize>);

impl Lines {
    pub fn of(source: &str) -> Self {
        Self(std::iter::once(0).chain(source.match_indices('\n').map(|(at, _)| at + 1)).collect())
    }

    fn position(&self, at: usize) -> (u32, u32) {
        let line = self.0.partition_point(|start| *start <= at) - 1;
        (line as u32, (at - self.0[line]) as u32)
    }
}
