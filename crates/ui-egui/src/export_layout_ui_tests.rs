//! The Export dialog's app project layouts (#1689): the files land in the folder picked, and a
//! layout export the file limit cut short says so.

use std::path::PathBuf;

use figcraft_doc::NodeId;
use figcraft_engine::Session;
use serde_json::json;

use crate::export_panel::export_files;
use crate::variables_export_ui_tests::{Browser, Downloads};
use crate::{DialogFuture, FigApp, Services};

/// The folder picker answers `self.0`.
struct Folder(PathBuf);

impl Services for Folder {
    fn pick_folder(&mut self, _title: &str) -> DialogFuture {
        Box::pin(std::future::ready(Some(self.0.clone())))
    }
}

fn rectangles(s: &mut Session, n: usize) -> Vec<NodeId> {
    (0..n)
        .map(|i| {
            let r = s.execute("shape.rectangle", &json!({"x": i * 12, "y": 0, "width": 10, "height": 10})).unwrap();
            serde_json::from_value(r["id"].clone()).unwrap()
        })
        .collect()
}

fn toast(app: &FigApp) -> String {
    app.ui.toast.as_ref().map(|t| t.0.clone()).unwrap_or_default()
}

#[test]
fn an_ios_layout_writes_its_image_set_into_the_folder_picked() {
    let dir = std::env::temp_dir().join(format!("figcraft-layout-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = Session::new();
    let ids = rectangles(&mut s, 1);
    let mut app = FigApp::new(s, Box::new(Folder(dir.clone())));
    export_files(&mut app, json!({"ids": ids, "layout": "ios"}));
    app.poll_dialog(&egui::Context::default());
    let set = dir.join("rectangle.imageset");
    assert!(set.join("Contents.json").is_file() && set.join("rectangle@3x.png").is_file(), "{set:?}");
    assert_eq!(toast(&app), "Exported 4 files");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_layout_export_past_the_file_limit_says_how_many_layers_it_left_out() {
    // Five PNGs per layer for Android: one export holds 200 layers.
    let mut s = Session::new();
    let ids = rectangles(&mut s, 201);
    let got = Downloads::default();
    let mut app = FigApp::new(s, Box::new(Browser { got: got.clone(), deliver: true }));
    export_files(&mut app, json!({"ids": ids, "layout": "android"}));
    assert_eq!(got.lock().unwrap().len(), 1, "one zip");
    assert_eq!(toast(&app), "1 layer was left out: too many files for one export");
}

#[test]
fn custom_export_picker_is_not_an_agent_grant() {
    use figcraft_engine::file_access::{self, Roots};
    use std::sync::Arc;
    let folder = std::env::temp_dir().join(format!("figcraft-manual-export-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut s = Session::new();
    let ids = rectangles(&mut s, 2);
    s.execute("export.add", &json!({"ids":ids,"setting":{"format":"svg"}})).unwrap();
    let mut app = FigApp::new(s, Box::new(Folder(folder.clone())));
    let roots = Arc::new(Roots::none());
    file_access::confined(Some(&roots), || {
        file_access::by_person(|| {
            file_access::from_automation(|| export_files(&mut app, json!({"ids":ids})));
            app.poll_dialog(&egui::Context::default());
            assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
            export_files(&mut app, json!({"ids":ids}));
            app.poll_dialog(&egui::Context::default());
            assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2, "{}", toast(&app));
            assert!(app.session.execute("file.export", &json!({"ids":ids,"path":folder.join("forbidden.svg"),"format":"svg"})).is_err());
        })
    });
    std::fs::remove_dir_all(folder).unwrap();
}
