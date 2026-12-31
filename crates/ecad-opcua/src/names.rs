//! The variables of a server: their paths, their types and their nodes.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use ecad_plc_link::plc::{Trouble, Variable, VariableKind};
use ecad_plc_link::value::ValueType;
use opcua::client::Session;
use opcua::client::browser::BrowseResultItem;
use opcua::types::{
    AttributeId, BrowseDescription, BrowseDirection, DataValue, Identifier, NodeClass, NodeClassMask, NodeId, NumericRange, ObjectId, QualifiedName,
    ReadValueId, ReferenceDescription, ReferenceTypeId, TimestampsToReturn, Variant,
};

use crate::trouble::failed;

/// The most variables that are listed, and the longest array whose elements are. A server says how long an array is, whatever it holds.
const MOST: usize = 200_000;
const LONGEST: u32 = 10_000;
/// The most types a type is made from, one from the other.
const DEEPEST: usize = 20;
/// All that a browse can tell of a node.
const TELL_ALL: u32 = 63;
/// What a type that can't be told is called.
const UNKNOWN: &str = "unknown";
const TWO_OF_ONE_NAME: &str = "two variables of one name";

/// How many nodes a server takes in one request.
#[derive(Clone, Copy)]
pub(crate) struct Most {
    pub(crate) read: usize,
    pub(crate) write: usize,
    pub(crate) browse: usize,
}

/// Where a variable is, on this connection.
#[derive(Clone)]
pub(crate) struct Place {
    pub(crate) node: NodeId,
    /// Its place in an array.
    pub(crate) index: Option<u32>,
    pub(crate) kind: ValueType,
}

/// Where a variable is, on any connection: the number of a namespace can change, its address does not.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    namespace: String,
    identifier: Identifier,
    index: Option<u32>,
}

impl Node {
    pub(crate) fn of(place: &Place, namespaces: &[String]) -> Option<Node> {
        let namespace = namespaces.get(usize::from(place.node.namespace))?.clone();
        Some(Node { namespace, identifier: place.node.identifier.clone(), index: place.index })
    }

    /// The question for its value on a connection with these namespaces. `None`: the server has no such namespace any more.
    pub(crate) fn value(&self, namespaces: &[String]) -> Option<ReadValueId> {
        let namespace = namespaces.iter().position(|address| *address == self.namespace)?;
        let node = NodeId { namespace: u16::try_from(namespace).ok()?, identifier: self.identifier.clone() };
        Some(attribute(&node, AttributeId::Value, self.index))
    }
}

pub(crate) fn attribute(node: &NodeId, attribute: AttributeId, index: Option<u32>) -> ReadValueId {
    ReadValueId {
        node_id: node.clone(),
        attribute_id: attribute as u32,
        index_range: index.map_or(NumericRange::None, NumericRange::Index),
        data_encoding: QualifiedName::null(),
    }
}

pub(crate) async fn read_all(session: &Session, asked: &[ReadValueId], most: usize) -> Result<Vec<DataValue>, Trouble> {
    let mut all = Vec::with_capacity(asked.len());
    for part in asked.chunks(most.max(1)) {
        let got = session.read(part, TimestampsToReturn::Neither, 0.0).await.map_err(failed)?;
        if got.len() != part.len() {
            return Err(Trouble::NotUnderstood("fewer answers than questions".to_owned()));
        }
        all.extend(got);
    }
    Ok(all)
}

/// The variables of the server, by their names, and where each is that can be used.
pub(crate) async fn names(session: Arc<Session>, most: Most) -> Result<(Vec<Variable>, HashMap<String, Place>), Trouble> {
    let found = browse(&session, most).await?;
    let parents: HashSet<NodeId> = found.iter().map(|(parent, _)| parent.clone()).collect();
    let variables: Vec<(NodeId, String)> = paths(found).into_iter().filter(|found| found.is_variable).map(|found| (found.node, found.path)).collect();
    let asks = [AttributeId::DataType, AttributeId::UserAccessLevel, AttributeId::ArrayDimensions, AttributeId::ValueRank];
    let asked: Vec<ReadValueId> = variables.iter().flat_map(|(node, _)| asks.map(|which| attribute(node, which, None))).collect();
    let told = read_all(&session, &asked, most.read).await?;
    let told: Vec<Told> = told.chunks(asks.len()).map(Told::of).collect();
    let kinds = types(&session, told.iter().filter_map(|told| told.kind.clone()).collect(), most.read).await?;

    let mut list = Listed::default();
    for ((node, path), told) in variables.into_iter().zip(told) {
        let kind = told.kind.as_ref().and_then(|kind| kinds.get(kind)).cloned().unwrap_or_else(|| VariableKind::NotUsable(UNKNOWN.to_owned()));
        let is_usable = matches!(kind, VariableKind::Usable(_));
        // Its members or its elements are listed one by one.
        if parents.contains(&node) && (!is_usable || told.shape != Shape::One) {
            continue;
        }
        match told.shape {
            Shape::One => list.add(path, kind, (&node, None), told.can_write),
            Shape::Array(length) if length <= LONGEST && is_usable => {
                for at in 0..length {
                    list.add(format!("{path}[{at}]"), kind.clone(), (&node, Some(at)), told.can_write);
                }
            }
            Shape::Array(_) | Shape::Other => {
                let of = match kind {
                    VariableKind::Usable(kind) => kind.to_string(),
                    VariableKind::NotUsable(name) => name,
                };
                list.add(path, VariableKind::NotUsable(format!("ARRAY OF {of}")), (&node, None), told.can_write);
            }
        }
        if list.variables.len() > MOST {
            return Err(too_many());
        }
    }
    list.variables.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((list.variables, list.places))
}

