//! The Find and replace window's results list, driven through egui headless: stepping selects each
//! match in turn, Replace changes only the picked results in one undo step, and the list works by
//! keyboard (Tab to a row, Enter steps to it, Space on its box picks it).

use egui::{Event, Key, Modifiers};
use figcraft_doc::NodeId;
use figcraft_engine::Session;
use serde_json::json;

use crate::a11y::focused_name;
use crate::dialogs::{FindUi, replace_picked, search, step_to};
use crate::layers_drag_tests::Ui;

fn press(u: &mut Ui, key: Key, modifiers: Modifiers) {
    u.frame(vec![
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers },
        Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers },
    ]);
}

/// Five text layers that match "cat", the window open with their results listed.
fn five() -> (Ui, Vec<NodeId>) {
    let mut s = Session::new();
    let ids = (0..5)
        .map(|k| NodeId(s.execute("text.create", &json!({"text": format!("cat {k}"), "x": 0, "y": k * 40})).unwrap()["id"].as_u64().unwrap()))
        .collect();
    let mut u = Ui::new(s);
    let mut f = FindUi { find: "cat".into(), ..Default::default() };
    search(&mut u.app, &mut f, false);
    u.app.ui.find = Some(f);
    for _ in 0..3 {
        u.frame(vec![]);
    }
    (u, ids)
}

fn chars(u: &Ui, i: NodeId) -> String {
    u.app.session.doc().unwrap().node(i).unwrap().kind.text().unwrap().characters.clone()
}

fn selection(u: &Ui) -> Vec<NodeId> {
    u.app.session.ds().unwrap().selection.clone()
}

#[test]
fn stepping_selects_each_match_and_replace_changes_only_the_picked_ones() {
    let (mut u, ids) = five();
    let mut f = u.app.ui.find.clone().unwrap();
    assert_eq!(f.results.iter().map(|r| r.id).collect::<Vec<_>>(), ids);
    for (k, i) in ids.iter().enumerate() {
        step_to(&mut u.app, &mut f, k);
        assert_eq!(selection(&u), vec![*i], "step {k} selects its match alone");
    }
    let picked = vec![ids[1], ids[3]];
    f.picked = picked.clone();
    f.replace = "dog".into();
    replace_picked(&mut u.app, &mut f);
    for i in &ids {
        assert_eq!(chars(&u, *i).starts_with("dog"), picked.contains(i), "{i:?}");
    }
    assert!(f.picked_text().is_empty(), "the replaced results no longer match by their text");
    u.app.session.undo().unwrap();
    assert!(ids.iter().all(|i| chars(&u, *i).starts_with("cat")), "one undo step restores both");
}

#[test]
fn the_results_list_works_by_keyboard() {
    let (mut u, ids) = five();
    let row = u.app.ui.find.as_ref().unwrap().results[2].describe();
    tab_to(&mut u, &row);
    press(&mut u, Key::Enter, Modifiers::NONE);
    u.frame(vec![]);
    assert_eq!(selection(&u), vec![ids[2]], "Enter steps to the result");
    assert_eq!(u.app.ui.find.as_ref().unwrap().current, Some(2));
    press(&mut u, Key::Tab, Modifiers::SHIFT);
    press(&mut u, Key::Space, Modifiers::NONE);
    u.frame(vec![]);
    assert_eq!(u.app.ui.find.as_ref().unwrap().picked, vec![ids[2]], "Space on the row's box picks it");
}

/// Tab until the control named `name` has the keyboard.
fn tab_to(u: &mut Ui, name: &str) {
    for _ in 0..200 {
        if focused_name(&u.ctx) == name {
            return;
        }
        press(u, Key::Tab, Modifiers::NONE);
    }
    panic!("Tab never reaches {name}");
}

fn view(u: &Ui) -> (f64, f64, f64) {
    let v = &u.app.session.ds().unwrap().view;
    (v.cx, v.cy, v.zoom)
}

#[test]
fn next_and_previous_step_through_the_matches_framing_each() {
    let (mut u, ids) = five();
    tab_to(&mut u, "Next match");
    let mut last = view(&u);
    // Five presses walk the matches in order, the sixth wraps to the first.
    for k in [0, 1, 2, 3, 4, 0] {
        press(&mut u, Key::Enter, Modifiers::NONE);
        u.frame(vec![]);
        assert_eq!(selection(&u), vec![ids[k]], "Next selects match {k}");
        let now = view(&u);
        // Navigation keeps context. Explicit zoom-to-selection remains a separate action.
        assert_eq!(now.2, last.2, "short results must not zoom in");
        let ds = u.app.session.ds().unwrap();
        let r = ds.doc.world_bounds(ids[k]).unwrap();
        let (x, y) = ds.view.page_to_screen(r.x0, r.y0);
        assert!(x >= 0. && y >= 0. && x + r.width() * now.2 <= ds.view.vw && y + r.height() * now.2 <= ds.view.vh);
        if k == 1 {
            assert_eq!(last, now, "already visible matches leave the camera alone");
        }
        last = now;
    }
    press(&mut u, Key::Tab, Modifiers::SHIFT);
    assert_eq!(focused_name(&u.ctx), "Previous match");
    for k in [4, 3] {
        press(&mut u, Key::Enter, Modifiers::NONE);
        u.frame(vec![]);
        assert_eq!(selection(&u), vec![ids[k]], "Previous wraps back to match {k}");
    }
}

