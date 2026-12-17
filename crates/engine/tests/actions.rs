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
