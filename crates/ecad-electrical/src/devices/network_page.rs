//! The network page: each network of the project with its devices as boxes, and the cables between their ports.
//!
//! # Semantics
//! - A device is on a network by its network connections; one device is one box on it, with every port it has there.
//! - A cable joins two ports when each of its ends names one ([`ecad_model::objects::network::CablePort`]). Nothing is worked
//!   out from names or addresses: two devices with no cable between them are not joined.
//! - The devices that cables join are one part of the network. Its [`Shape`] is read from the cables: a line, a ring, a star,
//!   else a tree, or a mesh where a tree has a cable too many.
//! - A line goes along rows, back the other way on the next; a ring is two rows; anything else is laid out from the device
//!   with most cables, each device right of the one it hangs from, whose box is as high as all it feeds.
//! - A cable that is not drawn as a line (a second way between two devices, one to another network, one with an end that names
//!   no port there) is a line of text under the network, so every cable is on the page once for each network it is on.
//!
//! Drawing the sheets is ecad-engine's (`devices::network_page`). Excludes: the checks ([`crate::devices::network`]).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use ecad_model::objects::network::{CablePort, ConnectedBy, port_key};
use ecad_model::{CableId, DeviceId, Document, PageId};

use crate::cables::Side;
use crate::checks::Sentence;
use crate::defaults::{number, pages};
use crate::language::{Language, Prints};

/// Said when no device has a network connection and no cable joins two ports.
pub const NO_NETWORKS: &str = "No network connections.";

/// How far under a row's top its cables run, mm.
pub const LINK_AT: f64 = 19.0;
/// A network's heading, a line of text under it and the gap to the next, mm.
pub const HEAD: f64 = 8.0;
pub const NOTE: f64 = 5.0;
pub const NETWORK_GAP: f64 = 6.0;

/// A device's box, and the room between two boxes and between two rows, mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    pub box_width: f64,
    pub box_height: f64,
    pub box_gap: f64,
    pub row_gap: f64,
}

impl Sizes {
    /// As `doc` has them set.
    pub fn of(doc: &Document) -> Sizes {
        let mm = |e| number(doc, e);
        Sizes {
            box_width: mm(&pages::NETWORK_BOX_WIDTH),
            box_height: mm(&pages::NETWORK_BOX_HEIGHT),
            box_gap: mm(&pages::NETWORK_BOX_GAP),
            row_gap: mm(&pages::NETWORK_ROW_GAP),
        }
    }

    /// From one row's top to the next.
    fn row(&self) -> f64 {
        self.box_height + self.row_gap
    }

    /// Where the boxes of column `col` begin.
    fn left(&self, col: usize) -> f64 {
        col as f64 * (self.box_width + self.box_gap)
    }
}

/// How the cables join the devices of one part of a network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shape {
    Line,
    Ring,
    Star,
    Tree,
    Mesh,
}

impl Shape {
    pub fn words(self) -> &'static str {
        match self {
            Shape::Line => "line",
            Shape::Ring => "ring",
            Shape::Star => "star",
            Shape::Tree => "tree",
            Shape::Mesh => "mesh",
        }
    }
}

/// A device on a network.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub device: DeviceId,
    pub tag: String,
    pub what: Sentence,
    /// The address and how it is connected, of each of its connections there that says either.
    pub connections: Vec<(String, Option<ConnectedBy>)>,
    pub ports: Vec<String>,
}

impl Node {
    /// `192.168.0.10 · RJ45`: what is not said is left out.
    pub fn connected(&self, lang: Language) -> String {
        let one = |(address, by): &(String, Option<ConnectedBy>)| {
            let by = by.map(|b| lang.say(b.label()).to_string());
            std::iter::once(address.clone()).chain(by).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
        };
        self.connections.iter().map(one).collect::<Vec<_>>().join(", ")
    }
}

/// A cable that joins two ports, or has one end at one.
#[derive(Debug, Clone, PartialEq)]
pub struct Joined {
    pub cable: CableId,
    pub tag: String,
    /// Its type and its length, as far as they are said.
    pub what: String,
    /// The device and the port at each end.
    pub ends: [Option<(DeviceId, String)>; 2],
}

