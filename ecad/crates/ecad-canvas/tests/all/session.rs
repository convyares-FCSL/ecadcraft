//! The same work in our session and in CADCraft's: what is asked, said, drawn, selected and undone after every step. And the
//! owner of a drawing, who has the last word on every change.

use std::any::Any;
use std::sync::{Arc, Mutex, Once};

use ecad_canvas::cadcraft::doc::{Drawing, EntityKind};
use ecad_canvas::own::compare::session_differences;
use ecad_canvas::own::doc as own;
use ecad_canvas::own::doc::color::Rgb;
use ecad_canvas::own::geom::{Vec2, Vec3};
use ecad_canvas::own::session::{
    CommandSpec, Commit, DocumentOwner, EngineError, Mark, MarkShape, Result, Session, Start, Verdict, set_extension_commands,
};
use serde_json::{Value, json};

/// The page of awkward shapes, without polylines of one corner: those draw nothing, and only CADCraft's window takes them.
fn page() -> Drawing {
    let mut d = crate::picture::page();
    let dots = d.model.iter().filter(|e| matches!(&e.kind, EntityKind::LwPolyline(p) if p.vertices.len() < 2));
    let dots: Vec<_> = dots.map(|e| e.handle).collect();
    dots.into_iter().for_each(|h| drop(d.model.remove(h)));
    d
}

/// Adds the commands that fail. Every test that opens a session does so first: the list is made once, for all of them.
fn add_faulty() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| assert!(set_extension_commands(faulty)));
}

