# intentumdiff-sql-parser

[![CI](https://github.com/buchochelliq-labs/intentumdiff-sql-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/buchochelliq-labs/intentumdiff-sql-parser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Rust 1.95](https://img.shields.io/badge/rust-1.95-orange.svg)](https://www.rust-lang.org/)

The **sql parser plugin** for IntentumDiff — a Wasm component (WASI p2, Component Model)
implementing the `intentdiff:plugin` parser interface: it emits a deterministic
`SemanticNode` tree for sql sources.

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

Besides standard SQL, the grammar reads the common Databricks, Spark and Snowflake forms: Delta
table clauses, `CLUSTER BY`, `OPTIMIZE ... ZORDER BY`, `COPY INTO`, `QUALIFY`, `PIVOT` and
`UNPIVOT`, `TABLESAMPLE`, `VERSION` and `TIMESTAMP AS OF`, `SELECT * EXCEPT`, paths such as
`raw:a.b[1]`, and queries with the `|>` pipe.

These are not read yet. A file that uses one is reported as changed, without a detailed review:

- `QUALIFY` in a query with no `FROM`
- `COPY INTO ... WITH (...)`, as in Azure Synapse, and `$1` columns of a staged file
- Snowflake's `SAMPLE` as a short form of `TABLESAMPLE`
- `CLUSTER BY`, `DISTRIBUTE BY` and `SORT BY` in a query
- a pipe that starts with `VALUES`, or that uses `LATERAL VIEW`
- `CREATE TABLE ... CLUSTER BY` with neither columns nor a query

`qualify` cannot be an unquoted table alias, because it starts a clause.

## Provenance

Migrated files-only (no history) from the IntentumDiff monorepo
(`buchochelliq-labs/intentumdiff`), which remains the archive of record.

License: MIT.
