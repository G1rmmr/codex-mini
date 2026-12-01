use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=assets/codex-mini.res");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let resource =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/codex-mini.res");
        println!("cargo:rustc-link-arg-bin=codex-mini={}", resource.display());
    }
}