/// One network: its devices by address, and the cables with an end on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    /// Its type and name; empty for the cables whose ports are on no network.
    pub name: String,
    pub nodes: Vec<Node>,
    pub cables: Vec<Joined>,
    /// The cables between two of its devices: the cable and the devices, by their places.
    links: Vec<(usize, usize, usize)>,
}

/// The networks of the project, by type and name, then the connections with no network said yet, and last the cables whose
/// ports are on none.
pub fn networks(doc: &Document) -> Vec<Network> {
    let mut out: Vec<Network> = Vec::new();
    let mut place = None;
    let mut node_of: BTreeMap<(usize, DeviceId), usize> = BTreeMap::new();
    let mut on: BTreeMap<(DeviceId, String), (usize, usize)> = BTreeMap::new();
    for (d, i) in doc.network_connections() {
        let Some(x) = super::network::connections(doc, d).get(i) else { continue };
        let at = x.place();
        let network = (at.network, at.name);
        if place.as_ref() != Some(&network) {
            out.push(Network { name: x.network_words(), nodes: Vec::new(), cables: Vec::new(), links: Vec::new() });
            place = Some(network);
        }
        let n = out.len() - 1;
        let Some(net) = out.last_mut() else { continue };
        let k = *node_of.entry((n, d)).or_insert_with(|| {
            // As a person typed it, else the name of its symbol; nothing where it has neither.
            let typed = doc.devices().get(&d).and_then(|x| x.description.as_ref()).map(|t| Sentence::subject(t.to_string()));
            let what = typed.or_else(|| crate::devices::tags::symbol_words(doc, d)).unwrap_or_else(|| Sentence::subject(String::new()));
            net.nodes.push(Node { device: d, tag: crate::devices::tags::tag_words(doc, d), what, connections: Vec::new(), ports: Vec::new() });
            net.nodes.len() - 1
        });
        if let Some(node) = net.nodes.get_mut(k) {
            let address = super::network::address_words(x);
            if !address.is_empty() || x.connected_by.is_some() {
                node.connections.push((address, x.connected_by));
            }
            node.ports.extend(x.ports.iter().map(ToString::to_string));
        }
        for p in &x.ports {
            on.entry((d, port_key(p))).or_insert((n, k));
        }
    }
    let mut none = Network { name: String::new(), nodes: Vec::new(), cables: Vec::new(), links: Vec::new() };
    // By tag, so that the branches of a star stand in the order of their cables.
    let mut cables: Vec<(String, CableId)> = doc.cables_at_ports().into_iter().map(|k| (crate::cables::cable_title(doc, k), k)).collect();
    cables.sort_by_cached_key(|(tag, k)| (crate::locations::natural_key(tag), *k));
    for (tag, k) in cables {
        let Some(cable) = doc.cables().get(&k) else { continue };
        let ports = [&cable.ends.from.port, &cable.ends.to.port];
        let at = ports.map(|p| p.as_ref().and_then(|p| on.get(&(p.device, p.key())).copied()));
        let joined = Joined {
            cable: k,
            tag,
            what: [
                crate::styles::cable::of(doc, k).map(|t| ecad_model::registry::styles::name(doc, &crate::styles::cable::CATALOGUE, &t)),
                cable.length.map(|l| format!("{l} m")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" \u{b7} "),
            ends: ports.map(|p| p.as_ref().filter(|p| doc.devices().contains_key(&p.device)).map(|p: &CablePort| (p.device, p.port.to_string()))),
        };
        let mut nets: Vec<usize> = at.iter().flatten().map(|(n, _)| *n).collect();
        nets.dedup();
        if nets.is_empty() {
            none.cables.push(joined.clone());
        }
        for n in nets {
            let Some(net) = out.get_mut(n) else { continue };
            net.cables.push(joined.clone());
            if let [Some((a, x)), Some((b, y))] = at
                && a == b
                && x != y
            {
                net.links.push((net.cables.len() - 1, x, y));
            }
        }
    }
    if !none.cables.is_empty() {
        out.push(none);
    }
    out
}

/// A part of a network: the devices that cables join, and how.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    nodes: Vec<usize>,
    shape: Option<Shape>,
}