pub(crate) fn same(work: &str) {
    add_faulty();
    let mut found = session_differences(&page(), work);
    found.truncate(12);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn lines_by_typing_and_by_clicking() {
    same(
        "line
        1,1
        :at 9,4
        @5,0
        @3<90
        10<45
        :at 200,3
        7.5
        u
        3/4
        :ortho on
        12
        1'6\"
        :ortho off
        nonsense
        undo
        c
        
        2,2 3,3 3,3

        l 0,0 10,0 10,10 c
        u
        redo
        u
        u
        redo
        line
        5,5
        :esc
        :esc
        line {\"points\": [[0,0],[1,1],[1,1],[4,0]], \"closed\": true}
        line {\"points\": [[0,0]]} # answer, fails
        line {\"points\": 3} # fails
        line {bad # fails
        nothing # fails
        LINE 1,1 2,2
        circle",
    );
}

#[test]
fn selecting_by_clicks_and_words() {
    same(
        ":click 37,11
        :click 500,500
        :click -10,-10
        :shift 37,11
        :click 60,60
        :click 10,10
        :esc
        selectall
        :esc
        select
        all
        r
        l
        u
        u
        u
        a
        w
        0,0
        60,60
        c 60,60 0,0
        f 0,0 100,30 50,200
        
        wp 0,0 100,0 u 100,0 100,100 0,100
        
        cp 0,0 100,0 100,100
        
        box 60,60 0,0
        g nothing
        g
        :esc
        select si
        all
        select
        p
        nonsense
        :click 1000,1000
        :click 0,0
        
        :run select {\"window\": [[0,0],[80,80]]}
        :run select {\"at\": [37,11], \"add\": true}
        :run select {\"fence\": [[0,0],[80,80]]}
        :run select {\"handle\": \"zz\"} # fails
        :run select {}
        :run select {\"clear\": true}
        :run undo # answer
        :run redo
        :drag 5,5
        :click 90,90",
    );
}

/// What an owner in these tests does when a command ends.
#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Accepts,
    Refuses,
    /// Starts a command of its own from inside the answer.
    Nests,
    Panics,
}

/// Keeps every drawing it accepted.
struct Owner {
    mood: Mood,
    kept: Vec<Arc<own::Drawing>>,
    undone: Vec<Arc<own::Drawing>>,
    heard: Vec<String>,
}

impl Owner {
    fn put_back(&self, s: &mut Session) {
        if let (Ok(st), Some(d)) = (s.state_mut(), self.kept.last()) {
            st.doc = d.clone();
        }
    }
}

impl DocumentOwner for Owner {
    fn refuse_start(&self, _s: &Session, _uid: u64, start: Start<'_>) -> Option<String> {
        matches!(start, Start::Command("undo")).then(|| "use U".into())
    }
    fn commit(&mut self, s: &mut Session, c: &Commit<'_>) -> Verdict {
        self.heard.push(c.command.into());
        match self.mood {
            Mood::Accepts => {
                self.kept.push(s.state().unwrap().doc.clone());
                Verdict::Accept
            }
            Mood::Refuses => {
                self.put_back(s);
                Verdict::Refuse("not on this page".into())
            }
            Mood::Nests => {
                let nested = s.execute("line", &json!({ "points": [[0, 0], [1, 1]] })).unwrap_err();
                self.put_back(s);
                Verdict::Refuse(nested.to_string())
            }
            Mood::Panics => panic!("the owner's fault"),
        }
    }
    fn undo(&mut self, s: &mut Session, _uid: u64) -> Result<Option<String>> {
        if self.kept.len() < 2 {
            return Ok(None);
        }
        let Some(last) = self.kept.pop() else { return Ok(None) };
        self.undone.push(last);
        self.put_back(s);
        Ok(Some("Kept step".into()))
    }
    fn redo(&mut self, s: &mut Session, _uid: u64) -> Result<Option<String>> {
        let Some(next) = self.undone.pop() else { return Ok(None) };
        self.kept.push(next);
        self.put_back(s);
        Ok(Some("Kept step".into()))
    }
    fn save(&mut self, _s: &mut Session, _uid: u64, _path: Option<&str>, _save_as: bool) -> Result<Value> {
        Ok(Value::Null)
    }
    fn is_unsaved(&self) -> bool {
        false
    }
    fn close_needs_prompt(&self, _uid: u64) -> bool {
        false
    }
    fn closed(&mut self, _s: &mut Session, _uid: u64) -> bool {
        true
    }
    fn overlay(&self, _s: &Session, _uid: u64) -> Vec<Mark> {
        let mark = |x: f64, size: f32| Mark { at: Vec2::new(x, 0.0), shape: MarkShape::Dot, size, stroke: 1.0, color: Rgb(0, 0, 0) };
        vec![mark(1.0, 8.0), mark(f64::NAN, 8.0), mark(2.0, f32::INFINITY), mark(3.0, -1.0)]
    }
    fn recover(&mut self, s: &mut Session) {
        self.put_back(s);
        self.heard.push("recovered".into());
    }
    fn label(&self) -> String {
        "test".into()
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[test]
fn the_owner_of_a_drawing_has_the_last_word() {
    add_faulty();
    let mut s = Session::new();
    let st = s.state().unwrap();
    let (uid, start) = (st.uid, st.doc.clone());
    let owner = Arc::new(Mutex::new(Owner { mood: Mood::Accepts, kept: vec![start], undone: Vec::new(), heard: Vec::new() }));
    s.ext.bind(uid, owner.clone());
    let set = |mood| owner.lock().unwrap_or_else(|p| p.into_inner()).mood = mood;
    let shapes = |s: &Session| s.doc().unwrap().model.len();
    let line = json!({ "points": [[0, 0], [5, 5]] });

    s.execute("line", &line).unwrap();
    s.cmdline("line 0,0 9,0 9,9").unwrap();
    s.cmdline("").unwrap();
    assert_eq!(shapes(&s), 3);
    assert!(s.state().unwrap().undo.is_empty(), "the owner keeps the steps");
    assert!(!s.has_unsaved_work() && !s.close_needs_prompt(0), "the owner says what is saved");

    set(Mood::Refuses);
    assert_eq!(s.execute("line", &line).unwrap_err().to_string(), "not on this page");
    s.cmdline("line 0,0 9,0").unwrap();
    s.cmdline("").unwrap();
    assert_eq!(s.log.last().unwrap(), "not on this page");
    assert_eq!(shapes(&s), 3);
    assert!(s.execute("undo", &Value::Null).unwrap_err().to_string().ends_with("use U"));

    set(Mood::Nests);
    assert!(s.execute("line", &line).unwrap_err().to_string().contains("busy"));
    assert_eq!(shapes(&s), 3);

    set(Mood::Panics);
    assert!(s.execute("line", &line).unwrap_err().to_string().contains("rebuilt"));
    assert_eq!(shapes(&s), 3);
    set(Mood::Accepts);

    let revision = s.state().unwrap().revision;
    assert_eq!(s.undo().unwrap().as_deref(), Some("Kept step"));
    assert_eq!(shapes(&s), 1);
    assert!(s.state().unwrap().revision > revision, "the picture is made again");
    s.redo().unwrap();
    assert_eq!(shapes(&s), 3);

    assert_eq!(s.owner_overlay().len(), 1, "marks that can't be drawn are left out");
    s.close_drawing(0).unwrap();
    assert!(s.docs.is_empty() && s.ext.owners().is_empty());
    let heard = &owner.lock().unwrap_or_else(|p| p.into_inner()).heard;
    assert_eq!(heard.join(" "), "line line line line line line recovered");
}

/// Commands of the test's own: one that panics, one that draws a line of no length anyone can give, one that runs inside
/// another.
fn faulty() -> Vec<CommandSpec> {
    fn draw(s: &mut Session, x: f64) {
        let end = |x| Vec3::new(x, 0.0, 0.0);
        s.add_entity(own::EntityKind::Line(own::Line { a: end(0.0), b: end(x) })).unwrap();
    }
    vec![
        CommandSpec::new("test.panic", "Panic", |s, _| {
            draw(s, 1.0);
            panic!("a fault")
        }),
        CommandSpec::new("test.endless", "Endless", |s, _| {
            draw(s, f64::INFINITY);
            Ok(Value::Null)
        }),
        CommandSpec::new("test.inside", "Inside", |s, _| {
            draw(s, 7.0);
            Ok(Value::Null)
        })
        .transparent(),
    ]
}

#[test]
fn a_command_that_fails_changes_nothing_and_one_inside_another_is_part_of_it() {
    add_faulty();
    let mut s = Session::new();
    s.cmdline("line 0,0 5,0 5,5 c").unwrap();
    let before = s.state().unwrap().doc.clone();
    for id in ["test.panic", "test.endless"] {
        let failed = s.execute(id, &Value::Null);
        assert!(matches!(failed, Err(EngineError::Internal(..) | EngineError::BadParams { .. })), "{failed:?}");
        assert!(Arc::ptr_eq(&before, &s.state().unwrap().doc));
    }
    assert_eq!(s.state().unwrap().undo.len(), 1);
    s.cmdline("line 0,0 5,0 'test.inside 5,5").unwrap();
    assert!(s.running.is_some());
    s.cmdline("").unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 6);
    s.undo().unwrap();
    assert_eq!(s.doc().unwrap().model.len(), 3, "one step takes both back");
}

/// Lines, an arc and a circle with room between them, to line up with.
fn apart() -> Drawing {
    let mut s = ecad_canvas::cadcraft::Session::empty();
    s.open_drawing(Drawing::new_metric(), "page", None);
    for (id, params) in [
        ("line", json!({ "points": [[0, 0], [40, 0]] })),
        ("line", json!({ "points": [[100, 60], [130, 90]] })),
        ("circle", json!({ "center": [200, 100], "radius": 15 })),
        ("arc", json!({ "center": [60, 150], "radius": 20, "start": 0, "end": 90 })),
        ("line", json!({ "points": [[150, 0], [150, 200]] })),
    ] {
        s.execute(id, &params).unwrap();
    }
    s.doc().unwrap().clone()
}

fn same_on(d: &Drawing, work: &str) {
    add_faulty();
    let mut found = session_differences(d, work);
    found.truncate(8);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn points_rested_on_send_paths_to_line_up_with() {
    same_on(
        &apart(),
        "line
        :over 40,0
        :over 70,0.4
        :rest 40.3,0.2
        :over 70,0.4
        :over 40.2,55
        :rest 100,60
        :over 40.3,60.2
        :over 100.3,0.4
        :pick 100.3,0.4
        :over 100.3,30
        25
        :over 149.8,0.3
        :rest 40.3,0.2
        :over 70,0.4
        :rest 130,90
        :over 140,100.2
        :rest 80,150
        :rest 60,170
        :over 45.9,164
        :over 60.2,120
        :over 200,100.2
        :rest 200,100.1
        :over 149.7,100.2
        :pick 149.7,100.2
        :set otrack 0
        :over 200.2,60
        :over 140,100.2
        :set otrack 1
        :set polar 30
        :over 100,129.1
        7
        :set polar 0
        :over 100,129.1
        :ortho on
        :over 30,20
        :ortho off
        :set snap 1
        :over 33.3,20.1
        :rest 0,0
        :rest 40,0
        :rest 100,60
        :rest 130,90
        :rest 150,0
        :rest 150,200
        :rest 200,100
        :rest 60,150
        :over 60.2,60.1
        :esc
        :over 40.2,55
        select
        :over 40.2,0.1",
    );
}

#[test]
fn parallel_and_apparent_snaps_follow_what_was_rested_on() {
    same_on(
        &apart(),
        "line
        0,30
        :set osmode 8192
        :rest 115.1,75
        :over 40.2,70
        :over 60,70
        :pick 40.2,70
        :rest 115.1,75
        :over 60,70
        :set osmode 2049
        :rest 20,0.2
        :over 150.2,0.3
        :over 100,0.2
        :rest 115.1,75
        :over 40.2,0.3
        :rest 215,100
        :over 185.2,100
        :set osmode 20481
        :over 40.2,0.3
        :rest 40.2,0.3
        :over 70,0.3",
    );
}

#[test]
fn words_help_to_give_a_point() {
    same_on(
        &apart(),
        "line
        from
        40,0
        @10,5
        from 0,0 7,8
        m2p
        0,0
        10,20
        mtp from 1,1 @1,1 20,20
        .x 3,4 5,6
        .y
        3,4 # prompt
        :over 50,50 # prompt
        5,6
        mid
        :pick 20.3,0.4
        END 39.8,0.1
        end 500,500
        cen
        mid
        :pick 215,100
        :pick 20,0
        _endp
        nothing

        :set polar 0
        non
        :pick 40.2,0.1
        :set polar 90
        from

        from
        :over 150,3
        9,9
        12
        m2p mid 20,0 cen 215,100
        tan 200,115
        per 150,40
        u
        c
        circle 20,20 mid 20,0
        circle
        3p 0,0
        from 1,1 0,0 5,5
        line from
        :esc
        move all

        mid 20,0 end 40,0
        zoom # prompt
        c
        20,20
        50
        zoom # prompt
        cen # prompt",
    );
}
