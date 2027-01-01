//! The demo project (`cargo xtask demo`): the checked-in command list builds without a refusal,
//! through the MCP `execute` tool, into the control panel it describes.

use ecad_mcp::{EcadMcp, Options, demo};
use ecad_model::{Author, Subject};

use crate::common::on_the_demo;

#[test]
fn the_demo_command_list_builds_the_control_panel() {
    let mut mcp = EcadMcp::in_memory("demo", 0xDE30, Options { write: true, ..Options::default() }).unwrap();
    let n = demo::run(&mut mcp, demo::COMMANDS).unwrap_or_else(|e| panic!("{e}"));
    assert!(n > 60, "{n} commands");
    let (doc, log) = mcp.with_session(|s, p| p.read(s, |p, _| (p.ledger.document().clone(), p.ledger.full_log().unwrap())).unwrap()).unwrap();
    // Six drawn pages, as named, the panel layout of +CP1, then the generated terminal plan, cable schedule,
    // revision list and BOM.
    let titles: Vec<&str> = doc.page_order().iter().map(|p| doc.pages()[p].title.as_str()).collect();
    // A new revisions page is titled Revision history.
    assert_eq!(
        titles,
        [
            "Power distribution",
            "Motor starter",
            "Control",
            "Field",
            "PLC digital",
            "PLC analogue",
            "Panel layout +CP1",
            "Terminal plan",
            "Cable schedule",
            "Revision history",
            "Parts list"
        ]
    );
    // Every transaction after the project's creation is the demo's, as an agent.
    assert!(log.iter().skip(1).all(|t| t.author == Author::Agent(demo::AUTHOR.into())));
    // It carries a logo, set as any project's is, with one for Black.
    let named = |i: Option<ecad_model::ImageId>| doc.images()[&i.unwrap()].name.to_string();
    assert_eq!([doc.settings().logo, doc.settings().logo_black].map(named), ["Logo", "Logo in black"]);
    assert!(ecad_electrical::images::logo(&doc).is_some());
    // The devices, by tag.
    let tags: Vec<String> =
        ecad_electrical::devices::json::devices(&doc, None).into_iter().map(|c| ecad_electrical::devices::tags::tag_words(&doc, c)).collect();
    // The sump sensor's plug is its sub-part, listed after the tagged devices.
    let want = [
        "-N11S00", "-N11S01", "-N11S02", "-N11S03", "-N11S04", "-B01", "-B11", "-F11", "-G01", "-H01", "-H02", "-H11", "-K01", "-K11", "-M01",
        "-N11", "-Q01", "-Q02", "-Q03", "-Q11", "-S01", "-S02", "-S11", "-X01", "-X02", "-B01 X01",
    ];
    assert_eq!(tags, want, "{tags:?}");
    // That plug says what its pins carry, and its unused pin nothing.
    let plug = doc.devices().values().find_map(|d| d.device_type.as_connector()).expect("the sensor's plug");
    let carries = ["1", "2", "3", "4"].map(|pin| plug.pin_description(pin));
    assert_eq!(carries, [Some("Supply 24 V"), None, Some("Supply 0 V"), Some("Level signal")]);
    // -K01 is one device across pages 2 to 5: power contacts, coil, hold-in NO, the lamp's NO, the NC, and the NO the PLC reads;
    // and its footprint on the panel layout.
    let k1 = doc.components_tagged("-K01")[0];
    assert_eq!(doc.representations_of(Subject::Device(k1)).count(), 7);
    assert_eq!(ecad_electrical::devices::tags::page_numbers(&doc, k1), [2, 3, 4, 5, 7]);
    assert_eq!(doc.devices()[&k1].get("manufacturer_part_no"), Some("CT-9A-24VDC"));
    // Cable -W01 leaves page 2 at its reference and continues on page 4:
    // two linked references, and each -X02 terminal has the motor's wire and the cable core's wire, on the sides of
    // its circle.
    assert_eq!(doc.cables().len(), 1);
    let references = ecad_electrical::references::cables::all(&doc);
    assert_eq!(references.len(), 2, "{references:?}");
    assert!(references.iter().all(|r| !r.orphan), "{references:?}");
    let x2 = doc.components_tagged("-X02")[0];
    let x2_connection_points: Vec<_> = doc.connection_points_of(x2).map(|(t, _)| t).collect();
    assert_eq!(x2_connection_points.len(), 16, "four terminals, a point on each side of each circle");
    // A terminal's points share its label.
    let mut terminals: std::collections::BTreeMap<String, Vec<ecad_model::ConnectionPointId>> = std::collections::BTreeMap::new();
    for t in &x2_connection_points {
        let label = doc.connection_points()[t].label.as_ref().map(ToString::to_string).unwrap_or_default();
        terminals.entry(label).or_default().push(*t);
    }
    assert_eq!(terminals.len(), 4, "{terminals:?}");
    let w01 = doc.cables_tagged("-W01")[0];
    let cores: Vec<_> = doc.cables()[&w01].cores.iter().filter_map(|c| c.wire()).collect();
    assert_eq!(cores.len(), 4, "each continued core is one wire");
    for sides in terminals.values() {
        let ends: Vec<_> = sides.iter().flat_map(|t| doc.ends_at(*t)).collect();
        assert_eq!(ends.len(), 2, "the motor's wire and the core's");
        assert!(ends.iter().any(|(w, _)| cores.contains(w)), "a core of -W01 lands on each -X02 terminal");
    }
    // The drawing agrees with the model everywhere.
    assert!(ecad_model::connectivity::derive::mismatches(&doc, 1e-9).is_empty(), "{:?}", ecad_model::connectivity::derive::mismatches(&doc, 1e-9));
}