impl Network {
    /// Its devices as the cables join them; a device with no cable is a part by itself, with no shape.
    fn parts(&self) -> Vec<Part> {
        let near = self.near();
        let mut seen = vec![false; self.nodes.len()];
        let mut out = Vec::new();
        for first in 0..self.nodes.len() {
            if std::mem::replace(&mut seen[first], true) {
                continue;
            }
            let mut nodes = vec![first];
            let mut at = 0;
            while let Some(n) = nodes.get(at).copied() {
                at += 1;
                for (_, b) in &near[n] {
                    if !std::mem::replace(&mut seen[*b], true) {
                        nodes.push(*b);
                    }
                }
            }
            let ways: usize = nodes.iter().map(|n| near[*n].len()).sum::<usize>() / 2;
            let most = nodes.iter().map(|n| near[*n].len()).max().unwrap_or(0);
            let shape = match nodes.len() {
                1 => None,
                n if ways >= n => Some(if most == 2 && ways == n && n > 2 { Shape::Ring } else { Shape::Mesh }),
                _ if most <= 2 => Some(Shape::Line),
                n if most == n - 1 => Some(Shape::Star),
                _ => Some(Shape::Tree),
            };
            nodes.sort_unstable();
            out.push(Part { nodes, shape });
        }
        out
    }

    /// The links of every device ([`Network::at`]), read once.
    fn near(&self) -> Vec<Vec<(usize, usize)>> {
        let mut out = vec![Vec::new(); self.nodes.len()];
        for (i, (_, a, b)) in self.links.iter().enumerate() {
            out[*a].push((i, *b));
            out[*b].push((i, *a));
        }
        out
    }

