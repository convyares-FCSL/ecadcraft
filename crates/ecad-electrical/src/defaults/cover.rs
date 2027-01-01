//! The cover's blocks and their order: which stand side by side, and what share of their line each has.
//!
//! It is one value of a standard or a project (`front.cover.blocks`), a text: lines apart by `;`, the blocks of a line by `,`, each block its
//! word and its share, `notes 1, wire_colours 1; symbol_legend`. Every block stands in it once, whether the cover shows it or not. The symbol
//! legend has a line to itself, as it is what gives way where the page is full, and has no share.

use std::fmt;

use ecad_model::Word;

ecad_model::word_enum! {
    /// The cover's parts that can be turned off, in the Page tab's order, each by the last word of its default's key.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Block {
        Notes,
        WireColours,
        SymbolLegend,
        Revisions,
        StructureTags,
        CustomerSite,
    }
}

impl Block {
    /// Those with a place in the order of the blocks ([`Order`]): all but the customer and the site, which are under the heading.
    pub const PLACED: [Block; 5] = [Block::Notes, Block::WireColours, Block::SymbolLegend, Block::Revisions, Block::StructureTags];
}

/// The largest share of its line a block can have.
pub const MAX_SHARE: u8 = 9;

/// A block in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub block: Block,
    /// Its part of the line: `2` beside a block of `1` is two thirds.
    pub share: u8,
}

/// The blocks that have a place, line by line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Order {
    lines: Vec<Vec<Placed>>,
}

impl fmt::Display for Order {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, line) in self.lines.iter().enumerate() {
            for (j, p) in line.iter().enumerate() {
                let apart = match (i, j) {
                    (0, 0) => "",
                    (_, 0) => "; ",
                    _ => ", ",
                };
                write!(f, "{apart}{}", p.block.word())?;
                if p.block != Block::SymbolLegend {
                    write!(f, " {}", p.share)?;
                }
            }
        }
        Ok(())
    }
}

