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
    use std::ffi::c_void;
    #[repr(C)]
    struct Point {
        x: f64,
        y: f64,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *const c_void;
        fn CGEventGetLocation(event: *const c_void) -> Point;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(value: *const c_void);
    }
    // SAFETY: null requests the default source. Release the owned event once after reading.
    unsafe {
        let event = CGEventCreate(std::ptr::null());
        if event.is_null() {
            return None;
        }
        let p = CGEventGetLocation(event);
        CFRelease(event);
        Some(egui::pos2(p.x as f32, p.y as f32))
    }
}

#[cfg(windows)]
fn cursor() -> Option<egui::Pos2> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(point: *mut Point) -> i32;
    }
    let mut p = Point { x: 0, y: 0 };
    // SAFETY: the output points to a writable Win32 POINT for the duration of the call.
    (unsafe { GetCursorPos(&mut p) } != 0).then(|| egui::pos2(p.x as f32, p.y as f32))
}
