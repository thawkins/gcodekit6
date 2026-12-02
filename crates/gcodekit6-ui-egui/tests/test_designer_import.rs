//! Designer import, in detail: one import is one undo step, files over the size limit and
//! malformed SVG / DXF content are refused with a notice and leave the design unchanged.

use gcodekit6_designer::designer_state::MachineMode;
use gcodekit6_ui_egui::panes::designer::DesignerPane;
use gcodekit6_ui_egui::panes::designer::file_ops::MAX_IMPORT_BYTES;

use crate::test_designer_canvas::{ids, pane_with_rects};
use crate::test_designer_files::{en, fixture, scratch};

#[test]
fn test_import_is_one_undo_step() {
    for name in ["shapes.svg", "shapes.dxf"] {
        let mut pane = pane_with_rects(&[(10.0, 10.0, 10.0, 10.0)]);
        assert!(pane.import_file(&fixture(name), &en()), "{name}");
        assert_eq!(ids(&pane).len(), 3, "{name}");
        pane.undo();
        assert_eq!(
            ids(&pane).len(),
            1,
            "{name}: one undo removes every imported shape"
        );
        pane.redo();
        assert_eq!(ids(&pane).len(), 3, "{name}: redo brings them back");
    }
}

#[test]
fn test_import_refuses_files_over_the_size_limit() -> std::io::Result<()> {
    let dir = scratch("import_big")?;
    for name in ["big.svg", "big.png"] {
        let path = dir.join(name);
        // A sparse file: the size is checked before anything is read.
        std::fs::File::create(&path)?.set_len(MAX_IMPORT_BYTES + 1)?;
        let mut pane = pane_with_rects(&[(10.0, 10.0, 10.0, 10.0)]);
        let imported = if name.ends_with("png") {
            pane.import_image(&path, &en())
        } else {
            pane.import_file(&path, &en())
        };
        assert!(!imported, "{name}");
        assert_eq!(ids(&pane).len(), 1, "{name}");
        assert!(
            pane.notice()
                .is_some_and(|n| n.contains("The file is too large to import.")),
            "{name}: {:?}",
            pane.notice()
        );
    }
    Ok(())
}

#[test]
fn test_malformed_svg_and_dxf_change_nothing() -> std::io::Result<()> {
    let dir = scratch("import_malformed")?;
    for (name, content) in [
        (
            "bad.svg",
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect x=\"1\" <<<",
        ),
        ("unterminated.dxf", "0\nSECTION\n2\nENTITIES\n"),
        ("garbage.dxf", "\u{0}\u{1}binary junk"),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, content)?;
        let mut pane = pane_with_rects(&[(10.0, 10.0, 10.0, 10.0)]);
        let undoable = pane.state().can_undo();
        let imported = pane.import_file(&path, &en());
        assert!(!imported, "{name}: {:?}", pane.notice());
        assert_eq!(ids(&pane).len(), 1, "{name}");
        assert_eq!(pane.state().can_undo(), undoable, "{name}");
        assert!(
            pane.notice()
                .is_some_and(|n| n.starts_with("Error importing file:")),
            "{name}: {:?}",
            pane.notice()
        );
    }
    Ok(())
}

/// What the reader leaves out (here a block reference) is listed after the import.
#[test]
fn test_dxf_with_unsupported_entities_imports_with_a_warning() -> std::io::Result<()> {
    let path = scratch("import_unsupported")?.join("insert.dxf");
    std::fs::write(
        &path,
        "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n11\n50.0\n21\n0.0\n0\nINSERT\n8\n0\n2\nBLOCK1\n10\n0.0\n20\n0.0\n0\nENDSEC\n0\nEOF\n",
    )?;
    let mut pane = DesignerPane::new();
    assert!(pane.import_file(&path, &en()));
    assert!(
        pane.notice()
            .is_some_and(|n| n.contains("Some content was not imported:")),
        "{:?}",
        pane.notice()
    );
    Ok(())
}

#[test]
fn test_import_in_background_adds_shapes_when_read() {
    let mut pane = DesignerPane::new();
    pane.start_import(fixture("shapes.svg"), None, &en());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while pane.poll_import(&en()) {
        assert!(
            std::time::Instant::now() < deadline,
            "import never finished"
        );
        std::thread::yield_now();
    }
    assert_eq!(ids(&pane).len(), 2, "a rectangle and a circle");
    assert!(pane.notice().is_some_and(|n| n.starts_with("Imported:")));
    assert!(!pane.poll_import(&en()), "nothing left to read");
}

/// A new document discards an import still being read: its shapes belong to the old one.
#[test]
fn test_import_in_background_is_dropped_by_a_new_design() {
    let mut pane = DesignerPane::new();
    pane.start_import(fixture("shapes.svg"), None, &en());
    pane.new_design(MachineMode::Laser2D, &en());
    assert!(!pane.poll_import(&en()), "the pending import is gone");
    assert!(ids(&pane).is_empty(), "no shapes from the old import");
}
