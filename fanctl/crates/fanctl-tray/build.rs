// Embed a manifest that asks for administrator rights (PawnIO needs them) and
// turns on per-monitor DPI awareness. Works for both MSVC and GNU targets.
fn main() {
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        use embed_manifest::manifest::ExecutionLevel;
        use embed_manifest::{embed_manifest, new_manifest};
        embed_manifest(
            new_manifest("fanctl-tray")
                .requested_execution_level(ExecutionLevel::RequireAdministrator),
        )
        .expect("unable to embed manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
