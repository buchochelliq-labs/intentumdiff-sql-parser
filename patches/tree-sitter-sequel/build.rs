fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let target = std::env::var("TARGET").unwrap_or_default();
    if target == "wasm32-wasip2" {
        println!("cargo:rustc-link-lib=static=tree_sitter_sequel");
        println!("cargo:rustc-link-search=native={}/lib", manifest);
        println!("cargo:rerun-if-changed=lib/libtree_sitter_sequel.a");
        return;
    }

    // cc's rerun-if-env-changed lines switch off cargo's default "any file changed" check,
    // so name the C sources or a regenerated parser.c would never be recompiled natively.
    println!("cargo:rerun-if-changed=src/parser.c");
    println!("cargo:rerun-if-changed=src/scanner.c");

    let mut cfg = cc::Build::new();
    cfg
        .include("src");
    if std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "msvc" {
        cfg.flag("-utf-8");
    }
    cfg
        .file("src/parser.c")
        .file("src/scanner.c")
        .compile("tree_sitter_sequel");
}