fn too_many() -> Trouble {
    Trouble::NotUnderstood(format!("more than {MOST} variables"))
}

/// Every node under the folder Objects but those of the standard itself, each with the node it was found under.
async fn browse(session: &Session, most: Most) -> Result<Vec<(NodeId, ReferenceDescription)>, Trouble> {
    let seen: Arc<Mutex<Vec<(NodeId, ReferenceDescription)>>> = Arc::default();
    let found = Arc::clone(&seen);
    let down = |node: NodeId| BrowseDescription {
        node_id: node,
        browse_direction: BrowseDirection::Forward,
        reference_type_id: ReferenceTypeId::HierarchicalReferences.into(),
        include_subtypes: true,
        node_class_mask: (NodeClassMask::OBJECT | NodeClassMask::VARIABLE).bits(),
        result_mask: TELL_ALL,
    };
    let follow = move |result: &BrowseResultItem| {
        let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = Vec::new();
        for one in result.references() {
            let node = &one.node_id;
            let is_property = one.reference_type_id == ReferenceTypeId::HasProperty;
            if node.node_id.namespace == 0 || node.server_index != 0 || is_property || seen.len() > MOST {
                continue;
            }
            seen.push((result.parent_id().clone(), one.clone()));
            next.push(down(node.node_id.clone()));
        }
        next
    };
    let browser = session.browser().max_nodes_per_request(most.browse).handler(follow);
    browser.run_into_result(vec![down(ObjectId::ObjectsFolder.into())]).await.map_err(failed)?;
    let found = std::mem::take(&mut *found.lock().unwrap_or_else(PoisonError::into_inner));
    if found.len() > MOST { Err(too_many()) } else { Ok(found) }
}

struct Found {
    node: NodeId,
    path: String,
    is_variable: bool,
}

/// The path of each node, whatever order the server told them in: the shortest, and of those the first by the alphabet.
fn paths(found: Vec<(NodeId, ReferenceDescription)>) -> Vec<Found> {
    let mut under: HashMap<NodeId, Vec<ReferenceDescription>> = HashMap::new();
    for (parent, one) in found {
        under.entry(parent).or_default().push(one);
    }
    let mut out = Vec::new();
    let mut level = vec![(String::new(), NodeId::from(ObjectId::ObjectsFolder))];
    while !level.is_empty() {
        let mut next = Vec::new();
        for (above, node) in level {
            // What was reached before has gone from here, so a way round in circles ends.
            for one in under.remove(&node).unwrap_or_default() {
                let own = one.browse_name.name.to_string();
                let path = if above.is_empty() {
                    own
                } else if own.starts_with('[') {
                    format!("{above}{own}")
                } else {
                    format!("{above}.{own}")
                };
                next.push(Found { node: one.node_id.node_id, path, is_variable: one.node_class == NodeClass::Variable });
            }
        }
        next.sort_by(|a, b| a.path.cmp(&b.path));
        level = next.iter().filter(|found| under.contains_key(&found.node)).map(|found| (found.path.clone(), found.node.clone())).collect();
        out.extend(next);
    }
    let mut met = HashSet::new();
    out.retain(|found| met.insert(found.node.clone()));
    out
}

/// What a server tells of a variable.
struct Told {
    kind: Option<NodeId>,
    can_write: bool,
    shape: Shape,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    One,
    /// With one row of that many elements.
    Array(u32),
    /// An array of several rows, or one that does not say how long it is.
    Other,
}

