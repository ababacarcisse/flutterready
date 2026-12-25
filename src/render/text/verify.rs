//! `ready verify-build`: the tail of the build log, a verdict line and the
//! rules that match known errors. It does not run the build (see `crate::verify`).

use super::out_for;
use crate::model::Status;
use crate::render::TextOptions;
use crate::render::clean;
use crate::render::style::{BOLD, CYAN, DIM, RED, status_style};
use crate::verify::VerifyResult;

/// Renders a `ready verify-build` result: the build tail dimmed, then a verdict.
pub fn render_verify(r: &VerifyResult, opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    for l in &r.tail {
        let l = clean(l, o.t.ascii);
        o.put(DIM, l.trim_end());
        o.nl();
    }
    if !r.tail.is_empty() {
        o.nl();
    }
    let (status, verdict) = if r.success {
        (Status::Ready, "BUILD OK")
    } else if r.timed_out {
        (Status::Warning, "TIMED OUT")
    } else {
        (Status::Blocker, "BUILD FAILED")
    };
    let style = status_style(status).bold();
    o.spaces(1);
    o.put(style, &format!("{} {verdict}", o.t.glyph(status)));
    o.spaces(2);
    o.put_clean(CYAN, &r.command);
    let sep = o.t.sep();
    let mut tail = format!("{sep}{} s", r.duration_secs);
    if let (false, Some(code)) = (r.success, r.exit_code) {
        tail.push_str(&format!("{sep}exit code {code}"));
    }
    o.line_cut(DIM, &tail);
    o.nl();

    if !r.diagnoses.is_empty() {
        o.section("Matched rules", None);
        for d in &r.diagnoses {
            o.spaces(2);
            o.put(RED, o.t.glyph(Status::Blocker));
            o.spaces(1);
            o.put_clean(BOLD, &d.rule);
            o.spaces(2);
            o.line_cut(DIM, d.line.trim());
            o.nl();
            o.spaces(4);
            o.put(DIM, "$ ");
            o.put_clean(CYAN, &format!("ready explain {}", d.rule));
            o.nl();
        }
    } else if !r.success {
        o.spaces(1);
        o.prose(DIM, "No known error matched: read the end of the log above.", 1);
        o.nl();
    }
    o.finish()
}
