//! The list of what the program holds from others, as a release build writes it beside the program (`licences.txt`; `cargo
//! xtask release` makes it). Each thing has its licence and its texts; a text that several have is kept once.

/// The line over the list, and what starts the line over each text.
const LIST_HEAD: &str = "===== LIST =====";
const TEXT_HEAD: &str = "===== TEXT ";

/// One thing from another author.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Thing {
    pub(super) name: String,
    pub(super) licence: String,
    /// Where it is from.
    pub(super) from: String,
    /// The places of its texts.
    texts: Vec<usize>,
}

/// What is in the file.
#[derive(Debug)]
pub(super) struct Licences {
    pub(super) things: Vec<Thing>,
    texts: Vec<String>,
}

impl Licences {
    /// Reads `file`; `None` when a part of it is missing.
    pub(super) fn read(file: &str) -> Option<Self> {
        let mut lines = file.lines();
        lines.find(|l| *l == LIST_HEAD)?;
        let mut things = Vec::new();
        let mut texts: Vec<Vec<&str>> = Vec::new();
        for line in lines {
            if line.starts_with(TEXT_HEAD) {
                texts.push(Vec::new());
            } else if let Some(text) = texts.last_mut() {
                text.push(line);
            } else if !line.is_empty() {
                things.push(thing(line)?);
            }
        }
        let texts: Vec<String> = texts.iter().map(|lines| lines.join("\n").trim_end().to_string()).collect();
        let whole = !things.is_empty() && things.iter().flat_map(|t| &t.texts).all(|n| *n < texts.len());
        whole.then_some(Self { things, texts })
    }

    /// The texts of `thing`.
    pub(super) fn texts(&self, thing: &Thing) -> impl Iterator<Item = &str> {
        thing.texts.iter().filter_map(|n| self.texts.get(*n)).map(String::as_str)
    }
}

/// A line of the list: the name, the licence, the numbers of the texts from 1, where it is from.
fn thing(line: &str) -> Option<Thing> {
    let parts: Vec<&str> = line.split(" | ").collect();
    let [name, licence, texts, from] = parts[..] else { return None };
    let texts: Option<Vec<usize>> = texts.split_whitespace().map(|n| n.parse::<usize>().ok()?.checked_sub(1)).collect();
    Some(Thing { name: name.into(), licence: licence.into(), from: from.into(), texts: texts.filter(|t| !t.is_empty())? })
}
