//! SQL parser plugin - full-parse mode.
//!
//! Handles generic SQL (tree-sitter-sql grammar).
//! Delegates all CST processing to the shared `sql-parser-lib` crate.

use intentumdiff_plugin_sdk::cst::CstNode;
use sql_parser_lib;

wit_bindgen::generate!({
    path: "wit/plugin.wit",
    world: "parser-plugin",
});

use crate::exports::intentdiff::plugin::parser::ExamplePair;
use crate::exports::intentdiff::plugin::parser::Guest;
use crate::exports::intentdiff::plugin::parser::LanguageInfoRecord;
use crate::exports::intentdiff::plugin::parser::ParserMode;

const PLUGIN_METADATA: &str = include_str!("../plugin_metadata.info");

fn language_info_for(ids: Vec<String>) -> Vec<LanguageInfoRecord> {
    let metadata = intentumdiff_plugin_sdk::metadata::parse_plugin_metadata(PLUGIN_METADATA);
    ids.into_iter()
        .map(|language_id| {
            let info = metadata.language_or_default(&language_id);
            LanguageInfoRecord {
                language_id: info.language_id,
                language_name: info.language_name,
                language_short_name: info.language_short_name,
                monaco_language: info.monaco_language,
                default_filename: info.default_filename,
                language_file_extensions: info.language_file_extensions,
                author: metadata.author().to_string(),
                plugin_version: metadata.plugin_version().to_string(),
                last_updated: metadata.last_updated().to_string(),
            }
        })
        .collect()
}
struct SqlParser;

/// The words of an ERROR node that none of its named children hold, or None if there are none.
///
/// Only named nodes reach the review tree, so a number or keyword that error recovery left
/// unnamed was lost, and `ARRAY(ARRAY(0))` hashed the same as `ARRAY(ARRAY(1))`. As the node's
/// own text it is part of the hash. Spacing is not: it is collapsed.
fn unread_words(node: tree_sitter::Node<'_>, source: &[u8]) -> Option<String> {
    let mut words = Vec::new();
    let mut from = node.start_byte();
    let children = (0..node.named_child_count()).filter_map(|i| node.named_child(i));
    for (start, end) in children
        .map(|child| (child.start_byte(), child.end_byte()))
        .chain([(node.end_byte(), node.end_byte())])
    {
        let gap = source.get(from..start).unwrap_or_default();
        words.extend(
            String::from_utf8_lossy(gap)
                .split_whitespace()
                .map(str::to_owned),
        );
        from = end;
    }
    (!words.is_empty()).then(|| words.join(" "))
}

fn node_to_cst(node: tree_sitter::Node<'_>, source: &[u8]) -> CstNode {
    // A clause word used as a name (`FROM t pivot`) is an identifier holding a keyword. It is
    // a leaf like any other identifier, so that it keeps its own text as its label.
    let children: Vec<CstNode> = if node.kind() == "identifier" {
        Vec::new()
    } else {
        (0..node.named_child_count())
            .filter_map(|i| node.named_child(i))
            .map(|child| node_to_cst(child, source))
            .collect()
    };

    let text = if children.is_empty() {
        // Semantic hashes must include the complete leaf, including long literal tails.
        Some(node.utf8_text(source).unwrap_or("").to_owned())
    } else if node.is_error() {
        unread_words(node, source)
    } else {
        None
    };

    CstNode {
        node_type: node.kind().to_string(),
        named: node.is_named(),
        text,
        start_line: node.start_position().row as u32,
        start_col: node.start_position().column as u32,
        end_line: node.end_position().row as u32,
        end_col: node.end_position().column as u32,
        children,
    }
}

