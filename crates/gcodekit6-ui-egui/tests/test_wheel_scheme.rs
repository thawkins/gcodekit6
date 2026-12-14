//! The mouse scheme shared by the Designer canvas and the Visualizer: the wheel zooms toward
//! the pointer (Alt: faster), Shift+wheel scrolls horizontally, Ctrl/Cmd+wheel scrolls
//! vertically, and a middle drag pans. Ported from gcodekit5-design
//! `test_camera_zoom_at.rs` plus the panes' behaviour.

use egui::{Modifiers, Pos2, Vec2, vec2};
use egui_kittest::Harness;
use gcodekit6_ui_egui::panes::designer::DesignerPane;
use gcodekit6_ui_egui::panes::visualizer::{Camera, StdView, VisualizerPane};
use gcodekit6_ui_egui::panes::wheel::{FAST_ZOOM, POINTS_PER_NOTCH, scheme};
use glam::{Vec3, Vec4Swizzles};

use crate::test_designer_canvas::{harness, screen};
use crate::test_visualizer::pane_harness;

/// Sends one wheel event of `lines` notches with `modifiers`. egui still animates its own
/// smooth scroll afterwards, so a harness steps a fixed count rather than `run`.
fn wheel<S>(h: &mut Harness<'_, S>, lines: Vec2, modifiers: Modifiers) {
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: lines,
        modifiers,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
}

/// A middle-button drag from `from` to `to`.
fn middle_drag<S>(h: &mut Harness<'_, S>, from: Pos2, to: Pos2) {
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Middle,
        pressed,
        modifiers: Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(press(from, true));
    h.step();
    for t in 1..=4 {
        h.event(egui::Event::PointerMoved(
            from + (to - from) * t as f32 / 4.0,
        ));
        h.step();
    }
    h.event(press(to, false));
    h.run();
}

#[test]
fn test_wheel_scheme_maps_modifiers() {
    let n = POINTS_PER_NOTCH;
    assert_eq!(scheme(vec2(0.0, n), Modifiers::NONE), (1.0, Vec2::ZERO));
    assert_eq!(
        scheme(vec2(0.0, -n), Modifiers::ALT),
        (-FAST_ZOOM, Vec2::ZERO)
    );
    // Shift: a vertical wheel scrolls horizontally; a horizontal one stays horizontal.
    assert_eq!(scheme(vec2(0.0, n), Modifiers::SHIFT), (0.0, vec2(n, 0.0)));
    assert_eq!(scheme(vec2(n, 0.0), Modifiers::SHIFT), (0.0, vec2(n, 0.0)));
    assert_eq!(
        scheme(vec2(0.0, n), Modifiers::COMMAND),
        (0.0, vec2(0.0, n))
    );
    assert_eq!(scheme(vec2(0.0, n), Modifiers::CTRL), (0.0, vec2(0.0, n)));
    // A sideways touchpad scroll without modifiers scrolls.
    assert_eq!(scheme(vec2(n, 0.0), Modifiers::NONE), (0.0, vec2(n, 0.0)));
}

/// The screen position (NDC) of `point` in `camera`'s view.
fn to_ndc(camera: &Camera, point: Vec3, aspect: f32) -> (f32, f32) {
    let clip = camera.view_proj(aspect) * point.extend(1.0);
    let ndc = clip.xy() / clip.w;
    (ndc.x, ndc.y)
}

fn assert_point_stays(mut camera: Camera, points: f32) {
    let aspect = 1.6;
    camera.set_aspect(aspect);
    let (ndc_x, ndc_y) = (0.6, -0.4);
    // A point on the plane through the target, under the pointer.
    let view = camera.view_matrix();
    let right = view.row(0).xyz();
    let up = view.row(1).xyz();
    let half_height = camera.distance() * (45.0_f32.to_radians() / 2.0).tan();
    let point =
        camera.target() + right * (ndc_x * half_height * aspect) + up * (ndc_y * half_height);
    let before = to_ndc(&camera, point, aspect);
    assert!(
        (before.0 - ndc_x).abs() < 1e-3,
        "{before:?}: the point starts under the pointer"
    );
    camera.zoom_scroll_at(points, ndc_x, ndc_y);
    let after = to_ndc(&camera, point, aspect);
    assert!((before.0 - after.0).abs() < 1e-3, "{before:?} vs {after:?}");
    assert!((before.1 - after.1).abs() < 1e-3, "{before:?} vs {after:?}");
}

