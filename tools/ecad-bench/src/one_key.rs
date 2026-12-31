//! Whether a wire landed on another contact block than the one it is drawn to, in a project as it is. Nothing is changed, and
//! nothing is timed.
//!
//! A symbol that lists no connection points has those of its device with the keys of its definition. The keys of a later contact block
//! are its numbers, and they can be the same ones. Each such symbol is a line, with every wire that ends where its point is drawn
//! and is joined to the other block's.

use std::path::Path;

use ecad_model::document::book::page_number;
use ecad_model::{ConnectionPointId, Document, Form, ItemKind, Subject};

const SEED: u64 = 0x0101_4B01;
/// How far a line's end may be from its point, in millimetres.
const ON_POINT: f64 = 1e-6;

/// The project at `path`, opened for reading only.
///
/// # Errors
/// The file does not open.
pub fn of_file(path: &Path) -> Result<String, String> {
    let opened = ecad_file::disk::DiskProject::open_read_only(path, SEED, "ecad-bench").map_err(|e| e.to_string())?;
    Ok(of(opened.ledger.document()))
}

/// The devices of `doc` with a symbol whose keys another of its symbols has too, and the wires joined to the wrong one.
pub fn of(doc: &Document) -> String {
    let name = |t: ConnectionPointId| doc.connection_points().get(&t).and_then(|p| p.label.as_ref()).map_or_else(|| "?".into(), ToString::to_string);
    let (mut lines, mut symbols, mut wrong) = (Vec::new(), 0, 0);
    for r in doc.representations().values().filter(|r| r.form == Form::Symbol && r.connection_points.is_empty()) {
        let Subject::Device(device) = r.subject else { continue };
        let Some(ItemKind::Symbol(placed)) = r.items.first().and_then(|i| doc.items().get(i)).map(|i| &i.kind) else { continue };
        let Some(definition) = doc.definitions().get(&placed.definition) else { continue };
        let tag = doc.devices().get(&device).and_then(|d| d.tag_shown()).unwrap_or_else(|| "(no tag)".into());
        let page = page_number(doc, r.page);
        let mut shared = Vec::new();
        for point in &definition.connection_points {
            let held: Vec<ConnectionPointId> =
                doc.connection_points_of(device).filter(|(_, p)| p.key.as_ref() == Some(&point.key)).map(|(t, _)| t).collect();
            let own = held.iter().find(|t| doc.representations_showing(**t).next().is_none()).or(held.first());
            let (Some(own), true) = (own, held.len() > 1) else { continue };
            let at = placed.placement.apply(point.at);
            for other in held.iter().filter(|t| *t != own) {
                shared.push(format!("{} and {}", name(*own), name(*other)));
                for route in doc.routes_at(*other).filter_map(|x| doc.routes().get(&x)).filter(|x| x.page == r.page) {
                    let ends = route.end_points().into_iter().flatten().zip(route.ends);
                    if ends.into_iter().any(|(p, e)| e.point() == Some(*other) && p.near(at, ON_POINT)) {
                        wrong += 1;
                        lines.push(format!("  WRONG: page {page}, {tag}: a line drawn to {} is joined to {}", name(*own), name(*other)));
                    }
                }
            }
        }
        if !shared.is_empty() {
            symbols += 1;
            lines.push(format!("page {page}, {tag}: one symbol for {}", shared.join(", ")));
        }
    }
    lines
        .push(format!("{symbols} symbols of {} devices share a key with another block; {wrong} lines joined to the wrong one.", doc.devices().len()));
    lines.join("\n")
}