fn process_impl(source: &str) -> String {
    let mut parser = tree_sitter::Parser::new();
    let lang = tree_sitter_sequel::LANGUAGE.into();
    if parser.set_language(&lang).is_err() {
        return r#"{"error":"Failed to load SQL grammar"}"#.to_string();
    }
    let tree = match parser.parse(source, None) {
        Some(tree) => tree,
        None => return r#"{"error":"Parse failed"}"#.to_string(),
    };
    if source.trim().is_empty() {
        // Empty or whitespace-only input is the grammar's root with no children, not the
        // library's "Empty SQL semantic tree" error: the SDK conformance suite requires a tree.
        let root = tree.root_node();
        let (start, end) = (root.start_position(), root.end_position());
        let node = intentumdiff_plugin_sdk::tree::SemanticNodeBuilder::new(
            "0",
            root.kind(),
            root.kind(),
            start.row as u32,
            start.column as u32,
            end.row as u32,
            end.column as u32,
            "",
        )
        .build();
        return serde_json::to_string(&node)
            .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }).to_string());
    }
    let root = node_to_cst(tree.root_node(), source.as_bytes());
    // The same steps as `sql_parser_lib::process_impl`, without writing the whole tree out as
    // JSON and reading it back: that was a large share of the work allowed for one file.
    match sql_parser_lib::convert(&root, "0", &mut std::collections::HashMap::new()) {
        Some(tree) => serde_json::to_string(&tree)
            .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() }).to_string()),
        None => r#"{"error":"Empty SQL semantic tree"}"#.to_string(),
    }
}

impl Guest for SqlParser {
    fn get_parser_mode() -> ParserMode {
        ParserMode::FullParse
    }
    fn grammar_id() -> String {
        "sql".to_string()
    }
    fn detect_language(filename: String, _content: String) -> String {
        let f = filename.to_lowercase();
        if f.ends_with(".sql") || f.ends_with(".ddl") || f.ends_with(".dml") {
            "sql".to_string()
        } else {
            String::new()
        }
    }
    fn preprocess_source(source: String) -> String {
        source
    }
    fn example(_language: String) -> ExamplePair {
        ExamplePair {
            old: "SELECT id, name, email\nFROM users\nWHERE active = 1;\n".to_string(),
            new: "SELECT\n    u.id,\n    u.name,\n    u.email,\n    o.total AS order_total\nFROM users u\nLEFT JOIN orders o ON o.user_id = u.id\nWHERE u.active = 1\nORDER BY u.name;\n".to_string(),
        }
    }
    fn process(input: String, _language: String, _filename: String) -> String {
        process_impl(&input)
    }
    fn trivia_node_types() -> Vec<String> {
        sql_parser_lib::TRIVIA
            .iter()
            .map(|s| s.to_string())
            .collect()
    }
    fn language_ids() -> Vec<String> {
        vec!["sql".to_string()]
    }
    fn language_info() -> Vec<LanguageInfoRecord> {
        language_info_for(Self::language_ids())
    }
    fn priority() -> i32 {
        0
    }
}

