//! A PDF producer can emit the fill and stroke of one glyph separately.
use figcraft_color::{Color, Paint};
use figcraft_doc::{Document, NodeKind, TextData};
use figcraft_pdf::editable_frames;

#[test]
fn editable_export_requires_a_matching_live_fill_for_outline_text() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = Document::new("Stroke fixture");
    let page = doc.first_page().ok_or("no page")?;
    let frame = doc.create(page, NodeKind::Frame, "Sheet", 0., 0., 200., 200.)?;
    let kind = NodeKind::Text(TextData::new("A").into());
    let fill = doc.create(frame, kind.clone(), "Fill", 10., 10., 40., 40.)?;
    doc.get_mut(fill)?.fills = vec![Paint::solid(Color::BLACK)];
    let stroke = doc.create(frame, kind, "Outline", 10.0003, 10., 40., 40.)?;
    let n = doc.get_mut(stroke)?;
    n.fills.clear();
    n.strokes = vec![Paint::solid(Color::BLACK)];
    n.stroke.weight = 0.25;
    let export = |d: &Document| editable_frames(d, &[frame], true, false);
    export(&doc)?;
    doc.get_mut(fill)?.visible = false;
    assert!(export(&doc).is_err());
    doc.get_mut(fill)?.visible = true;
    doc.get_mut(fill)?.transform = figcraft_geom::Affine::translate((12., 10.));
    assert!(export(&doc).is_err());
    Ok(())
}