    /// The shapes of its parts, each once.
    pub fn shapes(&self) -> Vec<Shape> {
        self.parts().into_iter().filter_map(|p| p.shape).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// `PROFINET Line 1 · ring · 5 devices · 5 cables`.
    fn heading(&self, lang: Language) -> String {
        let count = |n: usize, one: &'static str, many: &'static str| lang.said(&Sentence::new(if n == 1 { one } else { many }).with("n", n));
        let name = if self.name.is_empty() { lang.say("No network").to_string() } else { self.name.clone() };
        let mut parts = vec![name];
        parts.extend(self.shapes().into_iter().map(|s| lang.say(s.words()).to_string()));
        if !self.nodes.is_empty() {
            parts.push(count(self.nodes.len(), "{n} device", "{n} devices"));
        }
        if !self.cables.is_empty() {
            parts.push(count(self.cables.len(), "{n} cable", "{n} cables"));
        }
        parts.join(" \u{b7} ")
    }
}

// ---------------------------------------------------------------- where everything stands

/// A device's place in the rows of a block: the columns and the rows its box covers.
#[derive(Debug, Clone, Copy)]
struct Cell {
    node: usize,
    cols: (usize, usize),
    rows: (usize, usize),
}

/// A cable drawn as a line: along row `row` from column `col` to the next, or down from row `row` to the next.
#[derive(Debug, Clone, Copy)]
struct Way {
    link: usize,
    row: usize,
    col: usize,
    down: bool,
    /// The device at its left or upper end.
    first: usize,
}

/// Rows of boxes drawn together.
#[derive(Debug, Default)]
struct Block {
    rows: usize,
    cells: Vec<Cell>,
    ways: Vec<Way>,
}

/// The devices of a line or a ring in order, with the link to the next of each (of a ring, the last one's too).
fn in_order(near: &[Vec<(usize, usize)>], first: usize) -> Vec<(usize, Option<usize>)> {
    let mut out: Vec<(usize, Option<usize>)> = Vec::new();
    let mut used = BTreeSet::new();
    let mut at = first;
    loop {
        let next = near[at].iter().filter(|(i, _)| !used.contains(i)).min_by_key(|(_, b)| *b).copied();
        out.push((at, next.map(|(i, _)| i)));
        let Some((i, b)) = next else { return out };
        used.insert(i);
        if b == first {
            return out;
        }
        at = b;
    }
}

/// `chain` along rows of `per`, back the other way on the next.
fn line_block(chain: &[(usize, Option<usize>)], per: usize) -> Block {
    let mut b = Block { rows: chain.len().div_ceil(per), ..Block::default() };
    let col = |i: usize| if (i / per).is_multiple_of(2) { i % per } else { per - 1 - i % per };
    for (i, (node, link)) in chain.iter().enumerate() {
        let (row, c) = (i / per, col(i));
        b.cells.push(Cell { node: *node, cols: (c, c), rows: (row, row) });
        if let (Some(link), Some((next, _))) = (link, chain.get(i + 1)) {
            let down = (i + 1) / per != row;
            let forward = col(i + 1) >= c;
            b.ways.push(Way { link: *link, row, col: if down { c } else { c.min(col(i + 1)) }, down, first: if forward { *node } else { *next } });
            if down && let Some(w) = b.ways.last_mut() {
                w.first = *node;
            }
        }
    }
    b
}

/// The ring `chain` as two rows; the last box of an odd one is as wide as the two above it.
fn ring_block(chain: &[(usize, Option<usize>)]) -> Block {
    let top = chain.len().div_ceil(2);
    let mut b = Block { rows: 2, ..Block::default() };
    for (i, (node, link)) in chain.iter().enumerate() {
        let Some(link) = *link else { continue };
        if i < top {
            b.cells.push(Cell { node: *node, cols: (i, i), rows: (0, 0) });
            b.ways.push(Way { link, row: 0, col: i, down: i + 1 == top, first: *node });
            continue;
        }
        let col = top - 1 - (i - top);
        let last = i + 1 == chain.len();
        b.cells.push(Cell { node: *node, cols: (if last { 0 } else { col }, col), rows: (1, 1) });
        let (next, _) = chain[(i + 1) % chain.len()];
        b.ways.push(if last {
            Way { link, row: 0, col: 0, down: true, first: next }
        } else {
            Way { link, row: 1, col: col - 1, down: false, first: next }
        });
    }
    b
}

/// The devices hanging from `root`, each right of the one it hangs from; `per` across. What is too far right starts a block of
/// its own, given back with the links that led to it left out.
fn tree_blocks(near: &[Vec<(usize, usize)>], root: usize, per: usize) -> Vec<Block> {
    // Who hangs from whom, nearest first.
    let mut children: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    let mut seen = BTreeSet::from([root]);
    let mut queue = VecDeque::from([root]);
    let mut order = Vec::new();
    while let Some(n) = queue.pop_front() {
        order.push(n);
        for (i, b) in &near[n] {
            if seen.insert(*b) {
                children.entry(n).or_default().push((*i, *b));
                queue.push_back(*b);
            }
        }
    }
    let mut depth: BTreeMap<usize, usize> = BTreeMap::from([(root, 0)]);
    let mut roots = vec![root];
    for n in &order {
        let d = depth[n] + 1;
        for (_, b) in children.get(n).into_iter().flatten() {
            depth.insert(*b, if d == per { 0 } else { d });
            if d == per {
                roots.push(*b);
            }
        }
    }
    let in_block = |b: &usize| depth[b] > 0;
    // How many rows each needs: the leaves under it, counted from the farthest in.
    let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
    for n in order.iter().rev() {
        let under: usize = children.get(n).into_iter().flatten().filter(|(_, b)| in_block(b)).map(|(_, b)| rows[b]).sum();
        rows.insert(*n, under.max(1));
    }
    roots
        .into_iter()
        .map(|r| {
            let mut b = Block { rows: rows[&r], ..Block::default() };
            let mut left = vec![(r, 0usize)];
            while let Some((n, row)) = left.pop() {
                let col = depth[&n];
                b.cells.push(Cell { node: n, cols: (col, col), rows: (row, row + rows[&n] - 1) });
                let mut at = row;
                for (link, c) in children.get(&n).into_iter().flatten().filter(|(_, c)| in_block(c)) {
                    b.ways.push(Way { link: *link, row: at, col, down: false, first: n });
                    left.push((*c, at));
                    at += rows[c];
                }
            }
            b
        })
        .collect()
}

/// A device's box on a sheet: its outline from the sheet's top left, mm down and right.
#[derive(Debug, Clone, PartialEq)]
pub struct Boxed {
    pub node: Node,
    pub at: (f64, f64),
    pub size: (f64, f64),
    /// Its ports no cable is at.
    pub free: Vec<String>,
    /// It began on the sheet before.
    pub continued: bool,
}

/// A cable drawn as a line on a sheet, with the port at each end.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub cable: CableId,
    pub tag: String,
    pub what: String,
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub ports: [String; 2],
}

