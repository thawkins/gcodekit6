//! The mouse wheel scheme shared by the Designer canvas and the Visualizer: the wheel zooms
//! toward the pointer (Alt: [`FAST_ZOOM`] times faster), Shift+wheel scrolls horizontally,
//! Ctrl/Cmd+wheel scrolls vertically, and a sideways (touchpad) scroll scrolls. A touchpad
//! pinch zooms.
//!
//! The wheel is read from the raw wheel events, because egui turns Ctrl+wheel into a zoom
//! and Shift+wheel into a horizontal scroll on its own.
//!
//! Dependencies: `egui`.

use egui::{Modifiers, Vec2};

/// Points of scroll one mouse wheel notch gives (egui's default line scroll speed).
pub const POINTS_PER_NOTCH: f32 = 40.0;
/// One notch in multiplies the view's scale by `1 / NOTCH_SCALE` (the Visualizer's eye
/// distance by `NOTCH_SCALE`): 15 % closer, the same share at any zoom.
pub const NOTCH_SCALE: f32 = 0.85;
/// How many notches one Alt+wheel notch zooms.
pub const FAST_ZOOM: f32 = 5.0;

/// The wheel input of one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wheel {
    /// Notches to zoom in (negative: out), Alt applied.
    pub zoom_notches: f32,
    /// Points to scroll the view, as egui's scroll delta (positive Y: content down).
    pub scroll: Vec2,
    /// The touchpad pinch zoom factor (1: none).
    pub pinch: f32,
}

/// What one wheel movement of `delta` points (positive Y: wheel up, away from the user)
/// does with `modifiers` held.
///
/// # Returns
/// Notches to zoom in (negative: out) and the points to scroll.
pub fn scheme(delta: Vec2, modifiers: Modifiers) -> (f32, Vec2) {
    if modifiers.command || modifiers.ctrl {
        (0.0, Vec2::new(0.0, delta.y))
    } else if modifiers.shift {
        let x = if delta.x != 0.0 { delta.x } else { delta.y };
        (0.0, Vec2::new(x, 0.0))
    } else {
        let fast = if modifiers.alt { FAST_ZOOM } else { 1.0 };
        (delta.y / POINTS_PER_NOTCH * fast, Vec2::new(delta.x, 0.0))
    }
}

/// This frame's wheel and pinch input over `ui`'s viewport.
///
/// # Arguments
/// * `ui` - The pane's UI (its input; a page scroll is the screen height).
pub fn read(ui: &egui::Ui) -> Wheel {
    ui.input(|i| {
        let mut wheel = Wheel {
            zoom_notches: 0.0,
            scroll: Vec2::ZERO,
            pinch: 1.0,
        };
        for event in &i.events {
            match event {
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } => {
                    let points = match unit {
                        egui::MouseWheelUnit::Point => *delta,
                        egui::MouseWheelUnit::Line => *delta * POINTS_PER_NOTCH,
                        egui::MouseWheelUnit::Page => *delta * i.content_rect().height(),
                    };
                    let (notches, scroll) = scheme(points, *modifiers);
                    wheel.zoom_notches += notches;
                    wheel.scroll += scroll;
                }
                egui::Event::Zoom(factor) => wheel.pinch *= factor,
                _ => {}
            }
        }
        wheel
    })
}
