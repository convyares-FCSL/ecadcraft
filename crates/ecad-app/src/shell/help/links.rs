//! Where a guide's links go, and the headings they go to. A link is written as GitHub reads it: a path from the guide's
//! own file, and `#` with the heading in lower case, its spaces as hyphens.

use super::GUIDES;

/// Where the files of this build are read on GitHub, for what a guide names and Help does not hold.
const FILES: &str = "https://github.com/convyares-FCSL/ecadcraft/blob/dev/";

/// Where a link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    /// A guide, by its place in [`GUIDES`], and the heading in it (empty: its top).
    Guide(usize, String),
    /// An address, for the browser.
    Web(String),
}

/// Where `link` goes, written in the file at `from`.
pub(crate) fn target(from: &str, link: &str) -> Target {
    if link.contains("://") {
        return Target::Web(link.to_string());
    }
    let (file, heading) = link.split_once('#').unwrap_or((link, ""));
    let path = if file.is_empty() { from.to_string() } else { beside(from, file) };
    match GUIDES.iter().position(|g| g.path == path) {
        Some(guide) => Target::Guide(guide, heading.to_string()),
        None if heading.is_empty() => Target::Web(format!("{FILES}{path}")),
        None => Target::Web(format!("{FILES}{path}#{heading}")),
    }
}

/// `file`, a path from the folder of `from`, as a path from the repository's root.
pub(super) fn beside(from: &str, file: &str) -> String {
    let mut path: Vec<&str> = from.split('/').collect();
    path.pop();
    for part in file.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                path.pop();
            }
            _ => path.push(part),
        }
    }
    path.join("/")
}

/// A line's heading: how deep it is (1 to 4) and its words.
pub(super) fn heading(line: &str) -> Option<(usize, &str)> {
    let words = line.trim().trim_start_matches('#');
    let depth = line.trim().len() - words.len();
    (1..=4).contains(&depth).then(|| words.strip_prefix(' ')).flatten().map(|w| (depth, w.trim()))
}

/// The words of a heading as a link names them.
pub(super) fn slug(words: &str) -> String {
    let kept = words.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    kept.flat_map(char::to_lowercase).map(|c| if c == ' ' { '-' } else { c }).collect()
}

/// Which heading of `text`, counted from its first, `named` is; a second heading of the same words is `words-1`.
pub(super) fn heading_at(text: &str, named: &str) -> Option<usize> {
    let mut fenced = false;
    let mut seen: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && let Some((_, words)) = heading(line) {
            let plain = slug(words);
            let before = seen.iter().filter(|s| **s == plain).count();
            if named == plain && before == 0 || before > 0 && named == format!("{plain}-{before}") {
                return Some(seen.len());
            }
            seen.push(plain);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `.md` file under `folder`, from the root.
    fn files(root: &std::path::Path, folder: &str) -> Vec<String> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(root.join(folder)).unwrap().map(Result::unwrap) {
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                out.extend(files(root, &path));
            } else if path.ends_with(".md") {
                out.push(path);
            }
        }
        out
    }

    /// A link that goes nowhere is mended where it is written, or its heading is put back.
    #[test]
    fn every_link_and_picture_of_the_guides_goes_somewhere() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut wrong = Vec::new();
        for path in files(&root, "docs/user") {
            let text = std::fs::read_to_string(root.join(&path)).unwrap();
            let shown = GUIDES.iter().any(|g| g.path == path);
            if !shown && !path.starts_with("docs/user/whats-new/") {
                wrong.push(format!("{path}: not in Help's list"));
            }
            for (picture, link) in super::super::text::links(&text) {
                let found = if picture {
                    root.join(beside(&path, &link)).is_file() && super::super::pictures::is_kept(&link)
                } else {
                    match target(&path, &link) {
                        Target::Guide(guide, heading) => heading.is_empty() || heading_at(GUIDES[guide].text, &heading).is_some(),
                        Target::Web(address) => match address.strip_prefix(FILES) {
                            None => ecad_model::naming::web::WebAddress::new(&address).is_ok(),
                            Some(file) => {
                                let (file, heading) = file.split_once('#').unwrap_or((file, ""));
                                let there = std::fs::read_to_string(root.join(file));
                                there.is_ok_and(|t| heading.is_empty() || heading_at(&t, heading).is_some())
                            }
                        },
                    }
                };
                if !found {
                    wrong.push(format!("{path}: {link}"));
                }
            }
        }
        assert!(wrong.is_empty(), "links that go nowhere: {wrong:#?}");
    }

    /// The guides that still show typed commands. A guide comes off the list when its commands stand in `scripts.md`; none
    /// goes on it.
    const TYPED: &[&str] = &[
        "panels",
        "pages",
        "references",
        "locations",
        "properties",
        "styles",
        "images",
        "background-drawing",
        "library",
        "connectors",
        "plc",
        "panel-layout",
        "panel-3d",
        "checks",
        "circuits",
        "simulation",
        "power",
        "checks/nets",
        "checks/devices",
        "checks/panel",
        "publish",
        "reports",
        "labels",
        "releases",
        "projects",
        "history",
    ];

    /// The first typed command in a guide: a JSON object in code, or a command's name by itself.
    fn typed_command(text: &str) -> Option<String> {
        let names: std::collections::BTreeSet<_> = ecad_engine::commands::typed_commands().into_iter().map(|c| c.id).collect();
        let mut fenced = false;
        for line in text.lines() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            // Between backticks is code, and so is every line of a fenced block.
            let code: Vec<&str> = if fenced { vec![line] } else { line.split('`').skip(1).step_by(2).collect() };
            for c in code {
                let json = c.contains("{\"") || c.contains("{}") || c.contains("\": ");
                if json || names.contains(c.trim()) {
                    return Some(c.to_string());
                }
            }
        }
        None
    }

    /// The guides are for who draws: what is typed has a guide of its own, `scripts.md`.
    #[test]
    fn only_the_guide_for_scripts_shows_typed_commands() {
        let shown: Vec<(&str, Option<String>)> = GUIDES.iter().filter(|g| g.file != "scripts").map(|g| (g.file, typed_command(g.text))).collect();
        let wrong: Vec<_> = shown.iter().filter(|(file, typed)| typed.is_some() && !TYPED.contains(file)).collect();
        assert!(wrong.is_empty(), "move these to docs/user/scripts.md: {wrong:#?}");
        let done: Vec<_> = TYPED.iter().filter(|t| shown.iter().any(|(file, typed)| file == *t && typed.is_none())).collect();
        assert!(done.is_empty(), "take these off the list: {done:?}");
    }

    #[test]
    fn a_heading_is_named_as_github_names_it() {
        assert_eq!(slug("Depth: does the door shut?"), "depth-does-the-door-shut");
        assert_eq!(slug("A motor's figures"), "a-motors-figures");
        let text = "# Top\n## Same\n```\n# not one\n```\n## Same\n";
        assert_eq!([heading_at(text, "same"), heading_at(text, "same-1"), heading_at(text, "not-one")], [Some(1), Some(2), None]);
    }
}
