fn main() {
    // The app icon is embedded in the executable by this script, but
    // `tauri_build` does not ask Cargo to rerun it when an icon changes: an
    // incremental build would keep the old icon.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