/// One sheet of the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    /// Each network's heading and the lines of text under it: how far down, the text, and whether it is a heading.
    pub texts: Vec<(f64, String, bool)>,
    pub boxes: Vec<Boxed>,
    pub lines: Vec<Line>,
}

/// The sheets of the network page on an area `width` by `height` mm.
pub fn sheets(doc: &Document, width: f64, height: f64) -> Vec<Sheet> {
    let lang = Language::of(doc);
    let size = Sizes::of(doc);
    let per = (((width + size.box_gap) / (size.box_width + size.box_gap)).floor() as usize).clamp(1, 64);
    let mut out = vec![Sheet::default()];
    let mut y = 0.0;
    // Room for `need` more, on a new sheet when this one has it not.
    let room = |out: &mut Vec<Sheet>, y: &mut f64, need: f64| {
        if *y > 0.0 && *y + need > height + 1e-6 {
            out.push(Sheet::default());
            *y = 0.0;
        }
    };
    for (n, net) in networks(doc).iter().enumerate() {
        if n > 0 && y > 0.0 {
            y += NETWORK_GAP;
        }
        room(&mut out, &mut y, HEAD + if net.nodes.is_empty() { NOTE } else { size.row() });
        text(&mut out, y, net.heading(lang), true);
        y += HEAD;
        let near = net.near();
        let mut drawn: BTreeSet<usize> = BTreeSet::new();
        for block in blocks(net, &near, per) {
            // Each row's sheet and top.
            let mut rows: Vec<(usize, f64)> = Vec::with_capacity(block.rows);
            for _ in 0..block.rows {
                room(&mut out, &mut y, size.box_height);
                rows.push((out.len() - 1, y));
                y += size.row();
            }
            draw_block(net, &near, &block, &rows, &size, &mut out, &mut drawn);
        }
        // Every cable that is no line above.
        let lines: BTreeSet<usize> = drawn.iter().filter_map(|i| net.links.get(*i)).map(|(c, ..)| *c).collect();
        for (_, c) in net.cables.iter().enumerate().filter(|(i, _)| !lines.contains(i)) {
            room(&mut out, &mut y, NOTE);
            text(&mut out, y, note(doc, lang, c), false);
            y += NOTE;
        }
    }
    out
}

fn text(out: &mut [Sheet], y: f64, words: String, heading: bool) {
    if let Some(s) = out.last_mut() {
        s.texts.push((y, words, heading));
    }
}

/// The blocks of `net`'s parts, the devices with no cable side by side at the end.
fn blocks(net: &Network, near: &[Vec<(usize, usize)>], per: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut alone = Vec::new();
    for p in net.parts() {
        let ways = |n: &&usize| near[**n].len();
        let first = p.nodes.first().copied().unwrap_or(0);
        match p.shape {
            None => alone.push((first, None)),
            Some(Shape::Line) => {
                let end = p.nodes.iter().find(|n| ways(n) == 1).copied().unwrap_or(first);
                out.push(line_block(&in_order(near, end), per));
            }
            Some(Shape::Ring) if p.nodes.len().div_ceil(2) <= per => out.push(ring_block(&in_order(near, first))),
            // Too long for two rows: its closing cable is said under it.
            Some(Shape::Ring) => out.push(line_block(&in_order(near, first), per)),
            Some(Shape::Star | Shape::Tree | Shape::Mesh) => {
                let most = p.nodes.iter().map(|n| near[*n].len()).max().unwrap_or(0);
                let root = p.nodes.iter().find(|n| ways(n) == most).copied().unwrap_or(first);
                out.extend(tree_blocks(near, root, per));
            }
        }
    }
    if !alone.is_empty() {
        out.push(line_block(&alone, per));
    }
    out
}

