use egui::{Align2, Area, Context, Frame, Id, Label, Order, Sense, TextureHandle};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
#[derive(Clone)]
struct Card {
    path: PathBuf,
    expires: Instant,
    thumb: Option<TextureHandle>,
    size: u64,
}
fn thumbnail(ctx: &Context, path: &Path) -> Option<TextureHandle> {
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(32 << 20);
    reader.limits(limits);
    let im = reader.decode().ok()?.thumbnail(72, 72).to_rgba8();
    Some(ctx.load_texture(
        "export",
        egui::ColorImage::from_rgba_unmultiplied([im.width() as usize, im.height() as usize], im.as_raw()),
        Default::default(),
    ))
}
pub fn show(ctx: &Context, frame: &eframe::Frame, app: &mut super::FigApp) {
    let id = Id::unique("recent_export_cards");
    let now = Instant::now();
    let life = Duration::from_secs(8);
    let mut cards = ctx.data_mut(|d| d.remove_temp::<Vec<Card>>(id)).unwrap_or_default();
    for path in app.ui.recent_exports.drain(..).rev().take(5).collect::<Vec<_>>().into_iter().rev() {
        let Ok(path) = path.canonicalize() else { continue };
        cards.retain(|c| c.path != path);
        let size = path.metadata().map(|m| m.len()).unwrap_or_default();
        cards.insert(0, Card { thumb: if size < 8 << 20 { thumbnail(ctx, &path) } else { None }, path, size, expires: now + life });
    }
    cards.truncate(5);
    cards.retain(|c| c.expires > now);
    if cards.is_empty() {
        return;
    }
    let mut dragfile = None;
    Area::new(id.with("area")).order(Order::Foreground).movable(false).anchor(Align2::RIGHT_TOP, [-14., 48.]).show(ctx, |ui| {
        cards.retain_mut(|card| {
            let mut keep = true;
            let p = &card.path;
            let r = Frame::window(&ctx.global_style())
                .show(ui, |ui| {
                    ui.set_width(278.);
                    ui.horizontal(|ui| {
                        let name = p.file_name().unwrap_or_default().to_string_lossy();
                        if let Some(t) = &card.thumb {
                            ui.add(egui::Image::new(t).fit_to_exact_size(t.size_vec2() * 0.5));
                        } else {
                            ui.strong(p.extension().unwrap_or_default().to_string_lossy().to_uppercase());
                        }
                        ui.vertical(|ui| {
                            ui.set_width(210.);
                            let label = ui.add(Label::new(name.as_ref()).truncate().sense(Sense::click_and_drag())).on_hover_text(name.as_ref());
                            if label.drag_started() {
                                dragfile = Some(p.clone())
                            }
                            ui.horizontal(|ui| {
                                ui.small(format!("{:.1} KB", card.size as f64 / 1024.));
                                if ui.small_button("打开").clicked() {
                                    #[cfg(windows)]
                                    let program = "explorer.exe";
                                    #[cfg(target_os = "macos")]
                                    let program = "open";
                                    if let Err(e) = std::process::Command::new(program).arg(p).spawn() {
                                        app.toast(e.to_string())
                                    }
                                }
                                if ui.small_button("定位").clicked()
                                    && let Err(e) = super::services::reveal(p)
                                {
                                    app.toast(e.to_string())
                                }
                                if ui.small_button("×").clicked() {
                                    keep = false
                                }
                            });
                        });
                    });
                })
                .response;
            if ui.interact(r.rect, id.with(p), Sense::drag()).drag_started() {
                dragfile = Some(p.clone())
            }
            if r.contains_pointer() {
                card.expires = now + life;
            }
            ctx.request_repaint_after(card.expires.saturating_duration_since(now));
            keep
        });
    });
    ctx.data_mut(|d| d.insert_temp(id, cards));
    if let Some(path) = dragfile {
        let icon = drag::Image::Raw(include_bytes!("../../../assets/app-icon/figcraft-48.png").to_vec());
        if let Err(e) = drag::start_drag(frame, drag::DragItem::Files(vec![path]), icon, |_, _| {}, Default::default()) {
            app.toast(e.to_string())
        }
    }
}
