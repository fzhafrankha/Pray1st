fn main() {
    // The Slint UI exists only in the Android build; host `cargo test` skips it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        slint_build::compile("ui/app.slint").expect("compile ui/app.slint");
    }
}