impl Told {
    /// The answers to its type, whether it can be written, the sizes and the kind of its array, in this order.
    fn of(answers: &[DataValue]) -> Told {
        let value = |at: usize| answers.get(at).and_then(|answer| answer.value.as_ref());
        let sizes = match value(2) {
            Some(Variant::Array(sizes)) => sizes.values.as_slice(),
            _ => &[],
        };
        let shape = match (value(3), sizes) {
            // It has a rank from 0 on where it is an array, and one below where it is none or can be both.
            (Some(Variant::Int32(rank)), _) if *rank < 0 => Shape::One,
            (Some(Variant::Int32(1)), [Variant::UInt32(length)]) if *length > 0 => Shape::Array(*length),
            (Some(Variant::Int32(_)), _) => Shape::Other,
            (_, []) => Shape::One,
            _ => Shape::Other,
        };
        Told {
            kind: match value(0) {
                Some(Variant::NodeId(node)) => Some((**node).clone()),
                _ => None,
            },
            // Bit 1 is the right to write the value.
            can_write: matches!(value(1), Some(Variant::Byte(level)) if level & 2 != 0),
            shape,
        }
    }
}

/// The variables as they are listed.
#[derive(Default)]
struct Listed {
    variables: Vec<Variable>,
    places: HashMap<String, Place>,
    /// The place in the list of each name, as a PLC compares names.
    met: HashMap<String, usize>,
}

impl Listed {
    /// The variable `name`, at a node and a place in its array.
    fn add(&mut self, name: String, kind: VariableKind, (node, index): (&NodeId, Option<u32>), can_write: bool) {
        if let Some(other) = self.met.get(&name.to_ascii_lowercase()).and_then(|at| self.variables.get_mut(*at)) {
            // Which of the two is meant can't be told.
            self.places.remove(&other.name);
            (other.kind, other.size) = (VariableKind::NotUsable(TWO_OF_ONE_NAME.to_owned()), 0);
            return;
        }
        self.met.insert(name.to_ascii_lowercase(), self.variables.len());
        let size = match kind {
            VariableKind::Usable(kind) => {
                self.places.insert(name.clone(), Place { node: node.clone(), index, kind });
                u32::try_from(kind.size()).unwrap_or(u32::MAX)
            }
            VariableKind::NotUsable(_) => 0,
        };
        self.variables.push(Variable { name, kind, size, constant: false, read_only: !can_write });
    }
}

/// What each of these types is: one of the standard that can be used, which a type of the server's own can be made from, or its name.
async fn types(session: &Session, asked: HashSet<NodeId>, most: usize) -> Result<HashMap<NodeId, VariableKind>, Trouble> {
    let mut known = HashMap::new();
    let mut unknown = Vec::new();
    for first in asked {
        let mut at = first.clone();
        for _ in 0..DEEPEST {
            // The types of the standard are not made from others that can be used.
            if at.namespace == 0 {
                break;
            }
            let up = BrowseDescription {
                node_id: at.clone(),
                browse_direction: BrowseDirection::Inverse,
                reference_type_id: ReferenceTypeId::HasSubtype.into(),
                include_subtypes: false,
                node_class_mask: 0,
                result_mask: TELL_ALL,
            };
            let found = session.browse(&[up], 1, None).await.map_err(failed)?;
            match found.first().and_then(|one| one.references.as_ref()).and_then(|all| all.first()) {
                Some(parent) => at = parent.node_id.node_id.clone(),
                None => break,
            }
        }
        match standard(&at) {
            Some(kind) => drop(known.insert(first, VariableKind::Usable(kind))),
            None => unknown.push(first),
        }
    }
    let asked: Vec<ReadValueId> = unknown.iter().map(|node| attribute(node, AttributeId::BrowseName, None)).collect();
    let told = read_all(session, &asked, most).await?;
    for (node, told) in unknown.into_iter().zip(told) {
        let name = match told.value {
            Some(Variant::QualifiedName(name)) => name.name.to_string(),
            _ => node.to_string(),
        };
        known.insert(node, VariableKind::NotUsable(name));
    }
    Ok(known)
}

/// The types of the standard that are numbers of a fixed size or on and off, by their numbers there.
fn standard(node: &NodeId) -> Option<ValueType> {
    let Identifier::Numeric(number) = node.identifier else { return None };
    Some(match number {
        _ if node.namespace != 0 => return None,
        1 => ValueType::Bool,
        2 => ValueType::Sint,
        3 => ValueType::Usint,
        4 => ValueType::Int,
        5 => ValueType::Uint,
        6 => ValueType::Dint,
        7 => ValueType::Udint,
        8 => ValueType::Lint,
        9 => ValueType::Ulint,
        10 => ValueType::Real,
        11 => ValueType::Lreal,
        _ => return None,
    })
}
