// External drags may not generate a pointer move in the receiving window.
// Capture the global cursor before the asynchronous file reads start.
pub fn capture(ctx: &egui::Context, input: &mut egui::RawInput) {
    if input.dropped_files.is_empty() || input.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_))) {
        return;
    }
    let Some(rect) = input.viewport().inner_rect else { return };
    let Some(screen) = cursor() else { return };
    // AppKit uses logical screen points. Win32 reports physical pixels.
    let scale = ctx.zoom_factor() * if cfg!(windows) { input.viewport().native_pixels_per_point.unwrap_or(1.) } else { 1. };
    let pos = screen / scale - rect.min.to_vec2();
    if egui::Rect::from_min_size(egui::Pos2::ZERO, rect.size()).contains(pos) {
        input.events.push(egui::Event::PointerMoved(pos));
    }
}

#[cfg(target_os = "macos")]
fn cursor() -> Option<egui::Pos2> {
    use core_graphics::{
        event::CGEvent,
        event_source::{CGEventSource, CGEventSourceStateID},
    };
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok()?;
    let p = CGEvent::new(source).ok()?.location();
    Some(egui::pos2(p.x as f32, p.y as f32))
}

#[cfg(windows)]
fn cursor() -> Option<egui::Pos2> {
    let p = winsafe::GetCursorPos().ok()?;
    Some(egui::pos2(p.x as f32, p.y as f32))
}
