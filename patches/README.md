# IntentumDiff Patched Crates

This directory contains local crate patches used by the Rust engine and parser
workspace. Keep this set small. Every patch must have a clear reason, a removal
path, and tests that would fail if the patch stopped doing its job.

## Why Patches Exist

Patches are allowed only for release-critical reasons:

| Category | Crates | Why it exists | Removal path |
| --- | --- | --- | --- |
| Windows/AppControl build stability | `tree-sitter`, `tree-sitter-asm`, `tree-sitter-clojure`, `tree-sitter-dart`, `tree-sitter-dockerfile`, `tree-sitter-r`, `tree-sitter-squirrel`, `tree-sitter-typescript` | Some upstream crates rely on generated build scripts, missing vendored C sources, or build behavior that fails under Windows Application Control and WASI builds. The patches make native tests and Wasm parser builds deterministic. | Upstream the build-script/source changes, or switch to upstream versions that vendor the required sources and support the host/WASI split cleanly. |
| Missing or disabled grammar sources | `tree-sitter-abap`, `tree-sitter-freebasic`, `tree-sitter-pascal` | These grammars are not in a shape that can be consumed directly by the release parser workspace. | Replace with maintained upstream grammar crates or retire the language until a Rust/Wasm FullParse grammar is available. |
| Grammar correctness | `tree-sitter-sequel` (`grammar.js`, the regenerated `src/parser.c`, `src/grammar.json` and `src/node-types.json`, the prebuilt `lib/libtree_sitter_sequel.a` linked for `wasm32-wasip2`, and `build.rs`) | (1) The grammar had no `CREATE DOMAIN` or `CREATE OPERATOR`: both fell into error recovery, and an ERROR holding only keywords maps to no semantic node, so the statement vanished (sql-parser#6). New `create_domain` (name, optional `AS`, type, `COLLATE` / `DEFAULT` / `[CONSTRAINT n] NULL / NOT NULL / CHECK (...)`) and `create_operator` (optionally schema-qualified operator symbol, then `(name [= type / operator / OPERATOR(...)], ...)`) rules, plus `keyword_domain` / `keyword_operator`. (2) `HAVING` was only accepted after `GROUP BY`, so without it the keyword was lexed as a table alias and the predicate went through error recovery: the predicate was dropped and parsing cost about 5x more fuel per statement, enough to exhaust the CLI budget at about 20 statements (sql-parser#7). `from` now takes `GROUP BY ... [HAVING ...]` or a bare `HAVING <expr>`. `GROUP BY` trees are unchanged. (3) `build.rs` now names `src/parser.c` and `src/scanner.c` with `rerun-if-changed`; cc's `rerun-if-env-changed` lines had switched off cargo's file check, so a regenerated parser was never recompiled for native tests. Tests: `create_domain_and_create_operator_are_statements`, `having_without_group_by_is_a_having_clause`. (4) Everyday Databricks, Spark and Snowflake SQL went to error recovery, so the whole file was not reviewed (core#398). New `using_format`, `cluster_by`, `table_property`, `zorder_by`, `copy_into`, `except_columns`, `replace_columns`, `qualify`, `pivot`, `unpivot`, `tablesample`, `time_travel`, `path_access` and `pipe_query` rules, `CREATE OR REPLACE TABLE`, `NULLS FIRST` / `LAST` without a direction, and any text between backticks. `qualify` can no longer be an unquoted table alias. Tests: `warehouse_statements_parse_and_place_the_change`, `clause_words_are_still_names`. (5) Everyday SQL in every dialect still had syntax errors that the review did not show, because an ERROR node without names is not exported: `-a`, `INTERVAL '1' DAY`, `ON CONFLICT (a)`, `DELETE ... USING`, `DEFAULT 0 NOT NULL`, `GRANT`, `USE`, `CREATE STAGE` and many more. New rules are marked `IntentumDiff patch` in `grammar.js`. `CREATE FUNCTION ... RETURN x` no longer takes the `;` that ends it. Tests: `warehouse_statements_parse_and_place_the_change`, `new_clause_words_are_still_names`, `a_statement_can_follow_a_function_that_returns_an_expression`. Generating takes about 4 minutes and 7 GB of memory. Keep it that way: (a) put what is between brackets in a hidden rule of its own, with the closing bracket outside, or its states are copied for every place an expression can stand; (b) split a long list of optional clauses into a chain of rules (`_after_from`), because each `optional` doubles the productions; (c) do not add a token that matches the same text as `_identifier`, which switches off keyword detection for the whole grammar; (d) check `LARGE_STATE_COUNT` (1291 now), since every state with more than 64 entries makes the component about 1.8 KB larger, and `STATE_COUNT` (25235 now), which cannot pass 65535. Regenerate with tree-sitter CLI 0.24.7 (`tree-sitter generate --abi 14 grammar.js`; it reproduces the committed parser, grammar.json and node-types.json byte for byte from the unmodified grammar) and rebuild the archive with wasi-sdk 28 (`clang --target=wasm32-wasip2 --sysroot=<wasi-sysroot> -std=c11 -O2 -Isrc -c` on `src/parser.c` and `src/scanner.c`, then `llvm-ar crs` as `tree-sitter-sequel_parser.o` and `tree-sitter-sequel_scanner.o`). | Upstream the rules to tree-sitter-sql and move to a release with them. |
| Supply-chain and release determinism | `quote`, `serde_core`, `serde_json`, `wit-bindgen-rust-macro`, `zmij` | These are pinned local copies used to stabilize release builds and avoid dependency behavior that breaks the native wheel/Wasm build contract. | Remove once upstream versions satisfy the release constraints without local edits. |

## Rules For New Patches

- Prefer upstream crates first.
- Prefer a small target-aware `build.rs` patch over broad source changes.
- Do not patch to hide parser correctness failures.
- Do not patch to bypass security checks.
- Add a comment in the root `Cargo.toml` patch section if the reason is not obvious.
- Add or update a focused test before adding a patch.

## Review Checklist

- Can this be solved by upgrading the crate?
- Can this be upstreamed?
- Does the patch affect native tests, Wasm builds, or both?
- Is the patch still needed on Windows ARM64?
- Is the patch still needed after moving parser crates under `crates/parsers/`?

## Parser Crate Layout

Parser crates live under a dedicated parser namespace so the engine, SDK,
renderers, and parser implementations are visually separated.

Target layout:

```text
crates/
  parsers/
    python-parser/
    json-parser/
    ...
  rust-core-host/
  index-engine/
  renderers/
    terminal-renderer/
    patch-renderer/
    html-renderer/
    llm-renderer/
  sdk/
  patches/
```

Only parser crates are grouped today. Renderer/core grouping is intentionally
left as a smaller follow-up so parser path churn does not hide engine changes.
