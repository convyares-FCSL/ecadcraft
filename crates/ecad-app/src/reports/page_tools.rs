//! What the ribbon does on a report page: opens the list the page is made from, and copies or saves its rows.

use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::generated;
use ecad_electrical::releases::release;
use ecad_model::objects::report::{self, Lists};
use ecad_model::{DeviceId, GenKind};
use ecad_text_macros::tr;

use crate::commands::ribbon::{ReportPageRun, TableExport};
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::shell::{LeftTab, ListsView, Tab, Workspace};

impl App {
    /// What the report page shown lists, and the strip of a page of one strip.
    pub(super) fn report_page(&mut self) -> Option<(GenKind, Option<DeviceId>)> {
        let page = self.panel.active?;
        self.read_doc(|doc| generated::kind_of(doc, page).map(|k| (k, generated::strip_of(doc, page)))).flatten()
    }

    /// Whether a report page's button can run now, and why not.
    pub(crate) fn report_page_enabled(&mut self, run: ReportPageRun) -> Result<(), Greyed> {
        let Some((kind, _)) = self.report_page() else { return Err(Greyed::from(tr!("reports.page.open_a_report_page_first"))) };
        match run {
            ReportPageRun::List if kind == GenKind::Cover => Err(Greyed::from(tr!("reports.page.the_cover_has_no_list"))),
            ReportPageRun::Row if kind == GenKind::Cover => Err(Greyed::from(tr!("reports.page.the_cover_has_no_list"))),
            ReportPageRun::Row if self.page_lines.picked().is_none() => Err(Greyed::from(tr!("reports.page.click_a_line_first"))),
            ReportPageRun::Export(_) if !release::page_has_rows(kind) => Err(Greyed::from(tr!("reports.page.no_rows"))),
            ReportPageRun::Properties(_) if kind != GenKind::Report => Err(Greyed::from(tr!("reports.report_choices.why_greyed"))),
            ReportPageRun::List | ReportPageRun::Row | ReportPageRun::Export(_) | ReportPageRun::Properties(_) => Ok(()),
        }
    }

    /// Run a report page's button.
    pub(crate) fn report_page_run(&mut self, run: ReportPageRun) {
        let Some((kind, strip)) = self.report_page() else { return };
        match run {
            ReportPageRun::List => self.show_list_of(kind, strip),
            ReportPageRun::Row => self.show_picked_row(),
            ReportPageRun::Export(to) => self.export_page(to),
            ReportPageRun::Properties(a) => {
                self.open_card(crate::shell::cards::Card::Page);
                self.settings.inspector.folded.set_folded(crate::reports::report_choices::SECTION, false, false);
                self.settings.page_tab.go_to = Some(a);
            }
        }
    }

    /// Open the list a page of `kind` is made from, on `strip` for a page of one strip.
    pub(super) fn show_list_of(&mut self, kind: GenKind, strip: Option<DeviceId>) {
        match kind {
            GenKind::Cover => {}
            GenKind::Contents => {
                if !self.card_is_open(crate::shell::cards::Card::of_left(LeftTab::Pages)) {
                    self.toggle_panel(LeftTab::Pages);
                }
            }
            GenKind::Revisions => {
                self.set_workspace(Workspace::Release);
                self.shell.state.set_tab(Tab::Revisions);
            }
            GenKind::TerminalBlocks => self.show_plan(strip),
            GenKind::PlcNodes | GenKind::IoTest => self.show_list(ListsView::Plc),
            GenKind::Network => {
                self.show_list(ListsView::Plc);
                self.shell.state.set_tab(Tab::Network);
            }
            GenKind::Report => {
                let list = self.list_of_report();
                self.show_list(list);
            }
        }
    }

    /// The list on screen nearest to what the report page shown lists.
    fn list_of_report(&mut self) -> ListsView {
        let page = self.panel.active;
        let lists = self.read_doc(|doc| {
            let id = doc.pages().get(&page?)?.kind.report()?;
            report::report(doc, id).map(|r| match r.lists {
                Lists::Wires(_) | Lists::WireTypes(_) => ListsView::Wires,
                Lists::Cables(_) | Lists::CableTypes(_) => ListsView::Cables,
                Lists::Fuses(_) | Lists::Devices(_) => ListsView::Devices,
                // A page whose list names devices is the parts list's, as on the list's own head.
                Lists::Parts(ref c) if crate::reports::list::names_devices(c) => ListsView::Reports,
                Lists::Parts(_) => ListsView::PurchaseList,
                Lists::ConnectorPins(_) => ListsView::Connectors,
                Lists::Terminals(_) => ListsView::TerminalList,
                Lists::PlcChannels(_) => ListsView::IoList,
            })
        });
        lists.flatten().unwrap_or(ListsView::Wires)
    }

    /// The rows of the report page shown, on the clipboard as CSV or in the Save as Excel dialog.
    fn export_page(&mut self, to: TableExport) {
        let (Some(page), Some(p)) = (self.panel.active, self.project.clone()) else { return };
        let table = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let o = p.derived().reports_with_pages(doc);
            release::page_table(doc, page, o).map(|(name, t)| (name, Language::of(doc).table(t)))
        });
        match table {
            Ok(Ok((name, t))) => match to {
                TableExport::Copy => self.ribbon.copy = Some((ecad_electrical::reports::csv(&t, true), t.rows.len())),
                TableExport::Excel => self.open_excel(t.sheet(&name)),
            },
            Ok(Err(why)) => self.ribbon.said = Some(crate::text::label(why).to_string()),
            Err(e) => self.ribbon.said = Some(e.to_string()),
        }
    }
}
