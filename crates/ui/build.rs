//! Tauri's build step. It reads `tauri.conf.json` and generates the glue code the window needs.
//! The page under `ui/` is embedded at build time, so a change to it must rebuild the binary;
//! without the `rerun-if-changed` line the screen tests could drive a stale page.
fn main() {
    println!("cargo:rerun-if-changed=ui");
    tauri_build::build();
}