/// The demo's nets and wire numbers, through devices, cables, cable references, continuations and
/// the junction, and its Checks list.
#[test]
fn the_demo_nets_and_wire_numbers() {
    let (_folder, mut mcp) = on_the_demo();
    let doc = mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone()).unwrap()).unwrap();
    // Every conductor's label, by page, as the pages show them.
    let mut shown: Vec<String> = Vec::new();
    for (i, page) in doc.page_order().iter().enumerate() {
        let mut labels: Vec<String> =
            ecad_engine::wires::draw::labels_on_page(&doc, *page).into_iter().map(|l| format!("{}: {}", i + 1, l.text)).collect();
        labels.sort();
        labels.dedup();
        shown.extend(labels);
    }
    let mut places = ecad_model::naming::numbering::Places::new(&doc);
    let checks: Vec<String> =
        ecad_engine::checks::all(&doc, 1e-9).iter().map(|c| format!("{:?} {} {}", c.kind, c.locator(&mut places), c.which())).collect();
    // Recorded from the build. Page 1: L1-L3 on each side of the isolator -Q01, N and PE on their buses, L1 and N
    // through the control supply breaker -Q02, and the PSU outputs, which run through continuations 24V and 0V.
    // Page 2: L1-L3 through the motor breaker, contactor and overload, to the cable reference. Page 3: 24V-01 on to
    // the control breaker and the control nets, 0V-01 through the T. Page 4: the same 24V-01 and 0V-01, the
    // NC-to-lamp wire 24V-09, the level sensor's signal 24V-20, whose number is fixed because its arrow has it, and -W01's cores: each core is one wire from -F11 to -X02 (a core shows its number
    // only), in the net of the motor's wire. Page 5: what the PLC's outputs work and its inputs read. Page 6: the signals of the
    // analogue channels, of no potential.
    let want = [
        "1: 0V-01  0.5  BU",
        "1: 24V-01  0.5  BU",
        "1: L1-01  2.5  BN",
        "1: L1-02  2.5  BN",
        "1: L1-03  2.5  BN",
        "1: L2-01  2.5  BK",
        "1: L2-02  2.5  BK",
        "1: L3-01  2.5  GY",
        "1: L3-02  2.5  GY",
        "1: N-01  2.5  BU",
        "1: N-02  2.5  BU",
        "1: PE  2.5  GN/YE",
        "2: L1-02  2.5  BN",
        "2: L1-04  2.5  BN",
        "2: L1-05  2.5  BN",
        "2: L2-02  2.5  BK",
        "2: L2-03  2.5  BK",
        "2: L2-04  2.5  BK",
        "2: L3-02  2.5  GY",
        "2: L3-03  2.5  GY",
        "2: L3-04  2.5  GY",
        "3: 0V-01  0.5  BU",
        "3: 24V-01  0.5  BU",
        "3: 24V-02  0.5  BU",
        "3: 24V-03  0.5  BU",
        "3: 24V-04  0.5  BU",
        "3: 24V-05  0.5  BU",
        "3: 24V-06  0.5  BU",
        "3: 24V-07  0.5  BU",
        "3: 24V-08  0.5  BU",
        "4: 0V-01  0.5  BU",
        "4: 24V-01  0.5  BU",
        "4: 24V-09  0.5  BU",
        "4: 24V-20  0.5  BU",
        "4: L1-06  2.5  BN",
        "4: L2-05  2.5  BK",
        "4: L3-05  2.5  GY",
        "4: PE  2.5  GN/YE",
        "5: 0V-01  0.5  BU",
        "5: 24V-01  0.5  BU",
        "5: 24V-10  0.5  BU",
        "5: 24V-11  0.5  BU",
        "5: 24V-12  0.5  BU",
        "5: 24V-13  0.5  BU",
        "5: 24V-14  0.5  BU",
        "5: 24V-20  0.5  BU",
        "5: 24V-21  0.5  BU",
        "5: 24V-22  0.5  BU",
        "6: 01  0.5  BK",
        "6: 02  0.5  BK",
        "6: 03  0.5  BK",
        "6: 0V-01  0.5  BU",
        "6: 24V-01  0.5  BU",
    ];
    assert_eq!(shown, want, "{shown:#?}");
    // No two labels touch, on any page (page 2 is the busiest).
    for page in doc.page_order() {
        let labels = ecad_engine::wires::draw::labels_on_page(&doc, *page);
        for (i, x) in labels.iter().enumerate() {
            for y in labels.iter().skip(i + 1) {
                let (p, q) = (ecad_electrical::wires::labels::label_box(x), ecad_electrical::wires::labels::label_box(y));
                let meet = p.0.x < q.1.x && q.0.x < p.1.x && p.0.y < q.1.y && q.0.y < p.1.y;
                assert!(!meet, "{} and {} touch", x.text, y.text);
            }
        }
    }
    // 24V runs over pages 1 and 3 to 6 through continuations; the motor's net runs from the overload -F11 through
    // -W01's core and -X02 to the motor.
    let conn = doc.connectivity();
    let net = |n: &str| conn.nets_numbered(n).map(|(id, _)| id).collect::<Vec<_>>();
    assert_eq!(net("24V-01").len(), 1);
    let v24 = conn.net(net("24V-01")[0]).unwrap();
    assert_eq!(v24.names.iter().cloned().collect::<Vec<_>>(), ["24V"]);
    // A net by one of its device points (not by its number, which follows the drawing).
    let net_with = |point: &str| {
        conn.nets()
            .map(|(_, n)| ecad_electrical::wires::words::net_points(&doc, n))
            .find(|pts| pts.iter().any(|p| p == point))
            .unwrap_or_else(|| panic!("no net has {point}"))
    };
    let motor = net_with("-M01:U1");
    assert_eq!(motor.len(), 3, "{motor:?}");
    assert!(motor.iter().any(|p| p == "-F11:2") && motor.iter().any(|p| p.starts_with("-X02:")), "{motor:?}");
    // The motor is earthed from the incoming PE terminal, through the green-yellow core of -W01 and -X02's PE terminal.
    let earth = net_with("-M01:PE");
    assert!(earth.iter().any(|p| p == "-X01:5") && earth.iter().any(|p| p == "-X02:4"), "{earth:?}");
    let core =
        |wire: ecad_model::WireId| doc.cables().values().flat_map(|c| c.cores.iter()).find(|m| m.wire() == Some(wire)).and_then(|m| m.label_str());
    let x2 = doc.components_tagged("-X02")[0];
    let at_pe = doc.connection_points_of(x2).filter(|(_, t)| t.label.as_ref().is_some_and(|l| *l == "4")).map(|(t, _)| t);
    let landed: Vec<_> = at_pe.flat_map(|t| doc.ends_at(t)).filter_map(|(w, _)| core(w)).collect();
    assert_eq!(landed, ["GNYE"], "the PE terminal has the green-yellow core");
    // The start button, the contactor's hold-in contact and the contact of the PLC's relay lead to the overload's NC, which feeds the
    // coil.
    let start = net_with("-S02:14");
    assert!(start.iter().any(|p| p == "-K01:14") && start.iter().any(|p| p == "-F11:11") && start.iter().any(|p| p == "-K11:14"), "{start:?}");
    assert_eq!(net_with("-K01:A1"), ["-F11:12", "-K01:A1"]);
    // Checks, recorded from the build; each group says why it is there.
    assert_eq!(
        checks,
        [
            // -K01's function =PUMP is stored, and no box, page or project says =PUMP.
            "FunctionUnused 3/D2 -K01 is =PUMP, but none of its symbols is in =PUMP",
            // Notes stand by their kind. Required fields left blank: one row per field.
            "RequiredBlank  1 device has no Description",
            "RequiredBlank  25 devices have no Function",
            "RequiredBlank  11 parts have no Manufacturer",
            "RequiredBlank  11 parts have no Manufacturer Part No",
            "RequiredBlank  15 parts have no Qty",
            "RequiredBlank  15 parts have no Unit",
            "RequiredBlank  4 wires have no Size",
            "RequiredBlank  4 wires have no Colours",
            "RequiredBlank  1 cable has no Manufacturer",
            "RequiredBlank  1 cable has no Manufacturer Part No",
            "RequiredBlank  1 cable has no End location",
            "RequiredBlank  1 cable type has no Manufacturer",
            "RequiredBlank  1 cable type has no Manufacturer Part No",
            "RequiredBlank  2 terminal strips' terminals have no Manufacturer",
            "RequiredBlank  2 terminal strips' terminals have no Manufacturer Part No",
            "RequiredBlank  4 locations and functions have no Description",
            // The demo buys parts for its supply, motor, starter and PLC only; the rest, the panel's enclosure, upper rail and trunking too,
            // have no BOM row.
            "NoPart 2/C5 -F11",
            "NoPart 3/A2 -Q03",
            "NoPart 3/B2 -S01",
            "NoPart 3/C2 -S02",
            "NoPart 3/D7 -H01",
            "NoPart 4/B6 -B01",
            "NoPart 4/B4 -H02",
            "NoPart 4/C6 -B01 X01",
            "NoPart 7 +CP1's enclosure",
            "NoPart 7 rail 1 on +CP1",
            "NoPart 7 trunking 1 on +CP1",
            // Wires and cables with no rating data; a typed cable is rated, and the demo has chosen no rating table.
            "RatingNoData  43 wires and cables have no rating data",
            "RatingNoTable 2/D5 -W01: No rating table chosen",
            // -W01 is rated by its cable type, and its volt drop says what it lacks: the supply is the project's.
            "VoltdropMissing  Cables with no volt drop, no length: 1",
            // -W01 has no length: its own row, at its first drawing in the book.
            "CableNoLength 2/D5 -W01",
            // The control supply breaker feeds the power supply, which has no input current typed.
            "PowerLoadMissing 1/D5 -Q02 has no load whose current is known; not checked against its capacity of 6 A",
            "PowerNoLoadData  1 load under a source has no current and no power",
        ],
        "{checks:#?}"
    );
}