#[test]
fn another_tab_drops_the_results_and_picks_of_the_file_they_were_found_in() {
    let (mut u, ids) = five();
    let s = &mut u.app.session;
    s.execute("file.new", &json!({})).unwrap();
    let other: Vec<NodeId> = (0..5)
        .map(|k| NodeId(s.execute("text.create", &json!({"text": format!("cat {k}"), "x": 0, "y": k * 40})).unwrap()["id"].as_u64().unwrap()))
        .collect();
    assert_eq!(other, ids, "the two files use the same layer ids");
    s.execute("select.none", &json!({})).unwrap();
    // The results and the pick are from the first file; the second is in front.
    s.active = 0;
    let mut f = u.app.ui.find.clone().unwrap();
    search(&mut u.app, &mut f, false);
    f.picked = vec![ids[1]];
    f.replace = "dog".into();
    u.app.ui.find = Some(f.clone());
    u.app.session.active = 1;
    replace_picked(&mut u.app, &mut f);
    step_to(&mut u.app, &mut f, 1);
    assert!(other.iter().all(|i| chars(&u, *i).starts_with("cat")), "Replace changes nothing in the other file");
    assert!(selection(&u).is_empty(), "stepping selects nothing in the other file");
    u.frame(vec![]);
    let f = u.app.ui.find.as_ref().unwrap();
    assert!(f.results.is_empty() && f.picked.is_empty() && f.current.is_none(), "the window drops them too");
    u.app.session.active = 0;
    assert!(ids.iter().all(|i| chars(&u, *i).starts_with("cat")), "nor in the first");
}

#[test]
fn editing_the_query_drops_the_results_and_picks_of_the_old_one() {
    for query in ["ca", ""] {
        let (mut u, ids) = five();
        let f = u.app.ui.find.as_mut().unwrap();
        f.picked = vec![ids[1]];
        f.replace = "dog".into();
        // "ca" still matches every layer: Replace must not act on picks made for "cat".
        f.find = query.into();
        let mut stale = f.clone();
        replace_picked(&mut u.app, &mut stale);
        assert!(ids.iter().all(|i| chars(&u, *i).starts_with("cat")), "{query:?}: Replace changes nothing");
        u.frame(vec![]);
        let f = u.app.ui.find.as_ref().unwrap();
        assert!(f.results.is_empty() && f.picked.is_empty() && f.current.is_none(), "{query:?}: the old results are gone");
    }
}

#[test]
fn personal_rows_follow_canvas_order_and_undo_together() {
    let (mut u, ids) = five();
    let mut reversed = ids.clone();
    reversed.reverse();
    assert!(u.app.session.execute("text.fillRows", &json!({"ids":reversed,"rows":["one"]})).is_err());
    u.app.session.execute("text.fillRows", &json!({"ids":reversed,"rows":["A","B","","D","E"]})).unwrap();
    assert_eq!(chars(&u, ids[0]), "A");
    assert_eq!(chars(&u, ids[2]), "");
    assert_eq!(chars(&u, ids[4]), "E");
    u.app.session.execute("edit.undo", &json!({})).unwrap();
    for (i, id) in ids.into_iter().enumerate() {
        assert_eq!(chars(&u, id), format!("cat {i}"));
    }
}
#[test]
fn personal_skew_keeps_text_and_other_warps_keep_the_source() {
    let (mut u, ids) = five();
    let s = &mut u.app.session;
    let before = s.doc().unwrap().world_transform(ids[0]);
    s.execute("object.deform", &json!({"ids":[ids[0]],"mode":"skew","x":17})).unwrap();
    assert_ne!(s.doc().unwrap().world_transform(ids[0]), before);
    assert!(s.doc().unwrap().get(ids[0]).unwrap().kind.text().is_some());
    let mut grid = figcraft_engine::cmd::edit::personal::unit_grid();
    grid[0] = [0.1, 0.1];
    grid[4] = [0.5, 0.6];
    for mode in ["free", "perspective", "mesh"] {
        let r = s.execute("object.deform", &json!({"ids":[ids[0]],"mode":mode,"grid":grid,"copy":true})).unwrap();
        assert_ne!(r["ids"][0], json!(ids[0]));
        assert!(s.doc().unwrap().get(ids[0]).unwrap().kind.text().is_some());
    }
}
