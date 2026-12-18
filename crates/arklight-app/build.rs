// RAM lighting (SMBus through OpenRGB), CPU temperature and fan control all
// need admin rights, so the manifest asks Windows to always start ArkSense as admin.
fn main() {
    let windows = tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows-app-manifest.xml"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri build script failed");
}