/// The demo's locations, its location box, the prefix of -K01's NC contact on page 3, the reports
/// and the generated pages.
#[test]
fn the_demo_locations_reports_and_generated_pages() {
    let (_folder, mut mcp) = on_the_demo();
    let read = |mcp: &mut EcadMcp| mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone()).unwrap()).unwrap();
    let doc = read(&mut mcp);
    // Nothing is inherited; the project, the page and the box only propose, at each device's go-to
    // symbol.
    let proposal = |doc: &ecad_model::Document, tag: &str| {
        let c = doc.components_tagged(tag)[0];
        let r = &doc.representations()[&ecad_electrical::symbols::reps::goto(doc, c, None).unwrap()];
        let x = ecad_electrical::locations::rep_context(doc, r, &mut ecad_electrical::locations::BoxCache::default());
        (ecad_electrical::locations::resolve(doc, c).value, x.value.unwrap_or_default(), x.source.word())
    };
    // Each device took its proposal when placed; the demo's +JB1 box moved -X02.
    let s = |v: &str| Some(v.to_string());
    assert_eq!(proposal(&doc, "-K01"), (s("+CP1"), "+CP1".to_string(), "project"));
    assert_eq!(proposal(&doc, "-G01"), (s("+CP1"), "+CP1".to_string(), "project"));
    assert_eq!(proposal(&doc, "-M01"), (s("+FIELD"), "+FIELD".to_string(), "page"));
    assert_eq!(proposal(&doc, "-X02"), (s("+JB1"), "+JB1".to_string(), "box"));
    // Accept every device's proposal, as a person does from the inspector's Use link.
    let tagged: Vec<(ecad_model::DeviceId, String)> = doc
        .devices()
        .keys()
        .filter(|c| ecad_electrical::locations::is_device(&doc, **c))
        .filter_map(|c| {
            let r = &doc.representations()[&ecad_electrical::symbols::reps::goto(&doc, *c, None)?];
            ecad_electrical::locations::rep_context(&doc, r, &mut ecad_electrical::locations::BoxCache::default()).value.map(|v| (*c, v))
        })
        .collect();
    for (c, v) in tagged {
        mcp.with_session(|s, _| s.execute("setlocation", &serde_json::json!({"device": c.hex(), "value": v})).map(|_| ()))
            .unwrap()
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let doc = read(&mut mcp);
    // -K01 (=PUMP, +CP1): its NC contact on page 4 (+FIELD) says +CP1 =PUMP under its tag; its
    // coil on page 3 =PUMP (no page or project function).
    let texts =
        |i: usize| -> Vec<String> { ecad_engine::devices::draw::texts_on_page(&doc, doc.page_order()[i]).into_iter().map(|t| t.value).collect() };
    let says = |i: usize, line: &str| texts(i).iter().any(|t| t == "-K01") && texts(i).iter().any(|t| t == line);
    assert!(says(3, "+CP1 =PUMP"), "{:?}", texts(3));
    assert!(says(2, "=PUMP"), "{:?}", texts(2));
    // Reports: no wire on the BOM; the cable row.
    let o = ecad_electrical::reports::kept::ReportModels::build(&doc);
    let bom = o.bom(ecad_electrical::reports::Group::Location);
    // A strip counts its terminals of a bought type; the demo's strips buy none. A device with no part has no row
    // (Checks lists it), nor have the panel layout's enclosure, upper rail and trunking, which have none either.
    let bought = doc.devices().values().filter(|d| d.main.as_deref().is_some_and(ecad_model::objects::parts::PartLine::is_bought)).count();
    let terminals: usize = o.strips.strips.values().flat_map(|s| s.types.iter()).filter(|t| t.on_bom()).map(|t| t.qty()).sum();
    assert_eq!(
        bom.iter().filter(|r| !r.devices.is_empty()).map(|r| usize::try_from(r.qty.0 / 1000).unwrap()).sum::<usize>(),
        bought + terminals,
        "the bought devices and terminals: {bom:#?}"
    );
    let panel: Vec<&str> = bom.iter().filter(|r| r.devices.is_empty()).filter_map(|r| r.description.as_deref()).collect();
    assert_eq!(panel, ["DIN rail TS35 \u{d7} 7.5"], "the PLC's rail; the enclosure, the other rail and the trunking have no part");
    let cables = o.cable_table();
    let row: Vec<String> = cables.rows[0].iter().map(|c| c.text.clone()).collect();
    // Cores is the offer read from the type (4G). -W01 continues on page 4, so each core is a wire drawn from +CP1
    // to -X02 (+JB1): all 4 used, GNYE for the motor's earth. From is the end of the first core drawn (its end A).
    assert_eq!(row[..7], ["-W01", "H07RN-F 4G1.5", "4", "+CP1", "+JB1", "4", "0"], "{row:?}");
    let table = o.bom_table(ecad_electrical::reports::Group::Location);
    assert!(!table.rows.iter().any(|r| r[2].text == "-S01"), "-S01 has no part, so no row");
    // The generated pages.
    let kinds: Vec<_> = doc.page_order().iter().filter_map(|p| ecad_electrical::pages::generated::kind_of(&doc, *p)).collect();
    assert_eq!(
        kinds,
        [ecad_model::GenKind::TerminalBlocks, ecad_model::GenKind::Report, ecad_model::GenKind::Revisions, ecad_model::GenKind::Report]
    );
}

