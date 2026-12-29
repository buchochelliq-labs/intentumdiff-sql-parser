# intentumdiff-sql-parser

[![CI](https://github.com/buchochelliq-labs/intentumdiff-sql-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/buchochelliq-labs/intentumdiff-sql-parser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust 1.95](https://img.shields.io/badge/rust-1.95-orange.svg)](https://www.rust-lang.org/)

The **sql parser plugin** for IntentumDiff — a Wasm component (WASI p2, Component Model)
implementing the `intentdiff:plugin` parser interface: it emits a deterministic
`SemanticNode` tree for sql sources.

## dbt models

The component reads two languages. `sql` uses the tree-sitter grammar. `dbt-sql` is for `.sql` files
with Jinja in them, and has a reader of its own in `src/dbt/`:

| File | What it does |
|---|---|
| `jinja.rs` | finds the tags, how they nest and what can follow what, and parses their expressions |
| `lexer.rs` | reads the SQL between the tags as tokens, with strings and comments that go on across a tag |
| `build.rs` | gives the tokens a shape: blocks, brackets, clauses, list items |
| `node.rs` | writes the tree. Each hash covers every token of its node |

It does not check the SQL, and it never drops a token. A tag that does not close is an error.

## Build

```bash
cargo build --release --target wasm32-wasip2
```

Toolchain: Rust 1.93.0 (pinned in CI). Tests: `cargo test`.

CI is a thin caller of the reusable `parser-ci.yml` owned by
[intentumdiff-plugin-sdk](https://github.com/buchochelliq-labs/intentumdiff-plugin-sdk) —
parser-CI fixes happen once there, not per parser repo. The `.claude/skills/` copies are
stamped from the SDK master; edits belong there.

## Warehouse SQL

Besides standard SQL, the grammar reads the common Databricks, Spark, Snowflake and Postgres forms:

- Tables: Delta table clauses, `CLUSTER BY`, `CLONE`, identity columns, `ARRAY<...>`, `MAP<...>` and
  `STRUCT<...>` types, streaming tables with expectations, `OPTIMIZE ... ZORDER BY`, `COPY INTO`
- Queries: `QUALIFY`, `PIVOT` and `UNPIVOT`, `TABLESAMPLE`, time travel, `LATERAL FLATTEN`,
  `LATERAL VIEW`, `LEFT SEMI` and `ANTI JOIN`, `GROUPING SETS`, `SELECT * EXCEPT`, paths such as
  `raw:a.b[1]`, `INTERVAL '1' DAY`, `AT TIME ZONE`, `WITHIN GROUP`, and queries with the `|>` pipe
- Changes to data: `ON CONFLICT (column)`, `DELETE ... USING`, `INSERT ... REPLACE WHERE`, and `MERGE`
  with `UPDATE SET *`, `INSERT *` and `NOT MATCHED BY SOURCE`
- Other statements: `GRANT` and `REVOKE`, `DECLARE`, `USE`, `CALL`, `SHOW`, `DESCRIBE`, `COMMIT`, and
  `CREATE`, `ALTER` and `DROP` for any other object, such as a volume, stage, stream or task

These are not read yet. A file that uses one is reported as changed, without a detailed review:

- `MINUS` straight after a table name (`FROM t MINUS SELECT ...`); after `WHERE` or `GROUP BY` it is read
- `WHERE` or `QUALIFY` in a query with no `FROM`
- `CLUSTER BY`, `DISTRIBUTE BY` and `SORT BY` in a query
- `STREAM f(...)`, without brackets around the function
- strings with a backslash before the quote (`'it\'s'`)
- a pipe that starts with `VALUES`, or that uses `LATERAL VIEW`
- Hive's `FROM ... INSERT` and `SELECT TRANSFORM ... USING`

These words start a clause, so they cannot be an unquoted table alias: `qualify`, `fetch`, `lateral`,
`natural`. `try_cast` and `safe_cast` cannot name a column. `ignore`, `respect` and `within` cannot be an unquoted alias of a function call without `AS`.

## Provenance

Migrated files-only (no history) from the IntentumDiff monorepo
(`buchochelliq-labs/intentumdiff`), which remains the archive of record.

License: MIT.
