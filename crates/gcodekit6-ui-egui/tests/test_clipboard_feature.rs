//! The system clipboard is compiled in: the workspace's `eframe` dependency turns off its
//! default features, and without `clipboard` egui-winit only simulates a clipboard inside the
//! app, so Ctrl+C in the G-code editor or the console and every Copy button copied nowhere.

#[test]
fn test_clipboard_feature_eframe_enables_the_system_clipboard() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let text = std::fs::read_to_string(&manifest).expect("read the workspace manifest");
    let eframe = text
        .lines()
        .find(|line| line.starts_with("eframe = {") && line.contains("version"))
        .expect("the workspace eframe dependency");
    assert!(
        eframe.contains("\"clipboard\""),
        "eframe without the clipboard feature: {eframe}"
    );
}
