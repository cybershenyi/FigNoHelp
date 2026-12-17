use figcraft_engine::{Session, actions::Tape, params::id_of};
use serde_json::json;
#[test]
fn replay_alignment_and_individual_fill_is_atomic() {
    let mut s = Session::new();
    let ids: Vec<_> = (0..6)
        .map(|i| {
            let id = id_of(&s.execute("shape.rectangle", &json!({"x":i*100,"y":20,"width":30,"height":40})).unwrap()["id"]).unwrap();
            if i < 5 {
                s.execute("fill.add", &json!({"ids":[id]})).unwrap();
            }
            id
        })
        .collect();
    let [a, b, c, d, e, f] = ids[..] else { panic!() };
    s.set_selection(vec![a, b]);
    s.recording = Some(Tape::default());
    s.execute("align.left", &json!({})).unwrap();
    s.set_selection(vec![b]);
    s.execute("fill.set", &json!({"ids":[b],"index":1,"visible":false})).unwrap();
    let tape = s.recording.take().unwrap();
    assert_eq!(tape.steps.len(), 2);
    let before = s.doc().unwrap().clone();
    s.set_selection(vec![c, d]);
    tape.play(&mut s, "QA").unwrap();
    let n = s.doc().unwrap().node(d).unwrap();
    assert_eq!(n.transform.as_coeffs()[4], 200.);
    assert!(!n.fills[1].visible && n.fills[0].visible);
    assert_eq!(s.doc().unwrap().node(b), before.node(b));
    s.undo().unwrap();
    assert_eq!(*s.doc().unwrap(), before);
    s.set_selection(vec![e, f]);
    assert!(tape.play(&mut s, "QA").is_err());
    assert_eq!(*s.doc().unwrap(), before);
}

#[test]
fn paused_changes_are_ignored_and_scrub_records_last_value() {
    let mut s = Session::new();
    let n = id_of(&s.execute("shape.rectangle", &json!({})).unwrap()["id"]).unwrap();
    s.set_selection(vec![n]);
    let mut tape = Tape::default();
    tape.paused = true;
    s.recording = Some(tape);
    s.execute("transform.move", &json!({"dx":12,"dy":3})).unwrap();
    s.recording.as_mut().unwrap().paused = false;
    s.begin_interaction("Opacity").unwrap();
    for v in [0.25, 0.5, 0.75] {
        s.execute("node.set", &json!({"id":n,"opacity":v})).unwrap();
    }
    s.commit_interaction().unwrap();
    let tape = s.recording.take().unwrap();
    assert_eq!(tape.steps.len(), 1);
    assert_eq!(tape.steps[0].args["opacity"], 0.75);
    let mut other = Session::new();
    let target = id_of(&other.execute("shape.rectangle", &json!({})).unwrap()["id"]).unwrap();
    other.set_selection(vec![target]);
    let decoded: Tape = serde_json::from_slice(&serde_json::to_vec(&tape).unwrap()).unwrap();
    decoded.play(&mut other, "Opacity").unwrap();
    assert_eq!(other.doc().unwrap().node(target).unwrap().opacity, 0.75);
}

#[test]
fn draw_then_align_and_reorder_in_another_frame() {
    use figcraft_engine::{PointerEvent, PointerKind, ToolId, textedit};
    let mut s = Session::new();
    let mut frame = |x| id_of(&s.execute("frame.create", &json!({"x":x,"y":0,"width":400,"height":300})).unwrap()["id"]).unwrap();
    let src = frame(0);
    let dest = frame(600);
    s.set_selection(vec![src]);
    s.recording = Some(Tape::default());
    s.set_tool(ToolId::Text);
    for k in [PointerKind::Down, PointerKind::Up] {
        s.pointer(&PointerEvent::at(k, 100., 100., 1.)).unwrap();
    }
    textedit::insert(&mut s, "测试标题").unwrap();
    textedit::end(&mut s).unwrap();
    let title = s.selection()[0];
    s.execute("align.hcenter", &json!({"ids":[title]})).unwrap();
    s.execute("transform.move", &json!({"dx":0,"dy":5})).unwrap();
    s.set_tool(ToolId::Rectangle);
    for (k, x, y) in [(PointerKind::Down, 50., 60.), (PointerKind::Move, 150., 110.), (PointerKind::Move, 350., 150.), (PointerKind::Up, 350., 150.)]
    {
        s.pointer(&PointerEvent::at(k, x, y, 1.)).unwrap();
    }
    let rect = s.selection()[0];
    s.execute("fill.set", &json!({"ids":[rect],"index":0,"visible":false})).unwrap();
    s.execute("align.hcenter", &json!({"ids":[rect]})).unwrap();
    s.execute("arrange.backward", &json!({})).unwrap();
    let tape = s.recording.take().unwrap();
    let tape: Tape = serde_json::from_slice(&serde_json::to_vec(&tape).unwrap()).unwrap();
    assert_eq!(tape.steps.iter().filter(|x| x.command == "node.create").count(), 2);
    s.set_selection(vec![dest]);
    let before = s.doc().unwrap().clone();
    tape.play(&mut s, "draw").unwrap();
    let doc = s.doc().unwrap();
    let children = &doc.get(dest).unwrap().children;
    assert_eq!(children.len(), 2);
    assert!(!doc.get(children[0]).unwrap().fills[0].visible);
    let copy = doc.get(children[1]).unwrap();
    assert_eq!(copy.kind.text().unwrap().characters, "测试标题");
    assert_eq!(copy.transform, doc.get(title).unwrap().transform);
    assert_ne!(copy.guid, doc.get(title).unwrap().guid);
    s.undo().unwrap();
    assert_eq!(*s.doc().unwrap(), before);
}

#[test]
fn old_tape_refuses_image_and_accepts_explicit_targets() {
    let mut s = Session::new();
    let old: Tape = serde_json::from_value(json!({"steps":[
 {"command":"text.set","args":{"id":9,"characters":"标题"},"input":[9],"names":["旧标题"],"output":[9]},
 {"command":"fill.set","args":{"ids":[10],"index":0,"visible":false},"input":[10],"names":["旧矩形"],"output":[10]}]}))
    .unwrap();
    let r = id_of(&s.execute("shape.rectangle", &json!({})).unwrap()["id"]).unwrap();
    let t = id_of(&s.execute("text.create", &json!({"text":"字"})).unwrap()["id"]).unwrap();
    s.set_selection(vec![r]);
    let before = s.doc().unwrap().clone();
    assert!(old.play(&mut s, "old").unwrap_err().to_string().contains("文字图层"));
    assert_eq!(*s.doc().unwrap(), before);
    s.set_selection(vec![t, r]);
    old.play(&mut s, "old").unwrap();
    assert!(!s.doc().unwrap().get(r).unwrap().fills[0].visible);
}
