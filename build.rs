// Embed a manifest asking Windows to run the app as administrator
// (PawnIO needs it for motherboard, RAM and fan access).
use embed_manifest::{embed_manifest, manifest::ExecutionLevel, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new()
            .set_icon("assets/rgbit.ico")
            .set("ProductName", "RGBit")
            .set("FileDescription", "RGBit lighting and cooling control")
            .compile()
            .expect("unable to embed application icon");
    }
    println!("cargo:rerun-if-changed=assets/rgbit.ico");
    println!("cargo:rerun-if-env-changed=RGBAPP_NO_MANIFEST");
    // RGBAPP_NO_MANIFEST=1 skips it, so `cargo test` can run without elevation.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() && std::env::var_os("RGBAPP_NO_MANIFEST").is_none() {
        embed_manifest(new_manifest("RGBit").requested_execution_level(ExecutionLevel::RequireAdministrator))
            .expect("unable to embed manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
