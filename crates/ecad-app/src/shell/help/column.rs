//! The column at the left of Help: the pages of the topic and the headings of the page, or what the search finds.

use ecad_model::objects::checks::{CheckGroup, CheckKind};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{radius, space, ui_type};
use eframe::egui::{self, text::LayoutJob};

use super::text::lower;
use super::{GUIDES, Page, holding};
use crate::shell::bar;

const ROW_H: f32 = 26.0;

/// A row of the column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Line {
    /// A caption over the rows under it.
    Head(&'static str),
    Page(Page),
    Group(CheckGroup),
    /// A heading of the page shown, by its block.
    Heading(usize),
}

/// What the search finds, kept until something else is typed.
#[derive(Default)]
pub(super) struct Listed {
    find: String,
    language: &'static str,
    lines: Vec<Line>,
}

/// Whether guide `i` holds `find` in its title, in either language.
fn titled(i: usize, find: &str) -> bool {
    GUIDES.get(i).is_some_and(|g| lower(crate::text::label(g.title)).contains(find) || lower(g.title).contains(find))
}

/// What is found for `find` (small letters), the nearest first: the guides with it in their title, those with it in their
/// text, then the checks by their groups.
pub(super) fn found(find: &str, has_opc_ua: bool) -> Vec<Line> {
    let guides = || (0..GUIDES.len()).filter(|i| GUIDES.get(*i).is_some_and(|g| g.group.is_none() && g.is_here(has_opc_ua)));
    let tells = |i: &usize| !titled(*i, find) && holding(Page::Guide(*i).blocks(), find).next().is_some();
    let mut out: Vec<Line> = guides().filter(|i| titled(*i, find)).chain(guides().filter(tells)).map(|i| Line::Page(Page::Guide(i))).collect();
    let said = |k: CheckKind| {
        let named = k.name().contains(find) || lower(k.words()).contains(find) || lower(&crate::checks::kind_words(k)).contains(find);
        named || holding(Page::Check(k).blocks(), find).next().is_some()
    };
    let mut checks = Vec::new();
    for g in CheckGroup::ALL {
        let named = lower(g.label()).contains(find) || lower(crate::text::label(g.label())).contains(find);
        let kinds: Vec<Line> = CheckKind::ALL.iter().copied().filter(|k| k.group() == g && said(*k)).map(|k| Line::Page(Page::Check(k))).collect();
        if named || !kinds.is_empty() {
            checks.push(Line::Group(g));
            checks.extend(kinds);
        }
    }
    if !checks.is_empty() {
        out.push(Line::Head(tr!("cables.list.checks")));
        out.append(&mut checks);
    }
    out
}

/// The rows beside `page`: the pages of its topic, then its headings, those of the third level only under the section
/// being read. Beside a check stand the checks of its group.
fn beside(page: Page, section: Option<usize>, has_opc_ua: bool) -> Vec<Line> {
    let Some(topic) = page.topic() else { return Vec::new() };
    let mut out = vec![Line::Head(topic.name())];
    out.extend(topic.pages(has_opc_ua).map(Line::Page));
    if let Page::Check(kind) = page {
        out.push(Line::Head(crate::text::label(kind.group().label())));
        out.extend(CheckKind::ALL.iter().copied().filter(|k| k.group() == kind.group()).map(|k| Line::Page(Page::Check(k))));
        return out;
    }
    let blocks = page.blocks();
    let depth = |i: usize| blocks.get(i).and_then(super::text::Block::heading);
    // The second heading that what is read stands under.
    let read = section.and_then(|at| (0..=at).rev().find(|i| depth(*i) == Some(2)));
    let mut under = None;
    let mut headings = Vec::new();
    for i in 0..blocks.len() {
        match depth(i) {
            Some(2) => {
                under = Some(i);
                headings.push(Line::Heading(i));
            }
            Some(3) if under == read => headings.push(Line::Heading(i)),
            _ => {}
        }
    }
    if !headings.is_empty() {
        out.push(Line::Head(tr!("inspector.page.on_this_page")));
        out.append(&mut headings);
    }
    out
}

/// Draw the column. `section`: the heading being read, by its block. `goes`: the page was just opened, so its row is brought
/// into view. Returns the row clicked.
pub(super) fn show(
    ui: &mut egui::Ui, listed: &mut Listed, page: Page, section: Option<usize>, find: &str, goes: bool, has_opc_ua: bool,
) -> Option<Line> {
    let own;
    let lines = if find.is_empty() {
        own = beside(page, section, has_opc_ua);
        &own
    } else {
        if listed.find != find || listed.language != crate::text::current() {
            *listed = Listed { find: find.to_string(), language: crate::text::current(), lines: found(find, has_opc_ua) };
        }
        &listed.lines
    };
    let jump = lines.iter().position(|l| *l == Line::Page(page)).filter(|_| goes);
    ui.add_space(space::M);
    if lines.is_empty() {
        let ink = ecad_widgets::color(ecad_widgets::SHELL.text_3);
        ui.label(egui::RichText::new(tr!("shell.help.nothing_has_that")).font(bar::font(ui, ui_type::SMALL)).color(ink));
    }
    let mut picked = None;
    // What is found scrolls apart from the contents of a page.
    let id = egui::Id::unique(("ecad.help.list.scroll", find.is_empty().then(|| page.title())));
    ecad_widgets::paging::list(ui, id, lines.len(), ROW_H, jump, |ui, row| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(line) = lines.get(row)
            && show_line(ui, *line, page, section)
        {
            picked = Some(*line);
        }
    });
    picked
}

