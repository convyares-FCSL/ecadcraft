//! The types of cable and wire of the libraries that are on, as the lists of the types of a project offer them after the project's own.
//!
//! **Update map:** read again when a library on the shelf changes.

use std::sync::Arc;

use ecad_engine::libraries::Shelf;
use ecad_engine::libraries::parts::{Conductor, PartKind, PartQuery, PartpickParams};
use ecad_model::WireId;
use ecad_text_macros::tr;
use ecad_widgets::pick::{PickItem, PickList};

/// What the value of a library's type begins with in a list; no ID of a project's type does.
const LIBRARY: &str = "library/";

/// A type in a library: the library by its ID, and the type by its number, else its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeRef {
    library: String,
    name: String,
}

impl TypeRef {
    /// What [`TypeRef::value`] wrote; `None` for a type of the project.
    pub(crate) fn parse(value: &str) -> Option<TypeRef> {
        let (library, name) = value.strip_prefix(LIBRARY)?.split_once('/')?;
        Some(TypeRef { library: library.into(), name: name.into() })
    }

    fn value(&self) -> String {
        format!("{LIBRARY}{}/{}", self.library, self.name)
    }

    /// The command that gives it to `cables` or to `wires`.
    pub(crate) fn take(&self, cables: Vec<String>, wires: Vec<WireId>) -> PartpickParams {
        PartpickParams { cables, wires, part: self.name.clone(), library: Some(self.library.clone()), ..PartpickParams::default() }
    }
}

/// A type as a list offers it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LibraryType {
    pub(crate) of: TypeRef,
    pub(crate) name: String,
    /// What its library is called.
    pub(crate) from: String,
}

/// The types of the libraries that are on.
#[derive(Debug, Clone, Default)]
pub(crate) struct LibraryTypes {
    /// Every type of wire.
    pub(crate) wires: Arc<Vec<LibraryType>>,
    /// The types of cable that no manufacturer is said of.
    pub(crate) cables: Arc<Vec<LibraryType>>,
    seen: Option<u64>,
}

impl LibraryTypes {
    pub(crate) fn read(&mut self, shelf: &Shelf) {
        if self.seen == Some(shelf.serial()) {
            return;
        }
        let of = |is: Conductor, generic: bool| {
            let found = shelf.find_parts(&PartQuery { kind: Some(PartKind::Conductor(is)), generic, ..PartQuery::default() });
            let one = |p: &Arc<ecad_engine::libraries::parts::PartRow>| LibraryType {
                of: TypeRef { library: p.library.hex(), name: p.number.to_string() },
                name: p.number.to_string(),
                from: p.from.to_string(),
            };
            Arc::new(found.iter().map(one).collect::<Vec<_>>())
        };
        (self.wires, self.cables, self.seen) = (of(Conductor::Wire, false), of(Conductor::Cable, true), Some(shelf.serial()));
    }
}

/// Those of `types` whose name is not among `names`, each by its value and with its library after its name.
pub(crate) fn beside(types: &[LibraryType], names: &[(String, String)]) -> Vec<(String, String)> {
    let new = types.iter().filter(|t| !names.iter().any(|(_, n)| *n == t.name));
    new.map(|t| (t.of.value(), tr!("library.types.of_library", name = t.name.clone(), library = t.from.clone()).to_string())).collect()
}

/// Offer `types` at the end of `list`, each under its library's name, but those whose name it has.
pub(crate) fn add(list: &mut PickList, types: &[LibraryType]) {
    let new: Vec<PickItem> = types
        .iter()
        .filter(|t| !list.items.iter().any(|i| i.text == t.name))
        .map(|t| PickItem {
            group: tr!("library.types.from", library = t.from.clone()).to_string(),
            text: t.name.clone(),
            value: t.of.value(),
            ..PickItem::default()
        })
        .collect();
    list.items.extend(new);
}