export!(SqlParser);

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn compliance_process(source: &str) -> String {
        SqlParser::process(source.to_string(), "sql".to_string(), String::new())
    }

    fn compliance_detect(filename: &str, content: &str) -> String {
        SqlParser::detect_language(filename.to_string(), content.to_string())
    }

    intentumdiff_plugin_sdk::plugin_compliance_tests! {
        process: compliance_process,
        detect_fn: compliance_detect,
        detect_cases: [
            ("example.sql", "", "sql"),
            ("example.ddl", "", "sql"),
            ("example.dml", "", "sql"),
            ("notes.unrecognised-extension", "", ""),
        ],
        grammar_id: "sql",
        language_ids: ["sql"],
        samples: [
            &SqlParser::example("sql".to_string()).old,
            &SqlParser::example("sql".to_string()).new,
        ],
        exported_grammar_id: SqlParser::grammar_id,
        exported_language_ids: SqlParser::language_ids,
    }
    use crate::exports::intentdiff::plugin::parser::Guest;
    use intentumdiff_plugin_sdk::testing as t;

    fn parse_cst(source: &str) -> CstNode {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_sequel::LANGUAGE.into())
            .expect("SQL grammar loads");
        let tree = parser.parse(source, None).expect("SQL parses");
        assert!(!tree.root_node().has_error(), "valid test SQL: {source}");
        node_to_cst(tree.root_node(), source.as_bytes())
    }

    fn semantic_tree(source: &str) -> serde_json::Value {
        let result: serde_json::Value =
            serde_json::from_str(&process_impl(source)).expect("semantic JSON");
        assert!(result.get("error").is_none(), "SQL parses: {result}");
        assert!(result["structural_hash"].is_string());
        result
    }

    #[test]
    fn long_literal_suffix_changes_survive_semantic_hashing() {
        for length in [4095, 4096, 4097, 4200, 32768] {
            let prefix = "a".repeat(length);
            let old = format!("SELECT '{prefix}x';");
            let new = format!("SELECT '{prefix}y';");
            let old_tree = semantic_tree(&old);
            let new_tree = semantic_tree(&new);
            assert_ne!(
                old_tree["structural_hash"], new_tree["structural_hash"],
                "suffix after {length} characters must affect semantic hash"
            );
            assert_eq!(old_tree, semantic_tree(&old), "deterministic parse");
        }
    }

    #[test]
    fn long_literal_retains_full_text_and_byte_span() {
        for prefix in ["a".repeat(4200), "é界🦀".repeat(1400)] {
            let literal = format!("'{prefix}x'");
            let source = format!("SELECT {literal};");
            let cst = parse_cst(&source);
            let leaf = cst
                .walk()
                .find(|node| node.node_type == "literal" && node.is_leaf())
                .expect("SQL string literal leaf");
            assert_eq!(leaf.text.as_deref(), Some(literal.as_str()));
            assert_eq!((leaf.start_line, leaf.start_col), (0, 7));
            assert_eq!((leaf.end_line, leaf.end_col), (0, 7 + literal.len() as u32));
            assert!(source.is_char_boundary(leaf.start_col as usize));
            assert!(source.is_char_boundary(leaf.end_col as usize));
        }
    }

    #[test]
    fn unicode_literal_suffix_changes_after_character_limit_survive() {
        let prefix = "é界🦀".repeat(1400);
        let old = semantic_tree(&format!("SELECT '{prefix}x';"));
        let new = semantic_tree(&format!("SELECT '{prefix}y';"));
        assert_ne!(old["structural_hash"], new["structural_hash"]);
    }

    #[test]
    fn unchanged_long_literal_keeps_hash_across_spacing() {
        let literal = format!("'{}x'", "é界🦀".repeat(1400));
        let old = semantic_tree(&format!("SELECT {literal};"));
        let new = semantic_tree(&format!("SELECT\n    {literal}\n;"));
        assert_eq!(old["structural_hash"], new["structural_hash"]);
    }

    fn top_level_statement_types(source: &str) -> Vec<String> {
        parse_cst(source)
            .children
            .iter()
            .map(|statement| {
                assert_eq!(statement.node_type, "statement", "{source}");
                statement.children[0].node_type.clone()
            })
            .collect()
    }

    #[test]
    fn create_domain_and_create_operator_are_statements() {
        // sql-parser#6: these fell into error recovery, and an ERROR holding only keywords
        // has no semantic descendants, so the statement vanished from the tree.
        let source = "CREATE DOMAIN d AS text;\n\
            CREATE DOMAIN arrdomain AS int[];\n\
            CREATE DOMAIN posint integer CONSTRAINT pos CHECK (VALUE > 0) NOT NULL DEFAULT 1;\n\
            CREATE OPERATOR = (procedure = inline_eq, leftarg = foodomain, rightarg = foodomain);\n\
            CREATE OPERATOR s.=== (LEFTARG = box, RIGHTARG = int[], FUNCTION = f, \
            COMMUTATOR = ===, NEGATOR = OPERATOR(s.!==), HASHES, MERGES);\n\
            SELECT 1;";
        assert_eq!(
            top_level_statement_types(source),
            [
                "create_domain",
                "create_domain",
                "create_domain",
                "create_operator",
                "create_operator",
                "select",
            ]
        );
        let tree = semantic_tree(source);
        assert_eq!(tree["children"].as_array().map(Vec::len), Some(6));

        let old = semantic_tree("CREATE DOMAIN d AS text; SELECT 1;");
        let new = semantic_tree("CREATE DOMAIN d AS int; SELECT 1;");
        assert_eq!(old["children"].as_array().map(Vec::len), Some(2));
        assert_ne!(
            old["children"][0]["structural_hash"], new["children"][0]["structural_hash"],
            "the domain's base type is part of its statement"
        );
        let old = semantic_tree("CREATE OPERATOR = (procedure = f, leftarg = a, rightarg = a);");
        let new = semantic_tree("CREATE OPERATOR = (procedure = g, leftarg = a, rightarg = a);");
        assert_ne!(old["structural_hash"], new["structural_hash"]);
    }

    #[test]
    fn having_without_group_by_is_a_having_clause() {
        // sql-parser#7: HAVING was only valid after GROUP BY, so it was lexed as a table
        // alias and the predicate went to error recovery (the fuel blow-up).
        for source in [
            "SELECT a FROM t HAVING a;",
            "SELECT a FROM t AS x HAVING a;",
            "SELECT 1 AS one FROM test_having WHERE 1/a = 1 HAVING 1 < 2;",
            "SELECT min(a), max(a) FROM test_having HAVING min(a) = max(a) ORDER BY 1;",
            "SELECT c, max(a) FROM t GROUP BY c HAVING count(*) > 2 OR min(a) = max(a);",
        ] {
            let cst = parse_cst(source);
            assert!(
                !cst.walk().any(|node| node.node_type == "relation"
                    && node
                        .children
                        .iter()
                        .any(|c| c.text.as_deref() == Some("HAVING"))),
                "HAVING is not an alias: {source}"
            );
            assert!(
                cst.walk().any(|node| node.node_type == "keyword_having"),
                "{source}"
            );
        }

        let repeated = "SELECT a FROM t HAVING a;\n".repeat(40);
        parse_cst(&repeated); // no error recovery anywhere
        let tree = semantic_tree(&repeated);
        assert_eq!(tree["children"].as_array().map(Vec::len), Some(40));

        let old = semantic_tree("SELECT a FROM t HAVING a;");
        let new = semantic_tree("SELECT a FROM t HAVING b;");
        assert_ne!(old["structural_hash"], new["structural_hash"]);
    }

    /// (what it covers, old, new, the node kind that must hold the change).
    ///
    /// Statements marked `spark` are adapted from Apache Spark 4.0.0's sql-tests (Apache-2.0),
    /// those marked `sqlglot` from sqlglot's dialect tests (MIT). The others are our own.
    const WAREHOUSE_EDITS: &[(&str, &str, &str, &str)] = &[
        // spark: pivot.sql, unpivot.sql, selectExcept.sql, pipe-operators.sql
        (
            "PIVOT aggregate",
            "SELECT * FROM courseSales PIVOT (sum(earnings) FOR year IN (2012, 2013));",
            "SELECT * FROM courseSales PIVOT (max(earnings) FOR year IN (2012, 2013));",
            "pivot",
        ),
        (
            "PIVOT value",
            "SELECT * FROM (SELECT y, c, e FROM s) PIVOT (sum(e) s, avg(e) a FOR y IN (2012 as firstYear, 2013 secondYear));",
            "SELECT * FROM (SELECT y, c, e FROM s) PIVOT (sum(e) s, avg(e) a FOR y IN (2012 as firstYear, 2014 secondYear));",
            "pivot",
        ),
        (
            "UNPIVOT",
            "SELECT * FROM t UNPIVOT INCLUDE NULLS (v FOR n IN (a, b AS x)) AS u;",
            "SELECT * FROM t UNPIVOT EXCLUDE NULLS (v FOR n IN (a, b AS x)) AS u;",
            "unpivot",
        ),
        (
            "EXCEPT columns",
            "SELECT * EXCEPT (data.s2.f2, name) FROM tbl_view;",
            "SELECT * EXCEPT (data.s2.f3, name) FROM tbl_view;",
            "except_columns",
        ),
        (
            "pipe WHERE",
            "FROM t |> WHERE x > 1 |> SELECT x, y;",
            "FROM t |> WHERE x > 2 |> SELECT x, y;",
            "pipe_operator",
        ),
        (
            "pipe AGGREGATE",
            "TABLE t |> AGGREGATE sum(x) AS s GROUP BY y AS k |> ORDER BY s;",
            "TABLE t |> AGGREGATE sum(x) AS s GROUP BY z AS k |> ORDER BY s;",
            "pipe_operator",
        ),
        (
            "TABLESAMPLE",
            "SELECT * FROM t TABLESAMPLE (10 PERCENT) REPEATABLE (0) AS s;",
            "SELECT * FROM t TABLESAMPLE (20 PERCENT) REPEATABLE (0) AS s;",
            "tablesample",
        ),
        // sqlglot: test_databricks.py, test_snowflake.py, test_spark.py
        (
            "OPTIMIZE",
            "OPTIMIZE t WHERE (partition_id = 1 OR partition_id = 2) ZORDER BY (id, `event type`);",
            "OPTIMIZE t WHERE (partition_id = 1 OR partition_id = 2) ZORDER BY (id, `event kind`);",
            "zorder_by",
        ),
        (
            "COPY INTO, Databricks",
            "COPY INTO target FROM `s3://link` FILEFORMAT = AVRO FILES = ('file1', 'file2') COPY_OPTIONS ('mergeSchema'='true');",
            "COPY INTO target FROM `s3://link` FILEFORMAT = JSON FILES = ('file1', 'file2') COPY_OPTIONS ('mergeSchema'='true');",
            "copy_option",
        ),
        (
            "COPY INTO, Snowflake",
            "COPY INTO my_table FROM @db.sch.stage/path/ FILE_FORMAT = (TYPE=CSV NULL_IF=('a', 'b') SKIP_HEADER=1) ON_ERROR = CONTINUE;",
            "COPY INTO my_table FROM @db.sch.stage/path/ FILE_FORMAT = (TYPE=CSV NULL_IF=('a', 'b') SKIP_HEADER=2) ON_ERROR = CONTINUE;",
            "copy_option",
        ),
        (
            "QUALIFY",
            "SELECT i, p, o FROM qt QUALIFY ROW_NUMBER() OVER (PARTITION BY p ORDER BY o) = 1;",
            "SELECT i, p, o FROM qt QUALIFY ROW_NUMBER() OVER (PARTITION BY p ORDER BY o DESC) = 1;",
            "qualify",
        ),
        // Ours
        (
            "Delta table properties",
            "CREATE OR REPLACE TABLE t (id INT, d DATE) USING DELTA PARTITIONED BY (d) TBLPROPERTIES ('a' = '1', delta.x = true);",
            "CREATE OR REPLACE TABLE t (id INT, d DATE) USING DELTA PARTITIONED BY (d) TBLPROPERTIES ('a' = '2', delta.x = true);",
            "table_property",
        ),
        (
            "CLUSTER BY",
            "CREATE TABLE t (id INT, d DATE) CLUSTER BY (id);",
            "CREATE TABLE t (id INT, d DATE) CLUSTER BY (d);",
            "cluster_by",
        ),
        (
            "path with a cast",
            "SELECT raw:a.b[1]::int FROM t;",
            "SELECT raw:a.b[2]::int FROM t;",
            "path_access",
        ),
        (
            "VERSION AS OF",
            "SELECT * FROM t VERSION AS OF 1 AS v JOIN u ON v.a = u.a;",
            "SELECT * FROM t VERSION AS OF 2 AS v JOIN u ON v.a = u.a;",
            "time_travel",
        ),
        (
            "TIMESTAMP AS OF",
            "SELECT * FROM t TIMESTAMP AS OF date_sub(current_date(), 1);",
            "SELECT * FROM t TIMESTAMP AS OF date_sub(current_date(), 2);",
            "time_travel",
        ),
        (
            "NULLS LAST without a direction",
            "SELECT a FROM t ORDER BY a NULLS LAST;",
            "SELECT a FROM t ORDER BY a NULLS FIRST;",
            "order_target",
        ),
        (
            "REPLACE columns",
            "SELECT * REPLACE (a + 1 AS a) FROM t;",
            "SELECT * REPLACE (a + 2 AS a) FROM t;",
            "replace_columns",
        ),
    ];

    /// Hash of every node of `kind`, in order.
    fn hashes_of(tree: &serde_json::Value, kind: &str, out: &mut Vec<String>) {
        if tree["node_type"] == kind {
            out.push(
                tree["structural_hash"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
        }
        for child in tree["children"].as_array().into_iter().flatten() {
            hashes_of(child, kind, out);
        }
    }

    #[test]
    fn warehouse_statements_parse_and_place_the_change() {
        for (what, old, new, kind) in WAREHOUSE_EDITS {
            parse_cst(old);
            parse_cst(new);
            let (mut before, mut after) = (Vec::new(), Vec::new());
            hashes_of(&semantic_tree(old), kind, &mut before);
            hashes_of(&semantic_tree(new), kind, &mut after);
            assert!(!before.is_empty(), "{what}: no {kind}");
            assert_eq!(before.len(), after.len(), "{what}");
            assert_ne!(before, after, "{what}: the change is inside {kind}");
        }
    }

    #[test]
    fn a_path_wildcard_is_part_of_the_tree() {
        // Only named nodes reach the review tree, so an unnamed `[*]` vanished from it.
        let plain = semantic_tree("SELECT raw:store.fruit.type FROM t;");
        let each = semantic_tree("SELECT raw:store.fruit[*].type FROM t;");
        assert_ne!(plain["structural_hash"], each["structural_hash"]);
    }

    #[test]
    fn words_in_unread_sql_are_part_of_the_hash() {
        // `((` never parses. What recovery keeps of `0` is an unnamed token.
        let tree = |source: &str| semantic_tree(source)["structural_hash"].clone();
        let old = "SELECT f((0 0 FROM x;";
        assert_ne!(tree(old), tree("SELECT f((0 1 FROM x;"));
        assert_ne!(tree("SELECT a FROM t WHERE ) 1 2;"), tree("SELECT a FROM t WHERE ) 1 3;"));
        // Spacing is not a word.
        assert_eq!(tree(old), tree("SELECT f((0   0 FROM x;"));
    }

    #[test]
    fn output_is_what_the_shared_library_gives() {
        for (_, old, new, _) in WAREHOUSE_EDITS {
            for source in [*old, *new, "SELEC oops FROM (;", "SELECT 'é界🦀' -- c\n;"] {
                let mut parser = tree_sitter::Parser::new();
                parser
                    .set_language(&tree_sitter_sequel::LANGUAGE.into())
                    .expect("SQL grammar loads");
                let tree = parser.parse(source, None).expect("a tree");
                let cst = node_to_cst(tree.root_node(), source.as_bytes());
                let json = serde_json::to_string(&cst).expect("CST JSON");
                assert_eq!(process_impl(source), sql_parser_lib::process_impl(&json));
            }
        }
    }

    #[test]
    fn clause_words_are_still_names() {
        for word in [
            "version",
            "timestamp",
            "pivot",
            "unpivot",
            "tablesample",
            "percent",
            "bucket",
            "cluster",
            "zorder",
            "extend",
            "aggregate",
            "minus",
            "none",
            "auto",
            "include",
            "optimize",
        ] {
            let alias = parse_cst(&format!("SELECT a FROM t {word};"));
            assert!(
                alias.walk().any(|n| n.node_type == "identifier"
                    && n.is_leaf()
                    && n.text.as_deref() == Some(word)),
                "{word} as an alias"
            );
            parse_cst(&format!(
                "SELECT {word}, x.{word} FROM {word} WHERE {word} = 1;"
            ));
        }
        // These two can also name columns; `pivot (` and the others always open their clause.
        for word in ["version", "timestamp"] {
            parse_cst(&format!("SELECT a FROM t {word}(a);"));
        }
        // QUALIFY is reserved as an alias, but is still a column or table name.
        parse_cst("SELECT qualify, x.qualify FROM qualify WHERE qualify = 1;");
        // A column of a table named `table`, a set operation and an array slice.
        parse_cst("SELECT (table.x) FROM (SELECT 1 AS x) AS `table`;");
        let set = parse_cst("SELECT * FROM a EXCEPT (SELECT * FROM b);");
        assert!(set.walk().any(|n| n.node_type == "set_operation"));
        let slice = parse_cst("SELECT arr[x:y] FROM t;");
        assert!(slice.walk().any(|n| n.node_type == "subscript"));
        assert!(!slice.walk().any(|n| n.node_type == "path_access"));
    }

    #[test]
    fn grammar_id_nonempty() {
        assert!(!SqlParser::grammar_id().is_empty());
    }

    #[test]
    fn language_ids_contain_grammar_id() {
        let gid = SqlParser::grammar_id();
        let ids = SqlParser::language_ids();
        assert!(
            ids.contains(&gid),
            "language_ids {:?} must contain {:?}",
            ids,
            gid
        );
    }

    #[test]
    fn detect_language_known_ext() {
        let r = SqlParser::detect_language("test.sql".to_string(), "".to_string());
        assert_eq!(r.as_str(), "sql");
    }

    #[test]
    fn detect_language_unknown_ext() {
        let r =
            SqlParser::detect_language("test.xyz_notareal_ext_9z8y".to_string(), "".to_string());
        assert_eq!(r.as_str(), "");
    }

    #[test]
    fn process_impl_empty_returns_valid_json() {
        let out = SqlParser::process("".to_string(), "sql".to_string(), "test.sql".to_string());
        t::assert_valid_json(&out, "process(empty)");
    }

    #[test]
    fn process_impl_whitespace_returns_valid_json() {
        let out = SqlParser::process(
            "   \n  ".to_string(),
            "sql".to_string(),
            "test.sql".to_string(),
        );
        t::assert_valid_json(&out, "process(whitespace)");
    }
}
