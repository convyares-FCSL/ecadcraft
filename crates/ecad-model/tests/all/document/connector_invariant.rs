//! Invariant I7 refuses a definition whose bridge names a
//! key it has no terminal for and no placement writes; side keys and level keys are allowed.

use ecad_model::{Author, ConnectionPointDef, Definition, DefinitionId, Ledger, Op, Pt};

fn def(bridges: &[&[&str]]) -> Definition {
    Definition {
        name: "test".parse().unwrap(),
        origin: None,
        graphics: Vec::new(),
        connection_points: vec![ConnectionPointDef {
            key: "1".parse().unwrap(),
            label: Some("1".parse().unwrap()),
            at: Pt::new(0.0, 0.0),
            accepts: Default::default(),
            polarity: None,
            role: None,
            earth: None,
        }],
        bridges: bridges.iter().map(|g| g.iter().map(|k| k.parse().unwrap()).collect()).collect(),
        ..Definition::new("d".parse().unwrap())
    }
}

fn embed(bridges: &[&[&str]]) -> Result<(), String> {
    let mut l = Ledger::new(44);
    l.commit(Author::User, "embed", vec![Op::EmbedDefinition { id: DefinitionId(7), definition: def(bridges) }])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn a_bridge_names_only_keys_a_placement_can_write() {
    assert!(embed(&[]).is_ok());
    assert!(embed(&[&["1", ".s"]]).is_ok(), "own key and a side key");
    assert!(embed(&[&[".s", ".p"]]).is_ok(), "the connector halves' bridge");
    assert!(embed(&[&[".1.1", ".2.1"]]).is_ok(), "level clamp keys");
    let e = embed(&[&[".s", ".in"]]).unwrap_err();
    assert!(e.contains(".in"), "{e}");
    assert!(".x".parse::<ecad_model::PointKey>().is_err(), "not a key at all");
    assert!(embed(&[&["1", "2"]]).is_err(), "a plain key the definition lacks");
    assert!(embed(&[&[".100.1"]]).is_err(), "a level beyond the range");
    let key = |k: &str| k.parse::<ecad_model::PointKey>().unwrap();
    assert!(ecad_model::document::invariant::is_placement_key(&key(".p")) && !ecad_model::document::invariant::is_placement_key(&key(".in")));
}
