use std::collections::HashMap;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let shared = manifest_dir.join("../ui/slint");
    println!("cargo:rerun-if-changed={}", shared.display());
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([("pray1st".to_string(), shared)]));
    slint_build::compile_with_config("ui/app.slint", config).expect("compile ui/app.slint");
}
