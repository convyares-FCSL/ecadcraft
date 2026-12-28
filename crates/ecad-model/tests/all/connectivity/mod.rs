pub(crate) mod contracts;
pub(crate) mod kept_nets;

use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar, parse};
use ecad_model::naming::prefix::SymbolId;
use ecad_model::objects::devices::{PositionLabel, StripItem, TerminalBlock, TerminalStrip, TerminalTypeRef};
use ecad_model::{DefinitionId, LibraryId, StripItemId};

/// The jumper bar `text` writes (`1-4, 7`, `1.2-3.2`, `2.1-2.3`), its positions put on `strip`'s list of items first
/// (position n is item n; one that is no number, `1/2`, has an id made of its letters).
pub(crate) fn bar(strip: &mut TerminalStrip, text: &str) -> JumperBar {
    let ty = TerminalTypeRef(SymbolId { library: LibraryId(1), definition: DefinitionId(1) });
    let mut ends = Vec::new();
    for item in &parse(text).unwrap().0 {
        let (from, to) = (item.ends()[0], *item.ends().last().unwrap());
        let n = |l: &PositionLabel| l.as_str().parse::<u128>().unwrap_or_else(|_| l.as_str().bytes().fold(1, |n, b| (n << 8) | u128::from(b)));
        for p in n(&from.position)..=n(&to.position) {
            if !strip.items.iter().any(|i| i.id == StripItemId(p)) {
                strip.items.push(StripItem::block(
                    StripItemId(p),
                    TerminalBlock::new(
                        if from.position == to.position { from.position.clone() } else { PositionLabel::new(&p.to_string()).unwrap() },
                        ty,
                    ),
                ));
                strip.items.sort_by_key(|i| i.id);
            }
            for level in from.level()..=to.level() {
                let end = BarEnd { item: StripItemId(p), level: level.try_into().unwrap(), clamp: from.clamp() };
                if !ends.contains(&end) {
                    ends.push(end);
                }
            }
        }
    }
    JumperBar::of(ends)
}
