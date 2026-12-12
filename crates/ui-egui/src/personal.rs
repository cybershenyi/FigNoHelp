//! Local tools. Pin a dialog to its originating document and selection.
use crate::{
    FigApp,
    i18n::{current_code, tr},
};
use egui::{Color32, Context, Sense, pos2, vec2};
use figcraft_doc::NodeId;
use figcraft_engine::cmd::edit::personal::{Grid, map_grid, shear, text_targets, unit_grid};
use serde_json::json;

fn lang(cn: &'static str, en: &'static str) -> &'static str {
    if current_code().starts_with("zh") { cn } else { en }
}
pub(crate) fn title() -> &'static str {
    lang("怀念手动填充的苦日子", "Manual fill · The good old days")
}
#[derive(Clone)]
struct Params {
    mode: usize,
    x: f64,
    y: f64,
    grid: Grid,
}
impl Default for Params {
    fn default() -> Self {
        Self { mode: 0, x: 0., y: 0., grid: unit_grid() }
    }
}
pub(crate) struct Tool {
    uid: u64,
    ids: Vec<NodeId>,
    fill: bool,
    rows: String,
    copy: bool,
    include: bool,
    zoom: f32,
    p: Params,
    texture: Option<egui::TextureHandle>,
    first: bool,
}

pub(crate) fn open(app: &mut FigApp, fill: bool) {
    let Ok(ds) = app.session.ds() else { return };
    let ids = if fill { text_targets(&ds.doc, &ds.selection) } else { figcraft_engine::cmd::edit::roots(&ds.doc, &ds.selection) };
    if ids.is_empty() {
        app.toast(if fill {
            lang("请先选择文本图层", "Select text layers first")
        } else {
            lang("请先选择图层", "Select layers first")
        });
        return;
    }
    app.ui.personal = Some(Tool {
        uid: ds.uid,
        ids,
        fill,
        rows: String::new(),
        copy: false,
        include: true,
        zoom: 1.,
        p: Params::default(),
        texture: None,
        first: true,
    });
}
fn lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n").replace('\r', "\n").split_terminator('\n').map(str::to_owned).collect()
}
const MODES: [&str; 4] = ["skew", "free", "perspective", "mesh"];
pub(crate) fn show(app: &mut FigApp, ctx: &Context) {
    let Some(mut t) = app.ui.personal.take() else { return };
    let Ok(ds) = app.session.ds() else { return };
    if t.uid != ds.uid || t.ids.iter().any(|id| ds.doc.node(*id).is_none()) {
        return;
    }
    let mut keep = true;
    let mut apply = false;
    let mut cancel = false;
    let title = if t.fill { title() } else { lang("变形", "Transform") };
    egui::Window::new(title).id(egui::Id::unique("personal-tool")).resizable(false).collapsible(false).open(&mut keep).show(ctx, |ui| {
        ui.set_width(358.);
        if t.fill {
            ui.label(lang("从上到下，同一行从左到右", "Top to bottom, left to right"));
            let r = ui.add(
                egui::TextEdit::multiline(&mut t.rows)
                    .hint_text(lang("粘贴表格中的一列，每行填入一个文本图层", "Paste one column, one line per text layer"))
                    .desired_rows(8)
                    .desired_width(f32::INFINITY),
            );
            if t.first {
                r.request_focus();
                t.first = false
            }
            let rows = lines(&t.rows);
            let valid = rows.len() == t.ids.len() && !t.rows.contains('\t');
            ui.label(format!("{} {}  ·  {} {}", t.ids.len(), lang("个文本图层", "layers"), rows.len(), lang("行", "rows")));
            if !valid && !t.rows.is_empty() {
                ui.colored_label(ui.visuals().warn_fg_color, lang("请粘贴单列，行数须与图层数相同", "Use a single column with one row per layer"));
            }
            egui::ScrollArea::vertical().max_height(132.).show(ui, |ui| {
                for (i, id) in t.ids.iter().enumerate() {
                    if let Some(n) = ds.doc.node(*id) {
                        ui.add(egui::Label::new(format!("{}   {}   →   {}", i + 1, n.name, rows.get(i).map_or("…", String::as_str))).truncate());
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                cancel = ui.button(tr("Cancel")).clicked();
                apply = crate::widgets::button(ui, lang("填充", "Fill"), true, valid).clicked() && valid;
            });
        } else {
            let old = t.p.mode;
            ui.horizontal(|ui| {
                for (i, name) in
                    [lang("斜切", "Skew"), lang("自由变形", "Free"), lang("透视", "Perspective"), lang("网格变形", "Mesh")].iter().enumerate()
                {
                    ui.selectable_value(&mut t.p.mode, i, *name);
                }
            });
            if old != t.p.mode {
                t.copy = t.p.mode != 0;
                t.p.grid = unit_grid();
            }
            if t.p.mode == 0 {
                ui.horizontal(|ui| {
                    ui.label(lang("水平", "Horizontal"));
                    ui.add(egui::DragValue::new(&mut t.p.x).range(-80.0..=80.0).speed(0.25).suffix("°"));
                    ui.label(lang("垂直", "Vertical"));
                    ui.add(egui::DragValue::new(&mut t.p.y).range(-80.0..=80.0).speed(0.25).suffix("°"));
                });
            } else {
                ui.label(lang("拖动控制点 · 应用后生成位图，文字将不可编辑", "Drag handles · Raster output, text will not be editable"));
            }
            if t.texture.is_none() {
                let reduced;
                let doc = if t.include {
                    &ds.doc
                } else {
                    reduced = figcraft_engine::cmd::edit::personal::without_strokes(&ds.doc, &t.ids);
                    &reduced
                };
                let b = if t.ids.len() == 1 { figcraft_render::export_bounds(doc, t.ids[0]) } else { doc.bounds_of(&t.ids) };
                if let Some(b) = b
                    && let Some(pix) = figcraft_render::render_area(doc, &t.ids, b, (580. / b.width().max(b.height()).max(1.)).min(8.))
                {
                    let image =
                        egui::ColorImage::from_rgba_unmultiplied([pix.width() as usize, pix.height() as usize], &figcraft_render::to_rgba8(&pix));
                    t.texture = Some(ctx.load_texture("deformation-preview", image, egui::TextureOptions::LINEAR));
                }
            }
            if let Some(tex) = &t.texture {
                preview(ui, &mut t.p, tex, t.zoom);
            }
            ui.horizontal(|ui| {
                if ui.button(lang("重置", "Reset")).clicked() {
                    t.zoom = 1.;
                    t.p = Params { mode: t.p.mode, ..Default::default() };
                }
                let key = egui::Id::unique("transform-clipboard");
                if ui.button(lang("复制参数", "Copy settings")).clicked() {
                    ctx.data_mut(|d| d.insert_temp(key, t.p.clone()));
                }
                if ui.button(lang("粘贴参数", "Paste settings")).clicked()
                    && let Some(p) = ctx.data(|d| d.get_temp::<Params>(key))
                {
                    t.copy = p.mode != 0;
                    t.p = p;
                }
            });
            ui.horizontal(|ui| {
                if ui.checkbox(&mut t.include, lang("包含描边", "Include strokes")).changed() {
                    t.texture = None;
                    if !t.include {
                        t.copy = true;
                    }
                }
                ui.checkbox(&mut t.copy, lang("创建副本", "Create copy"));
                ui.add(egui::Slider::new(&mut t.zoom, 0.4..=1.1).show_value(false).text(lang("预览", "Preview")));
            });
            let valid = t.p.mode == 0 || t.ids.len() == 1;
            if !valid {
                ui.label(lang("此模式请选一个图层或组", "Select a single layer or group"));
            }
            ui.horizontal(|ui| {
                cancel = ui.button(tr("Cancel")).clicked();
                apply = crate::widgets::button(ui, tr("Apply"), true, valid).clicked() && valid;
            });
        }
    });
    if apply {
        let result = if t.fill {
            app.run("text.fillRows", json!({"ids":t.ids,"rows":lines(&t.rows)}))
        } else {
            app.run(
                "object.deform",
                json!({"ids":t.ids,"mode":MODES[t.p.mode],"x":t.p.x,"y":t.p.y,"copy":t.copy,"includeStroke":t.include,"grid":t.p.grid}),
            )
        };
        if result.is_some() {
            return;
        }
    }
    if keep && !cancel && !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.ui.personal = Some(t)
    }
}
fn preview(ui: &mut egui::Ui, p: &mut Params, tex: &egui::TextureHandle, zoom: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(358., 236.), Sense::hover());
    let paint = ui.painter_at(r);
    paint.rect_filled(r, 6., Color32::from_gray(194));
    let size = tex.size_vec2();
    let a = shear(p.x, p.y);
    let mut dim = size;
    if p.mode == 0 {
        let b = a.transform_rect_bbox(figcraft_geom::Rect::new(0., 0., size.x as f64, size.y as f64));
        dim = vec2(b.width() as f32, b.height() as f32);
    }
    let scaled = size * zoom * (276. / dim.x).min(166. / dim.y);
    let origin = r.center() - scaled * 0.5;
    let point = |[x, y]: [f64; 2]| origin + vec2(x as f32 * scaled.x, y as f32 * scaled.y);
    let n = 24;
    let mut mesh = egui::Mesh::with_texture(tex.id());
    for j in 0..=n {
        for i in 0..=n {
            let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
            let pos = if p.mode == 0 {
                let v = a * figcraft_geom::Point::new((u - 0.5) * scaled.x as f64, (v - 0.5) * scaled.y as f64);
                r.center() + vec2(v.x as f32, v.y as f32)
            } else {
                point(map_grid(&p.grid, MODES[p.mode], u, v))
            };
            mesh.vertices.push(egui::epaint::Vertex { pos, uv: pos2(u as f32, v as f32), color: Color32::WHITE });
            let k = j * (n + 1) + i;
            if i < n && j < n {
                mesh.add_triangle(k, k + 1, k + n + 2);
                mesh.add_triangle(k, k + n + 2, k + n + 1);
            }
        }
    }
    paint.add(egui::Shape::mesh(mesh));
    if p.mode == 0 {
        return;
    }
    let color = Color32::from_rgb(14, 83, 190);
    let step = if p.mode == 3 { 1 } else { 2 };
    for j in (0..3).step_by(step) {
        for i in (0..3).step_by(step) {
            let k = j * 3 + i;
            let q = point(p.grid[k]);
            for m in [if i < 2 { k + step } else { k }, if j < 2 { k + step * 3 } else { k }] {
                paint.line_segment([q, point(p.grid[m])], (1., color));
            }
            let resp = ui.interact(egui::Rect::from_center_size(q, vec2(18., 18.)), ui.scope_id().with(k), Sense::drag());
            if resp.dragged()
                && let Some(at) = resp.interact_pointer_pos()
            {
                let delta = r.shrink(8.).clamp(at) - origin;
                p.grid[k] = [(delta.x / scaled.x).clamp(-1., 2.) as f64, (delta.y / scaled.y).clamp(-1., 2.) as f64];
            }
            paint.circle(q, 5., Color32::WHITE, (2., color));
        }
    }
}
#[test]
fn personal_column_keeps_blank_rows() {
    assert_eq!(lines("A\r\n\r\nC\r\n"), ["A", "", "C"]);
}
