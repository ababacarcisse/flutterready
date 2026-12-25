//! The top of the scan report: the app name, path and project facts, then one
//! summary row per migration and the next step. It does not count anything
//! itself: the rows come from `render::facts`.

use super::{push_sep, summary_row_start};
use crate::model::{Migration, ScanReport, Status};
use crate::render::clean;
use crate::render::facts::{self, label};
use crate::render::layout::{Item, Out};
use crate::render::style::{BOLD, CYAN, DIM, PLAIN, status_style};

/// The app name and version, its path and the project facts line.
pub(super) fn project(o: &mut Out, r: &ScanReport) {
    let pi = &r.project;
    o.nl();
    o.spaces(1);
    o.put_clean(BOLD, &pi.name);
    if !r.app.version.is_empty() {
        o.spaces(1);
        o.put_clean(PLAIN, &r.app.version);
    }
    o.nl();
    if !pi.path.is_empty() {
        o.spaces(1);
        o.prose(DIM, &pi.path, 1);
        o.nl();
    }
    let facts = facts::project_facts(pi);
    if facts.is_empty() {
        return;
    }
    let mut items = Vec::with_capacity(facts.len() * 2);
    for f in facts {
        let f = clean(&f, o.t.ascii).into_owned();
        push_sep(&mut items, o.t, Item::new(f, PLAIN));
    }
    o.spaces(1);
    o.flow(&items, 1);
    o.nl();
}

/// One row per migration, then the first step of the plan.
pub(super) fn summary(o: &mut Out, r: &ScanReport) {
    o.section("Summary", None);
    for m in Migration::ALL {
        let line = facts::summary_line(r, m);
        let g = o.t.glyph(line.status);
        let text_col = summary_row_start(o, g, status_style(line.status), label(m));
        let mut items = Vec::with_capacity(line.parts.len() * 2);
        for (text, s) in &line.parts {
            let style =
                if *s == Status::NotApplicable && line.status > Status::Ready { PLAIN } else { status_style(*s) };
            push_sep(&mut items, o.t, Item::new(clean(text, o.t.ascii), style));
        }
        o.flow(&items, text_col);
        o.nl();
    }
    if let Some(step) = r.plan.first() {
        o.spaces(2);
        o.put(CYAN, o.t.arrow());
        o.pad_to(2 + o.t.glyph_width() + 2, 1);
        o.put(BOLD, "Next step: ");
        let hang = o.col();
        o.prose(PLAIN, &step.title, hang);
        o.nl();
    }
}
