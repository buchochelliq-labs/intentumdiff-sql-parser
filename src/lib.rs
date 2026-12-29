//! SQL parser plugin - full-parse mode.
//!
//! Handles generic SQL (tree-sitter-sql grammar).
//! Delegates all CST processing to the shared `sql-parser-lib` crate.
//!
//! SQL with Jinja in it (`dbt-sql`) has a reader of its own, in [`dbt`].

use intentumdiff_plugin_sdk::cst::CstNode;
use sql_parser_lib;

mod dbt;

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

/// The name in `:name` or `$name`, as an identifier. `$1` and `?` have none.
///
/// The review compares words of a statement without letter case unless they are names, and most
/// drivers do tell `:id` from `:ID`.
fn parameter_name(node: tree_sitter::Node<'_>, source: &[u8]) -> Option<CstNode> {
    let text = node.utf8_text(source).ok()?;
    let name = text.trim_start_matches([':', '$']).trim_start();
    if !name.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        return None;
    }
    let end = node.end_position();
    Some(CstNode {
        node_type: "identifier".to_string(),
        named: true,
        text: Some(name.to_owned()),
        start_line: end.row as u32,
        start_col: (end.column - name.len()) as u32,
        end_line: end.row as u32,
        end_col: end.column as u32,
        children: Vec::new(),
    })
}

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
    } else if node.kind() == "parameter" {
        parameter_name(node, source).into_iter().collect()
    } else {
        (0..node.named_child_count())
            .filter_map(|i| node.named_child(i))
            .map(|child| node_to_cst(child, source))
            .collect()
    };

    // A named parameter keeps its text beside its name: `:id` and `$id` are two bindings.
    let text = if children.is_empty() || node.kind() == "parameter" {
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
    fn detect_language(filename: String, content: String) -> String {
        let f = filename.to_lowercase();
        if f.ends_with(".sql") && dbt::is_template(&content) {
            dbt::LANGUAGE.to_string()
        } else if f.ends_with(".sql") || f.ends_with(".ddl") || f.ends_with(".dml") {
            "sql".to_string()
        } else {
            String::new()
        }
    }
    fn preprocess_source(source: String) -> String {
        source
    }
    fn example(language: String) -> ExamplePair {
        if language == dbt::LANGUAGE {
            return ExamplePair {
                old: "{{ config(materialized='table') }}\n\nselect order_id, amount\nfrom {{ ref('stg_orders') }}\n{% if is_incremental() %}\nwhere updated_at > (select max(updated_at) from {{ this }})\n{% endif %}\n".to_string(),
                new: "{{ config(materialized='incremental') }}\n\nselect order_id, amount\nfrom {{ ref('stg_payments') }}\n{% if is_incremental() %}\nwhere updated_at >= (select max(updated_at) from {{ this }})\n{% endif %}\n".to_string(),
            };
        }
        ExamplePair {
            old: "SELECT id, name, email\nFROM users\nWHERE active = 1;\n".to_string(),
            new: "SELECT\n    u.id,\n    u.name,\n    u.email,\n    o.total AS order_total\nFROM users u\nLEFT JOIN orders o ON o.user_id = u.id\nWHERE u.active = 1\nORDER BY u.name;\n".to_string(),
        }
    }
    fn process(input: String, language: String, _filename: String) -> String {
        if language == dbt::LANGUAGE {
            return dbt::process(&input);
        }
        process_impl(&input)
    }
    fn trivia_node_types() -> Vec<String> {
        sql_parser_lib::TRIVIA
            .iter()
            .map(|s| s.to_string())
            .collect()
    }
    fn language_ids() -> Vec<String> {
        vec!["sql".to_string(), dbt::LANGUAGE.to_string()]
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
        SqlParser::process(source.to_string(), SqlParser::detect_language("a.sql".to_string(), source.to_string()), String::new())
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
            ("model.sql", "select * from {{ ref('a') }}", "dbt-sql"),
            ("macro.sql", "{% macro a() %}{% endmacro %}", "dbt-sql"),
            ("array.sql", "select '{{1}}'::int[]", "sql"),
            ("example.dml", "", "sql"),
            ("notes.unrecognised-extension", "", ""),
        ],
        grammar_id: "sql",
        language_ids: ["sql", "dbt-sql"],
        samples: [
            &SqlParser::example("sql".to_string()).old,
            &SqlParser::example("sql".to_string()).new,
            &SqlParser::example("dbt-sql".to_string()).old,
            &SqlParser::example("dbt-sql".to_string()).new,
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
        // Everyday SQL that went to error recovery. Ours, unless marked `sqlglot`.
        (
            "sqlglot: INTERVAL with a unit",
            "SELECT DATE_ADD(x, INTERVAL '1' YEAR), CURRENT_DATE - INTERVAL 7 DAYS;",
            "SELECT DATE_ADD(x, INTERVAL '1' YEAR), CURRENT_DATE - INTERVAL 7 HOURS;",
            "interval",
        ),
        (
            "text of an INTERVAL",
            "SELECT INTERVAL '1 day';",
            "SELECT INTERVAL '2 day';",
            "interval",
        ),
        (
            "INTERVAL range",
            "SELECT CAST(x AS INTERVAL DAY TO SECOND) FROM t;",
            "SELECT CAST(x AS INTERVAL DAY TO MINUTE) FROM t;",
            "cast",
        ),
        (
            "unary minus",
            "SELECT SUM(-amount), -(a + b) FROM t;",
            "SELECT SUM(+amount), -(a + b) FROM t;",
            "unary_expression",
        ),
        (
            "AT TIME ZONE",
            "SELECT ts AT TIME ZONE 'UTC' FROM t;",
            "SELECT ts AT TIME ZONE 'CET' FROM t;",
            "binary_expression",
        ),
        (
            "ESCAPE",
            "SELECT a FROM t WHERE b LIKE '%!%%' ESCAPE '!';",
            "SELECT a FROM t WHERE b LIKE '%!%%' ESCAPE '?';",
            "where",
        ),
        (
            "RLIKE",
            "SELECT a FROM t WHERE b RLIKE 'x' AND c NOT RLIKE 'y';",
            "SELECT a FROM t WHERE b RLIKE 'x' AND c RLIKE 'y';",
            "where",
        ),
        (
            "named arguments",
            "SELECT * FROM TABLE(FLATTEN(input => t.a, outer => TRUE)) AS f;",
            "SELECT * FROM TABLE(FLATTEN(input => t.a, outer => FALSE)) AS f;",
            "invocation",
        ),
        (
            "sqlglot: WITHIN GROUP",
            "SELECT PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY salary) FROM employees;",
            "SELECT PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY salary DESC) FROM employees;",
            "within_group",
        ),
        (
            "sqlglot: IGNORE NULLS",
            "SELECT LAG(x) IGNORE NULLS OVER (PARTITION BY y ORDER BY z);",
            "SELECT LAG(x) RESPECT NULLS OVER (PARTITION BY y ORDER BY z);",
            "window_function",
        ),
        (
            "named windows",
            "SELECT SUM(a) OVER (w ORDER BY b), SUM(a) OVER v FROM t WINDOW w AS (PARTITION BY c), v AS (ORDER BY d);",
            "SELECT SUM(a) OVER (w ORDER BY b), SUM(a) OVER v FROM t WINDOW w AS (PARTITION BY c), v AS (ORDER BY e);",
            "window_clause",
        ),
        (
            "array literals",
            "SELECT [1, 2], ARRAY(1, ARRAY(0)) FROM t;",
            "SELECT [1, 2], ARRAY(1, ARRAY(1)) FROM t;",
            "array",
        ),
        (
            "nested types",
            "CREATE TABLE t (a ARRAY<STRING>, b STRUCT<c: MAP<STRING, INT>, name: STRING>);",
            "CREATE TABLE t (a ARRAY<STRING>, b STRUCT<c: MAP<STRING, DATE>, name: STRING>);",
            "generic_type",
        ),
        (
            "parameters",
            "SELECT $1, :name FROM t WHERE a = :limit;",
            "SELECT $2, :name FROM t WHERE a = :limit;",
            "select",
        ),
        (
            "SUBSTRING FROM",
            "SELECT SUBSTRING(a FROM 2 FOR 3), TRIM(BOTH 'x' FROM b) FROM t;",
            "SELECT SUBSTRING(a FROM 2 FOR 4), TRIM(BOTH 'x' FROM b) FROM t;",
            "invocation",
        ),
        (
            "field of a value",
            "SELECT items[0].price, f(x).name FROM t;",
            "SELECT items[0].cost, f(x).name FROM t;",
            "field_access",
        ),
        (
            "ANTI JOIN",
            "SELECT * FROM a LEFT ANTI JOIN b ON a.x = b.x;",
            "SELECT * FROM a LEFT SEMI JOIN b ON a.x = b.x;",
            "join",
        ),
        (
            "NATURAL JOIN",
            "SELECT * FROM a NATURAL JOIN b;",
            "SELECT * FROM a NATURAL JOIN c;",
            "join",
        ),
        (
            "LATERAL FLATTEN",
            "SELECT f.value FROM t, LATERAL FLATTEN(input => t.a) f WHERE f.value > 1;",
            "SELECT f.value FROM t, LATERAL FLATTEN(input => t.b) f WHERE f.value > 1;",
            "relation",
        ),
        (
            "LATERAL VIEW",
            "SELECT b, e FROM t LATERAL VIEW OUTER POSEXPLODE(c) y AS d, e WHERE b > 1;",
            "SELECT b, e FROM t LATERAL VIEW POSEXPLODE(c) y AS d, e WHERE b > 1;",
            "lateral_view",
        ),
        (
            "set operation in parentheses",
            "(SELECT a FROM t) UNION ALL (SELECT b FROM u) ORDER BY 1 LIMIT 5;",
            "(SELECT a FROM t) UNION ALL (SELECT b FROM u) ORDER BY 1 LIMIT 6;",
            "limit",
        ),
        (
            "MINUS",
            "SELECT a FROM t WHERE a > 1 MINUS SELECT a FROM u;",
            "SELECT a FROM t WHERE a > 1 INTERSECT SELECT a FROM u;",
            "set_operation",
        ),
        (
            "FETCH",
            "SELECT a FROM t ORDER BY a OFFSET 5 ROWS FETCH NEXT 10 ROWS ONLY;",
            "SELECT a FROM t ORDER BY a OFFSET 5 ROWS FETCH NEXT 20 ROWS ONLY;",
            "fetch",
        ),
        (
            "FOR UPDATE after a table",
            "SELECT a FROM t FOR UPDATE;",
            "SELECT a FROM t FOR SHARE;",
            "relation",
        ),
        (
            "DEFAULT before NOT NULL",
            "CREATE TABLE t (n INT DEFAULT 0 NOT NULL, d DATE DEFAULT now() NOT NULL);",
            "CREATE TABLE t (n INT DEFAULT 1 NOT NULL, d DATE DEFAULT now() NOT NULL);",
            "column_definition",
        ),
        (
            "FOR UPDATE",
            "SELECT a FROM t WHERE id = 1 FOR UPDATE SKIP LOCKED;",
            "SELECT a FROM t WHERE id = 1 FOR UPDATE NOWAIT;",
            "from",
        ),
        (
            "GROUPING SETS",
            "SELECT a, SUM(b) FROM t GROUP BY GROUPING SETS ((a), (a, b)) HAVING SUM(b) > 1;",
            "SELECT a, SUM(b) FROM t GROUP BY GROUPING SETS ((a), (a, c)) HAVING SUM(b) > 1;",
            "grouping_sets",
        ),
        (
            "GROUP BY ALL",
            "SELECT a, SUM(b) FROM t GROUP BY ALL ORDER BY a;",
            "SELECT a, SUM(b) FROM t GROUP BY a ORDER BY a;",
            "group_by",
        ),
        (
            "VALUES as a table",
            "SELECT * FROM VALUES (1, 'a'), (2, 'b') AS v(x, y);",
            "SELECT * FROM VALUES (1, 'a'), (2, 'c') AS v(x, y);",
            "values",
        ),
        (
            "SAMPLE",
            "SELECT * FROM t SAMPLE (10) SEED (1);",
            "SELECT * FROM t SAMPLE (20) SEED (1);",
            "tablesample",
        ),
        (
            "ON CONFLICT target",
            "INSERT INTO t (a, b) VALUES (1, 2) ON CONFLICT (a) DO UPDATE SET b = EXCLUDED.b;",
            "INSERT INTO t (a, b) VALUES (1, 2) ON CONFLICT (b) DO UPDATE SET b = EXCLUDED.b;",
            "insert",
        ),
        (
            "INSERT OVERWRITE a partition",
            "INSERT OVERWRITE TABLE t PARTITION (ds = '2020', hr) SELECT a FROM u;",
            "INSERT OVERWRITE TABLE t PARTITION (ds = '2021', hr) SELECT a FROM u;",
            "table_partition",
        ),
        (
            "REPLACE WHERE",
            "INSERT INTO t REPLACE WHERE d > 1 SELECT a FROM u;",
            "INSERT INTO t REPLACE WHERE d > 2 SELECT a FROM u;",
            "insert",
        ),
        (
            "DELETE USING",
            "DELETE FROM t USING u WHERE t.a = u.a;",
            "DELETE FROM t USING u WHERE t.a = u.b;",
            "where",
        ),
        (
            "MERGE with every column",
            "MERGE INTO t USING s ON t.a = s.a WHEN MATCHED THEN UPDATE SET * WHEN NOT MATCHED THEN INSERT *;",
            "MERGE INTO t USING s ON t.a = s.a WHEN MATCHED THEN UPDATE SET b = s.b WHEN NOT MATCHED THEN INSERT *;",
            "when_clause",
        ),
        (
            "MERGE by source",
            "MERGE INTO t USING s ON t.a = s.a WHEN NOT MATCHED BY SOURCE AND t.c < 5 THEN UPDATE SET c = 'x';",
            "MERGE INTO t USING s ON t.a = s.a WHEN NOT MATCHED BY SOURCE AND t.c < 6 THEN UPDATE SET c = 'x';",
            "when_clause",
        ),
        (
            "GRANT",
            "GRANT SELECT, INSERT ON TABLE db.t TO ROLE analyst;",
            "GRANT SELECT, UPDATE ON TABLE db.t TO ROLE analyst;",
            "grant",
        ),
        (
            "REVOKE",
            "REVOKE USAGE ON ALL TABLES IN SCHEMA db.s FROM ROLE r;",
            "REVOKE USAGE ON ALL TABLES IN SCHEMA db.s FROM ROLE q;",
            "revoke",
        ),
        (
            "USE",
            "USE CATALOG main;",
            "USE CATALOG dev;",
            "command",
        ),
        (
            "CALL",
            "CALL sys.refresh(1, 'x');",
            "CALL sys.refresh(2, 'x');",
            "command",
        ),
        (
            "COMMIT on its own",
            "COMMIT;",
            "ROLLBACK;",
            "statement",
        ),
        (
            "DECLARE",
            "DECLARE OR REPLACE VARIABLE x INT DEFAULT 5;",
            "DECLARE OR REPLACE VARIABLE x INT DEFAULT 6;",
            "declare_variable",
        ),
        (
            "identity column",
            "CREATE TABLE t (id BIGINT GENERATED ALWAYS AS IDENTITY (START WITH 1 INCREMENT BY 1));",
            "CREATE TABLE t (id BIGINT GENERATED ALWAYS AS IDENTITY (START WITH 1 INCREMENT BY 2));",
            "identity_column",
        ),
        (
            "named foreign key",
            "CREATE TABLE t (b INT, CONSTRAINT fk FOREIGN KEY (b) REFERENCES u (c), CHECK (b > 0 AND b IS NOT NULL));",
            "CREATE TABLE t (b INT, CONSTRAINT fk FOREIGN KEY (b) REFERENCES u (d), CHECK (b > 0 AND b IS NOT NULL));",
            "constraint",
        ),
        (
            "CLONE",
            "CREATE TABLE t SHALLOW CLONE u;",
            "CREATE TABLE t DEEP CLONE u;",
            "table_clone",
        ),
        (
            "view with comments",
            "CREATE OR REPLACE VIEW v (a COMMENT 'x', b) COMMENT 'view' AS SELECT a, b FROM t;",
            "CREATE OR REPLACE VIEW v (a COMMENT 'y', b) COMMENT 'view' AS SELECT a, b FROM t;",
            "create_view",
        ),
        (
            "streaming table",
            "CREATE OR REFRESH STREAMING TABLE t (CONSTRAINT ok EXPECT (a IS NOT NULL) ON VIOLATION DROP ROW) AS SELECT * FROM STREAM(u);",
            "CREATE OR REFRESH STREAMING TABLE t (CONSTRAINT ok EXPECT (a IS NOT NULL) ON VIOLATION FAIL UPDATE) AS SELECT * FROM STREAM(u);",
            "expectation",
        ),
        (
            "any other object",
            "CREATE OR REPLACE TASK k WAREHOUSE = wh SCHEDULE = '5 minutes' AS INSERT INTO t SELECT a FROM u;",
            "CREATE OR REPLACE TASK k WAREHOUSE = wh SCHEDULE = '9 minutes' AS INSERT INTO t SELECT a FROM u;",
            "object_property",
        ),
        (
            "ALTER TABLE properties",
            "ALTER TABLE t SET TBLPROPERTIES ('a' = 'b');",
            "ALTER TABLE t SET TBLPROPERTIES ('a' = 'c');",
            "set_properties",
        ),
        (
            "ALTER another object",
            "ALTER WAREHOUSE w SET WAREHOUSE_SIZE = 'LARGE';",
            "ALTER WAREHOUSE w SET WAREHOUSE_SIZE = 'SMALL';",
            "alter_object",
        ),
        (
            "DROP several",
            "DROP TABLE IF EXISTS a, b CASCADE;",
            "DROP TABLE IF EXISTS a, c CASCADE;",
            "drop_table",
        ),
        (
            "Snowflake time travel",
            "SELECT * FROM t AT (OFFSET => -60) AS x;",
            "SELECT * FROM t BEFORE (OFFSET => -60) AS x;",
            "time_travel",
        ),
        (
            "FLATTEN after a join",
            "SELECT * FROM a JOIN b ON a.x = b.x, LATERAL FLATTEN(input => a.y) f;",
            "SELECT * FROM a JOIN b ON a.x = b.x, LATERAL FLATTEN(input => a.z) f;",
            "relation",
        ),
        (
            "path into a call",
            "SELECT PARSE_JSON(x):y[0], $1:a::int FROM t;",
            "SELECT PARSE_JSON(x):y[1], $1:a::int FROM t;",
            "path_access",
        ),
        (
            "procedure with a block",
            "CREATE PROCEDURE p AS BEGIN UPDATE t SET a = 1 WHERE b = 2; END;",
            "CREATE PROCEDURE p AS BEGIN UPDATE t SET a = 1 WHERE b = 3; END;",
            "block",
        ),
        (
            "IF in a block",
            "CREATE PROCEDURE p(a INT) AS BEGIN IF a IS NULL THEN RAISE missing; ELSE UPDATE t SET b = a; END IF; END;",
            "CREATE PROCEDURE p(a INT) AS BEGIN IF a IS NULL THEN RAISE missing; ELSE UPDATE t SET c = a; END IF; END;",
            "if_statement",
        ),
        (
            "object literal",
            "SELECT {'a': 1, 'b': [2]} FROM t;",
            "SELECT {'a': 1, 'b': [3]} FROM t;",
            "object_literal",
        ),
        (
            "SHOW",
            "SHOW GRANTS ON TABLE t;",
            "SHOW GRANTS ON TABLE u;",
            "command",
        ),
        (
            "procedure",
            "CREATE OR REPLACE PROCEDURE p(a INT) RETURNS STRING LANGUAGE SQL AS $$ BEGIN RETURN 1; END; $$;",
            "CREATE OR REPLACE PROCEDURE p(a INT) RETURNS STRING LANGUAGE SQL AS $$ BEGIN RETURN 2; END; $$;",
            "create_function",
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
    fn new_clause_words_are_still_names() {
        // Each of these opens a clause added with the everyday SQL above.
        for source in [
            "SELECT a at, b before FROM t at;",
            "SELECT a FROM t at (a, b);",
            "SELECT 1 limit;",
            "SELECT 1 offset;",
            "SELECT COALESCE(values, 0), x IN (values + 1, 2) FROM values;",
            "SELECT CAST(a AS ARRAY), b::map, c::struct FROM t;",
            "REPLACE INTO table SELECT id FROM u;",
            "SET variable = 1;",
            "SELECT INTERVAL '1 day' + '2 hours'::interval;",
            "SELECT day, month, x.year, hour FROM t WHERE minute = 1;",
            "SELECT a sort, b cluster FROM t sort JOIN u cluster ON sort.a = cluster.a;",
            "SELECT 1 minus, f(a) escape FROM t offset, u distribute;",
            "CREATE FUNCTION f(map INT, struct INT) RETURNS INT RETURN map + struct;",
            "SELECT share, skip, next, target, source, clone, run, grant FROM t;",
            "CREATE TABLE t (id char(36) DEFAULT (uuid()));",
            "CREATE TABLE t (a INT CONSTRAINT 'x' CHECK (a > 0), CONSTRAINT 'y' CHECK (a < 9));",
        ] {
            parse_cst(source);
        }
        // A sign before digits is part of the number, and before anything else an operator.
        let number = parse_cst("SELECT -5;");
        assert!(!number.walk().any(|n| n.node_type == "unary_expression"));
        let minus = semantic_tree("SELECT -a FROM t;");
        let plain = semantic_tree("SELECT a FROM t;");
        assert_ne!(minus["structural_hash"], plain["structural_hash"]);
    }

    #[test]
    fn a_statement_can_follow_a_function_that_returns_an_expression() {
        // RETURN took the `;` for itself, so a second one was needed.
        let source = "CREATE FUNCTION f(a INT) RETURNS INT RETURN a + 1; SELECT 1;";
        assert_eq!(
            top_level_statement_types(source),
            ["create_function", "select"]
        );
    }

    #[test]
    fn a_parameter_has_its_name_in_the_tree() {
        for (source, name, column) in [
            ("SELECT :Id;", Some("Id"), 8),
            ("SELECT $Id;", Some("Id"), 8),
            ("SELECT $1;", None, 0),
            ("SELECT ?;", None, 0),
        ] {
            let cst = parse_cst(source);
            let parameter = cst
                .walk()
                .find(|node| node.node_type == "parameter")
                .expect("a parameter");
            let child = parameter.children.first();
            assert_eq!(child.and_then(|c| c.text.as_deref()), name, "{source}");
            assert_eq!(child.map_or(0, |c| c.start_col), column, "{source}");
        }
        let hash = |source: &str| semantic_tree(source)["structural_hash"].clone();
        assert_ne!(hash("SELECT $1;"), hash("SELECT $2;"));
        // Two bindings against one.
        assert_ne!(hash("SELECT :id, $id;"), hash("SELECT :id, :id;"));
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
        assert_ne!(
            tree("SELECT a FROM t WHERE ) 1 2;"),
            tree("SELECT a FROM t WHERE ) 1 3;")
        );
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