impl Order {
    /// Read an order as it is stored; none when a block is missing, unknown or there twice, a share is not 1 to [`MAX_SHARE`], or the
    /// symbol legend shares its line. A block without a number has one share.
    ///
    /// # Example
    /// ```
    /// use ecad_electrical::defaults::cover::Order;
    /// let text = "revisions 2, structure_tags 1; symbol_legend; wire_colours 1, notes 2";
    /// assert_eq!(Order::parse(text).map(|o| o.to_string()).as_deref(), Some(text));
    /// assert_eq!(Order::parse("notes 1; symbol_legend"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Order> {
        let mut lines = Vec::new();
        for line in text.split(';') {
            let blocks: Option<Vec<Placed>> = line.split(',').map(placed).collect();
            lines.push(blocks?);
        }
        let order = Order { lines };
        let whole = Block::PLACED.iter().all(|b| order.blocks().filter(|p| p.block == *b).count() == 1);
        let alone = order.lines.iter().all(|l| l.len() == 1 || l.iter().all(|p| p.block != Block::SymbolLegend));
        (whole && alone).then_some(order)
    }

    /// Its lines, from the top, each from the left.
    pub fn lines(&self) -> &[Vec<Placed>] {
        &self.lines
    }

    /// The blocks in their order.
    pub fn blocks(&self) -> impl Iterator<Item = Placed> {
        self.lines.iter().flatten().copied()
    }

    /// The line `block` is in, and its place there.
    fn place(&self, block: Block) -> Option<(usize, usize)> {
        self.lines.iter().enumerate().find_map(|(i, l)| Some((i, l.iter().position(|p| p.block == block)?)))
    }

    /// This order with `block` one place up, or `down`; none where there is none. Two blocks trade places. The symbol legend trades places
    /// with a whole line, so the blocks of that line stay beside each other.
    pub fn moved(&self, block: Block, down: bool) -> Option<Order> {
        let all: Vec<Block> = self.blocks().map(|p| p.block).collect();
        let at = all.iter().position(|b| *b == block)?;
        let other = *all.get(if down { at + 1 } else { at.checked_sub(1)? })?;
        let ((i, j), (k, m)) = (self.place(block)?, self.place(other)?);
        let mut to = self.clone();
        if block == Block::SymbolLegend || other == Block::SymbolLegend {
            to.lines.swap(i, k);
        } else {
            let (a, b) = (*self.lines.get(i)?.get(j)?, *self.lines.get(k)?.get(m)?);
            *to.lines.get_mut(i)?.get_mut(j)? = b;
            *to.lines.get_mut(k)?.get_mut(m)? = a;
        }
        Some(to)
    }

    /// Whether `block` stands beside the one above it in the list.
    pub fn is_beside(&self, block: Block) -> bool {
        self.place(block).is_some_and(|(_, j)| j > 0)
    }

    /// This order with `block` beside the one above it, or starting a line of its own; none where it can't be, as it is the first or one of
    /// the two is the symbol legend. What stood at its right stays there.
    pub fn beside(&self, block: Block, beside: bool) -> Option<Order> {
        let (i, j) = self.place(block)?;
        let mut to = self.clone();
        match (beside, j) {
            (true, 0) => {
                let above = i.checked_sub(1)?;
                let legend = |l: &Vec<Placed>| l.iter().any(|p| p.block == Block::SymbolLegend);
                if self.lines.get(above).is_none_or(legend) || self.lines.get(i).is_none_or(legend) {
                    return None;
                }
                let line = to.lines.remove(i);
                to.lines.get_mut(above)?.extend(line);
            }
            (false, 1..) => {
                let line = to.lines.get_mut(i)?.split_off(j);
                to.lines.insert(i + 1, line);
            }
            _ => {}
        }
        Some(to)
    }

    /// This order with `block` having `share` of its line; none for a share out of range, and for the symbol legend.
    pub fn shared(&self, block: Block, share: u8) -> Option<Order> {
        if block == Block::SymbolLegend || !(1..=MAX_SHARE).contains(&share) {
            return None;
        }
        let (i, j) = self.place(block)?;
        let mut to = self.clone();
        to.lines.get_mut(i)?.get_mut(j)?.share = share;
        Some(to)
    }

    /// All the shares of the line `block` is in.
    pub fn of_line(&self, block: Block) -> u32 {
        let line = self.place(block).and_then(|(i, _)| self.lines.get(i));
        line.map_or(1, |l| l.iter().map(|p| u32::from(p.share)).sum())
    }
}

/// A block and its share, as written.
fn placed(text: &str) -> Option<Placed> {
    let mut words = text.split_whitespace();
    let word = words.next()?;
    let block = Block::parse(word).filter(|b| Block::PLACED.contains(b))?;
    let share = match words.next() {
        Some(_) if block == Block::SymbolLegend => return None,
        Some(n) => n.parse().ok().filter(|n| (1..=MAX_SHARE).contains(n))?,
        None => 1,
    };
    words.next().is_none().then_some(Placed { block, share })
}

/// How wide the blocks of a line are, which have these `shares` of its `width` with `gap` between two of them. Equal shares are equally wide.
/// A block with more than an even share is wider by a part of the gaps too, so two thirds reach past where the second of three even blocks
/// would end; never so much that the smallest loses more than half of its share.
pub(crate) fn widths(shares: &[u8], width: f64, gap: f64) -> Vec<f64> {
    let n = shares.len().max(1) as f64;
    let room = (width - gap * (n - 1.0)).max(0.0);
    let all = shares.iter().map(|s| f64::from(*s)).sum::<f64>().max(1.0);
    let least = shares.iter().min().map_or(1.0, |s| f64::from(*s)) / all;
    let more = (3.0 * gap).min(n * least * room / 2.0);
    shares.iter().map(|s| f64::from(*s) / all).map(|part| part * room + more * (part - 1.0 / n)).collect()
}
