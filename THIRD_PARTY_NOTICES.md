# Third-party notices

This repository vendors patched third-party crates under `patches/` (build-script
stabilization; see each directory's own license file): the base build chain
(`quote`, `serde_core`, `serde_json`, `zmij`, `wit-bindgen-rust-macro`, `tree-sitter`)
and, where present, this language's grammar crate(s):

- `tree-sitter-sequel`

Some test statements in `src/lib.rs` are adapted from other projects' test suites. No code of
theirs is included:

- Apache Spark 4.0.0 (`sql/core/src/test/resources/sql-tests/inputs`), Apache License 2.0
- sqlglot (`tests/dialects`), MIT License, Copyright (c) Toby Mao

All other dependencies are consumed unmodified from crates.io under their declared licenses.