/// One row. Returns whether it was clicked.
fn show_line(ui: &mut egui::Ui, line: Line, page: Page, section: Option<usize>) -> bool {
    let (s, col) = (ecad_widgets::SHELL, ecad_widgets::color);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    let (words, id, lead) = match line {
        Line::Head(name) => {
            let g = ecad_widgets::table::cells::fitted(ui, name, ui_type::CAPTION, col(s.text_3), r.width());
            ui.painter().galley(egui::pos2(r.left(), r.bottom() - g.size().y - space::XS), g, col(s.text_3));
            return false;
        }
        Line::Page(p) => match p {
            Page::Start => (p.title(), "ecad.help.page.start".to_string(), space::M),
            Page::Guide(i) => (p.title(), format!("ecad.help.guide.{}", GUIDES.get(i).map_or("", |g| g.file)), space::M),
            Page::Checks => (p.title(), "ecad.help.page.checks".to_string(), space::M),
            Page::Check(k) => (p.title(), format!("ecad.help.check.{}", k.name()), space::L),
        },
        Line::Group(g) => (crate::text::label(g.label()).to_string(), format!("ecad.help.checks.{}", g.label()), space::M),
        Line::Heading(i) => {
            let Some(b) = page.blocks().get(i) else { return false };
            let lead = if b.heading() == Some(2) { space::M } else { space::XXL };
            (b.plain.clone(), format!("ecad.help.contents.{}", super::links::slug(&b.plain)), lead)
        }
    };
    // A page is picked; the section being read only stands out from the others.
    let on = line == Line::Page(page);
    let read = matches!(line, Line::Heading(i) if section == Some(i));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on || read, &words));
    ecad_widgets::prim::author_id(&resp, &id);
    if on {
        ecad_widgets::prim::picked(ui.painter(), r, radius::ROW);
    } else if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::ROW), col(s.hover));
    }
    // Words longer than the column is wide are cut, with the whole in the tip.
    let ink = col(if read {
        s.accent_text
    } else if on {
        s.text
    } else {
        s.text_2
    });
    let mut job = LayoutJob::simple_singleline(words.clone(), bar::font(ui, ui_type::BODY), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - lead - space::S).max(0.0));
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    ui.painter().galley(egui::pos2(r.left() + lead, r.center().y - galley.size().y / 2.0), galley, ink);
    let resp = if cut { resp.on_hover_text(words) } else { resp };
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_lists_guides_by_title_then_by_text_then_the_checks() {
        let found = found("cable", false);
        let rank = |l: &Line| match l {
            Line::Page(Page::Guide(i)) if titled(*i, "cable") => 0,
            Line::Page(Page::Guide(_)) => 1,
            _ => 2,
        };
        let ranks: Vec<_> = found.iter().map(rank).collect();
        assert!(ranks.is_sorted(), "{found:?}");
        assert!([0, 1, 2].iter().all(|r| ranks.contains(r)), "{found:?}");
    }

    /// Whatever the search lists has the word in its text, its title or its check's name: a click finds something to go to.
    #[test]
    fn what_a_search_lists_holds_the_word() {
        for line in found("ferrule", false) {
            if let Line::Page(page) = line {
                let there = holding(page.blocks(), "ferrule").next().is_some();
                assert!(there || matches!(page, Page::Guide(i) if titled(i, "ferrule")) || matches!(page, Page::Check(_)), "{page:?}");
            }
        }
    }

    /// The headings under a section are listed while it is read, and no others.
    #[test]
    fn the_contents_open_the_section_being_read() {
        let page = Page::Guide(super::super::guide_at("devices"));
        let deep = |section| {
            let third = |l: &Line| matches!(l, Line::Heading(i) if page.blocks()[*i].heading() == Some(3));
            beside(page, section, false).iter().filter(|l| third(l)).count()
        };
        let all: Vec<usize> = (0..page.blocks().len()).filter(|i| page.blocks()[*i].heading() == Some(3)).collect();
        assert_eq!(deep(None), 0);
        let some = deep(all.first().copied());
        assert!(some > 0 && some < all.len(), "{some} of {}", all.len());
    }
}
