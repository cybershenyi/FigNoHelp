//! Keep only standard descriptive fields, never copy streams, IDs or signatures.
use super::{Document, NodeId};
use craft_pdf::syntax::{
    Pdf,
    object::{Dict, Stream},
};
use krilla::metadata::{DateTime, Metadata};
use std::collections::BTreeMap;

pub const KEY: &str = "figme.pdf.source.v1";
type Fields = BTreeMap<String, String>;

fn text(b: &[u8]) -> String {
    if let Some(s) = b.strip_prefix(&[0xfe, 0xff]) {
        return String::from_utf16_lossy(&s.chunks_exact(2).map(|x| u16::from_be_bytes([x[0], x[1]])).collect::<Vec<_>>());
    }
    if let Ok(s) = std::str::from_utf8(b) {
        return s.trim_start_matches('\u{feff}').into();
    }
    b.iter()
        .map(|&c| match c {
            0x18..=0x1f => "˘ˇˆ˙˝˛˚˜".chars().nth((c - 24) as usize).unwrap_or('�'),
            0x80..=0x9f => "•†‡…—–ƒ⁄‹›−‰„“”‘’‚™ﬁﬂŁŒŠŸŽıłœšž�".chars().nth((c - 128) as usize).unwrap_or('�'),
            0xa0 => '€',
            _ => char::from(c),
        })
        .collect()
}
pub fn read(pdf: &Pdf) -> Option<String> {
    let mut fields = Fields::new();
    let info = pdf.info();
    let x = pdf.xref();
    let stream = x.get::<Dict>(x.root_id()).and_then(|d| d.get::<Stream>(b"Metadata"));
    let xml = stream.as_ref().and_then(|s| s.decoded_within(1024 * 1024).ok());
    let tree = xml
        .as_deref()
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(|s| roxmltree::Document::parse_with_options(s, roxmltree::ParsingOptions { nodes_limit: 20000, ..Default::default() }).ok());
    let dc = "http://purl.org/dc/elements/1.1/";
    let pdf_ns = "http://ns.adobe.com/pdf/1.3/";
    let xmp = "http://ns.adobe.com/xap/1.0/";
    for (key, ns, tag) in [
        ("Author", dc, "creator"),
        ("Title", dc, "title"),
        ("Subject", dc, "description"),
        ("Keywords", pdf_ns, "Keywords"),
        ("Creator", xmp, "CreatorTool"),
        ("Producer", pdf_ns, "Producer"),
        ("CreationDate", xmp, "CreateDate"),
        ("ModDate", xmp, "ModifyDate"),
    ] {
        let value = info
            .as_ref()
            .and_then(|d| d.get::<craft_pdf::syntax::object::String>(key.as_bytes()))
            .filter(|s| s.as_bytes().len() <= 8192)
            .map(|s| text(s.as_bytes()))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let t = tree.as_ref()?;
                t.descendants().filter(|n| n.is_element()).find_map(|n| {
                    if let Some(a) = n.attribute((ns, tag)) {
                        return Some(a.to_owned());
                    }
                    if !n.has_tag_name((ns, tag)) {
                        return None;
                    }
                    n.descendants().filter(|c| c.is_text()).filter_map(|c| c.text()).map(str::trim).find(|s| !s.is_empty()).map(str::to_owned)
                })
            });
        if let Some(v) = value.filter(|s| !s.is_empty() && s.len() <= 8192) {
            fields.insert(key.into(), v);
        }
    }
    if fields.is_empty() {
        return None;
    }
    fields.insert("source".into(), figcraft_doc::NodeGuid::fresh().to_string());
    serde_json::to_string(&fields).ok()
}

pub fn common(doc: &Document, ids: &[NodeId]) -> Option<Fields> {
    let raw = doc.node(*ids.first()?)?.plugin_data.get(KEY)?;
    if raw.len() > 100_000 || !ids.iter().all(|id| doc.node(*id).and_then(|n| n.plugin_data.get(KEY)) == Some(raw)) {
        return None;
    }
    let mut f: Fields = serde_json::from_str(raw).ok()?;
    f.remove("source")?;
    Some(f)
}
fn date(s: &str) -> Option<DateTime> {
    let s = s.strip_prefix("D:").unwrap_or(s);
    if !s.is_ascii() {
        return None;
    }
    let split = s.char_indices().find(|(i, c)| *i >= 8 && matches!(c, '+' | '-' | 'Z')).map_or(s.len(), |v| v.0);
    let digits: String = s[..split].split('.').next()?.chars().filter(char::is_ascii_digit).collect();
    let n = |i| digits.get(i..i + 2)?.parse::<u8>().ok();
    let mut d = DateTime::new(digits.get(..4)?.parse().ok()?);
    if let Some(v) = n(4) {
        d = d.month(v)
    }
    if let Some(v) = n(6) {
        d = d.day(v)
    }
    if let Some(v) = n(8) {
        d = d.hour(v)
    }
    if let Some(v) = n(10) {
        d = d.minute(v)
    }
    if let Some(v) = n(12) {
        d = d.second(v)
    }
    let zone = &s[split..];
    if zone.starts_with(['+', '-']) {
        let z: String = zone.chars().filter(char::is_ascii_digit).collect();
        let h = z.get(..2)?.parse::<i8>().ok()?;
        d = d.utc_offset_hour(if zone.starts_with('-') { -h } else { h }).utc_offset_minute(z.get(2..4).unwrap_or("00").parse().ok()?);
    }
    Some(d)
}
pub(crate) fn metadata(fields: Fields) -> Metadata {
    let mut m = Metadata::new();
    for (k, v) in fields {
        m = match k.as_str() {
            "Producer" => m.producer(v),
            "Creator" => m.creator(v),
            "Title" => m.title(v),
            "Subject" => m.description(v),
            "Author" => m.authors(vec![v]),
            "Keywords" => m.keywords(vec![v]),
            "CreationDate" | "ModDate" => {
                if let Some(d) = date(&v) {
                    if k == "CreationDate" { m.creation_date(d) } else { m.modification_date(d) }
                } else {
                    m
                }
            }
            _ => m,
        };
    }
    m
}