/// The demo prints the logo it was given, in colour and in Black, and none once it is taken out.
#[test]
fn the_demo_says_what_it_is_and_prints_its_logo() {
    let (folder, mut mcp) = on_the_demo();
    let info = mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().project().info.clone())).unwrap().unwrap();
    for field in ["title", "project_number", "drawing_number", "customer", "site", "status", "company", "notice"] {
        let field = <ecad_model::InfoField as ecad_model::Word>::parse(field).unwrap();
        assert!(info.get(field).is_some_and(|v| !v.trim().is_empty()), "{field:?} is blank");
    }
    let mut prints = |logo: bool, colour: &str| {
        let path = folder.path().join(format!("{logo}-{colour}.pdf"));
        let print = serde_json::json!({"path": path.to_string_lossy(), "colour": colour, "scope": {"pages": "1"}});
        mcp.with_session(|s, _| {
            if !logo {
                s.execute("projectlogo", &serde_json::json!({})).unwrap();
            }
            s.execute("printbook", &print).unwrap();
        })
        .unwrap();
        let pdf = std::fs::read(path).unwrap();
        [&b"/Subtype/Image"[..], b"/Subtype /Image"].iter().any(|w| pdf.windows(w.len()).any(|x| x == *w))
    };
    assert_eq!([prints(true, "colour"), prints(true, "mono"), prints(false, "colour")], [true, true, false]);
}