/// Put `block`, whose rows are at `rows`, on its sheets; the links drawn go in `drawn`.
fn draw_block(
    net: &Network, near: &[Vec<(usize, usize)>], block: &Block, rows: &[(usize, f64)], sizes: &Sizes, out: &mut [Sheet], drawn: &mut BTreeSet<usize>,
) {
    let (wide, high) = (sizes.box_width, sizes.box_height);
    let left = |col: usize| sizes.left(col);
    for c in &block.cells {
        let Some(node) = net.nodes.get(c.node) else { continue };
        let used: BTreeSet<String> = near[c.node]
            .iter()
            .filter_map(|(i, _)| net.links.get(*i))
            .filter_map(|(k, ..)| net.cables.get(*k))
            .flat_map(|k| k.ends.iter().flatten().filter(|(d, _)| *d == node.device).map(|(_, p)| p.to_lowercase()))
            .collect();
        let free: Vec<String> = node.ports.iter().filter(|p| !used.contains(&p.to_lowercase())).cloned().collect();
        // A box over several sheets is drawn on each.
        let mut from = c.rows.0;
        while from <= c.rows.1 {
            let Some((sheet, top)) = rows.get(from).copied() else { break };
            let last = (from..=c.rows.1).take_while(|r| rows.get(*r).is_some_and(|x| x.0 == sheet)).last().unwrap_or(from);
            let bottom = rows.get(last).map_or(top, |x| x.1) + high;
            if let Some(s) = out.get_mut(sheet) {
                let size = (left(c.cols.1) + wide - left(c.cols.0), bottom - top);
                s.boxes.push(Boxed { node: node.clone(), at: (left(c.cols.0), top), size, free: free.clone(), continued: from > c.rows.0 });
            }
            from = last + 1;
        }
    }
    for w in &block.ways {
        let (Some((k, ..)), Some((sheet, top))) = (net.links.get(w.link), rows.get(w.row).copied()) else { continue };
        let (Some(cable), Some(first)) = (net.cables.get(*k), net.nodes.get(w.first)) else { continue };
        let (from, to) = if w.down {
            // Down to a row on another sheet is no line.
            let Some((_, below)) = rows.get(w.row + 1).copied().filter(|x| x.0 == sheet) else { continue };
            let x = left(w.col) + wide / 2.0;
            ((x, top + high), (x, below))
        } else {
            ((left(w.col) + wide, top + LINK_AT), (left(w.col + 1), top + LINK_AT))
        };
        let port = |i: usize| cable.ends[i].as_ref().map(|(_, p)| p.clone()).unwrap_or_default();
        let as_drawn = cable.ends[0].as_ref().is_some_and(|(d, _)| *d == first.device);
        let ports = if as_drawn { [port(0), port(1)] } else { [port(1), port(0)] };
        if let Some(s) = out.get_mut(sheet) {
            s.lines.push(Line { cable: cable.cable, tag: cable.tag.clone(), what: cable.what.clone(), from, to, ports });
            drawn.insert(w.link);
        }
    }
}

/// `-W07: -T01 X1 P2 – -T04 X1 P1 · Cat 5e · 12 m`.
fn note(doc: &Document, lang: Language, c: &Joined) -> String {
    let end = |e: &Option<(DeviceId, String)>| match e {
        Some((d, p)) => format!("{} {p}", crate::devices::tags::tag_words(doc, *d)),
        None => lang.say("not joined").to_string(),
    };
    let ends = format!("{}: {} \u{2013} {}", c.tag, end(&c.ends[Side::From.slot()]), end(&c.ends[Side::To.slot()]));
    [ends, c.what.clone()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// Each network as the screen lists it: its name, what its cables make of it, and a line for each cable.
pub fn listed(doc: &Document) -> Vec<(String, Vec<Shape>, Vec<String>)> {
    let lang = Language::of(doc);
    networks(doc).into_iter().map(|n| (n.name.clone(), n.shapes(), n.cables.iter().map(|c| note(doc, lang, c)).collect())).collect()
}

/// How many sheets page `page` prints on.
pub fn sheets_of(doc: &Document, page: PageId) -> usize {
    let (l, b, r, t) = crate::plc::sheets::page_area(doc, page);
    sheets(doc, r - l, t - b).len()
}
