//! `ready check <package>`: the analysis of one published package, with a
//! summary row per migration and its findings. It does not download anything;
//! the caller passes the report.

use super::findings::problems;
use super::{
    EVIDENCE_CHECK, EVIDENCE_VERBOSE, detail, evidence, explain_tip, finding_line, header, out_for, package_name,
    summary_row_start,
};
use crate::model::{Finding, Migration, PackageReport, Status};
use crate::render::TextOptions;
use crate::render::clean;
use crate::render::facts::{fixed_by_upgrade, label, newer};
use crate::render::style::{DIM, GREEN, status_style};
use std::iter;

/// Renders the analysis of one package (`ready check`).
pub fn render_package(p: &PackageReport, opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    header(&mut o, crate::TOOL_VERSION, crate::RULES_VERSION);
    o.nl();
    o.spaces(1);
    package_name(&mut o, p);
    o.nl();
    o.spaces(1);
    if p.native_platforms.is_empty() {
        o.put(DIM, "Pure Dart: no native code");
    } else {
        let platforms = p.native_platforms.join(", ");
        o.prose(DIM, &format!("Native code: {platforms}"), 1);
    }
    o.nl();

    o.section("Summary", None);
    for m in Migration::ALL {
        let s = p.status(m);
        let g = o.t.glyph(s);
        summary_row_start(&mut o, g, status_style(s), label(m));
        let word = if s == Status::NotApplicable { "not concerned" } else { s.label() };
        o.put(status_style(s), word);
        if fixed_by_upgrade(p, m) {
            let v = newer(p).map(|l| clean(&l.version, o.t.ascii).into_owned()).unwrap_or_default();
            let sep = o.t.sep();
            o.line_cut(GREEN, &format!("{sep}{} {v} fixes it", o.t.arrow()));
        }
        o.nl();
    }

    if !p.findings.is_empty() {
        o.section("Findings", None);
        let mut sorted: Vec<&Finding> = p.findings.iter().collect();
        sorted.sort_by_key(|f| std::cmp::Reverse(f.status));
        let max = if opts.verbose { EVIDENCE_VERBOSE } else { EVIDENCE_CHECK };
        for f in &sorted {
            finding_line(&mut o, f, 2);
            if f.status > Status::Ready || opts.verbose {
                let indent = 2 + o.t.glyph_width() + 1;
                detail(&mut o, &f.detail, indent);
                evidence(&mut o, f, indent, max);
            }
        }
        if let Some(f) = sorted.first().filter(|f| f.status >= Status::Warning) {
            o.nl();
            explain_tip(&mut o, &f.rule);
        }
    }
    problems(&mut o, iter::once(p));
    o.finish()
}