#[test]
fn test_camera_zoom_at_keeps_point_under_the_pointer() {
    for points in [POINTS_PER_NOTCH, -3.0 * POINTS_PER_NOTCH] {
        let mut camera = Camera::default();
        camera.view(StdView::Top);
        assert_point_stays(camera, points);
        assert_point_stays(Camera::default(), points);
        let mut camera = Camera::default();
        camera.look(30.0, 50.0);
        assert_point_stays(camera, points);
    }
}

#[test]
fn test_visualizer_wheel_zooms_toward_the_pointer() {
    for view_2d in [false, true] {
        let mut pane = VisualizerPane::new();
        pane.set_2d(view_2d);
        let mut h = pane_harness(pane);
        h.run();
        let rect = h.state().view_rect();
        let target = h.state().camera().target();
        let distance = h.state().camera().distance();
        h.hover_at(rect.center() + vec2(rect.width() / 4.0, 0.0));
        wheel(&mut h, vec2(0.0, 1.0), Modifiers::NONE);
        h.run();
        let camera = *h.state().camera();
        let factor = gcodekit6_ui_egui::panes::visualizer::camera::WHEEL_ZOOM_FACTOR;
        assert!(
            (camera.distance() / distance - factor).abs() < 1e-3,
            "2D {view_2d}: wheel up zooms in by a share"
        );
        assert!(
            (camera.target() - target).length() > 1e-3,
            "2D {view_2d}: off-centre zoom moves the target toward the pointer"
        );

        wheel(&mut h, vec2(0.0, -1.0), Modifiers::ALT);
        h.run();
        let fast = h.state().camera().distance() / camera.distance();
        assert!(
            (fast - factor.powf(-FAST_ZOOM)).abs() < 1e-3,
            "2D {view_2d}: Alt zooms out faster"
        );
    }
}

#[test]
fn test_visualizer_modified_wheel_and_middle_drag_pan() {
    let mut h = pane_harness(VisualizerPane::new());
    h.run();
    let centre: Pos2 = h.state().view_rect().center();
    h.hover_at(centre);
    for modifiers in [Modifiers::SHIFT, Modifiers::COMMAND] {
        let (target, distance) = (h.state().camera().target(), h.state().camera().distance());
        wheel(&mut h, vec2(0.0, 1.0), modifiers);
        h.run();
        let camera = h.state().camera();
        assert!(
            (camera.target() - target).length() > 1e-3,
            "{modifiers:?} pans"
        );
        assert!(
            (camera.distance() - distance).abs() < 1e-3,
            "{modifiers:?} keeps the zoom"
        );
    }
    let target = h.state().camera().target();
    middle_drag(&mut h, centre, centre + vec2(40.0, 10.0));
    assert!(
        (h.state().camera().target() - target).length() > 1e-3,
        "middle drag pans"
    );
}

#[test]
fn test_designer_wheel_zooms_at_the_pointer_and_modifiers_scroll() {
    let mut h = harness(DesignerPane::new());
    let p = screen(&h, 60.0, 90.0);
    h.event(egui::Event::PointerMoved(p));
    h.run();
    let before = h.state().view();
    let world = before.screen_to_world(p);
    wheel(&mut h, vec2(0.0, 1.0), Modifiers::NONE);
    h.run_steps(20);
    let after = h.state().view();
    assert!(after.zoom() > before.zoom(), "wheel up zooms in");
    assert!(
        (after.screen_to_world(p) - world).length() < 1e-3,
        "the point stays"
    );

    for (modifiers, horizontal) in [(Modifiers::SHIFT, true), (Modifiers::COMMAND, false)] {
        let before = h.state().view();
        let world = before.screen_to_world(p);
        wheel(&mut h, vec2(0.0, 1.0), modifiers);
        h.run_steps(20);
        let after = h.state().view();
        let moved = after.screen_to_world(p) - world;
        assert!(
            (after.zoom() - before.zoom()).abs() < 1e-6,
            "{modifiers:?} keeps the zoom"
        );
        if horizontal {
            assert!(moved.x.abs() > 1e-3 && moved.y.abs() < 1e-6, "{moved:?}");
        } else {
            assert!(moved.y.abs() > 1e-3 && moved.x.abs() < 1e-6, "{moved:?}");
        }
    }
}
