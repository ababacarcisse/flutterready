//! The migration plan view: numbered steps with their tag, packages and
//! commands, and one row per package in the upgrade step. Used both at the
//! end of `ready scan` and alone by `ready plan`; the steps come from `crate::plan`.

use super::{WORDS_MIN_WIDTH, detail, out_for};
use crate::model::{PackageUpgrade, PlanStep, StepKind};
use crate::render::TextOptions;
use crate::render::clean;
use crate::render::facts::plural;
use crate::render::layout::{Item, Out, truncate, width};
use crate::render::style::{BOLD, CYAN, DIM, GREEN, PLAIN, YELLOW};

fn step_tag(s: &PlanStep) -> &'static str {
    match (s.kind, s.migration) {
        (StepKind::Flutter, _) => "Flutter",
        (StepKind::Upgrade, _) => "Packages",
        (_, Some(m)) => m.short(),
        (_, None) => "Flutter",
    }
}

fn digits(n: usize) -> usize {
    n.checked_ilog10().map_or(1, |d| d as usize + 1)
}

/// Writes every step of a plan.
pub(super) fn plan_steps(o: &mut Out, steps: &[PlanStep]) {
    let num_w = steps.iter().map(|s| digits(s.order)).max().unwrap_or(1);
    let tag_w = steps.iter().map(|s| width(step_tag(s)) + 2).max().unwrap_or(0);
    // Wide: tags in their own column. Narrow: the tag starts the title and
    // the rest of the step hangs under the number, to keep room for text.
    let compact = o.width < WORDS_MIN_WIDTH;
    let text_col = 2 + num_w + 2 + if compact { 0 } else { tag_w + 2 };
    for s in steps {
        let n = s.order.to_string();
        o.spaces(2 + num_w - n.len());
        o.put(BOLD, &n);
        o.spaces(2);
        o.put(if s.blocking { PLAIN } else { DIM }, &format!("[{}]", step_tag(s)));
        if compact {
            o.spaces(1);
        } else {
            o.pad_to(text_col, 2);
        }
        let hang = text_col;
        o.prose(BOLD, &s.title, hang);
        o.nl();
        if !s.upgrades.is_empty() {
            for c in &s.commands {
                o.spaces(hang);
                o.put(DIM, "$ ");
                o.put_clean(CYAN, c);
                o.nl();
            }
            upgrade_rows(o, &s.upgrades, hang);
            detail(o, &s.detail, hang);
            continue;
        }
        if !s.packages.is_empty() {
            o.spaces(hang);
            let n = s.packages.len();
            let items: Vec<Item<'_>> = s
                .packages
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut p = clean(p, o.t.ascii).into_owned();
                    if i + 1 < n {
                        p.push(',');
                    }
                    Item::new(p, YELLOW)
                })
                .collect();
            o.flow(&items, hang);
            o.nl();
        }
        for c in &s.commands {
            o.spaces(hang);
            o.put(DIM, "$ ");
            // Commands are never wrapped or cut, so they can be copied whole.
            o.put_clean(CYAN, c);
            o.nl();
        }
        detail(o, &s.detail, hang);
    }
}

/// One line per package of an upgrade step: name, versions, what it fixes,
/// and the direct dependency a transitive package comes through.
fn upgrade_rows(o: &mut Out, ups: &[PackageUpgrade], hang: usize) {
    let arrow = o.t.arrow();
    let names: Vec<String> = ups.iter().map(|u| clean(&u.package, o.t.ascii).into_owned()).collect();
    let vers: Vec<String> =
        ups.iter().map(|u| format!("{} {arrow} {}", clean(&u.from, o.t.ascii), clean(&u.to, o.t.ascii))).collect();
    let name_w = names.iter().map(|n| width(n)).max().unwrap_or(0);
    let ver_w = vers.iter().map(|v| width(v)).max().unwrap_or(0);
    let detail_col = hang + name_w + 2 + ver_w + 2;
    // Wide: one aligned row per package. Narrow: name and versions on one
    // line, what the upgrade fixes on the next.
    let wide = detail_col + 28 <= o.width;
    let sep = o.t.sep().trim();
    let ell = o.t.ellipsis();
    for ((u, name), ver) in ups.iter().zip(&names).zip(&vers) {
        o.spaces(hang);
        if wide {
            o.put(YELLOW, name);
            o.pad_to(hang + name_w + 2, 2);
            o.put(PLAIN, ver);
            o.pad_to(detail_col, 2);
        } else {
            let room = o.width.saturating_sub(hang + 2 + width(ver)).max(8);
            o.put(YELLOW, &truncate(name, room, ell));
            o.spaces(2);
            o.put(PLAIN, ver);
            o.nl();
            o.spaces(hang + 2);
        }
        let col = o.col();
        let fixes: Vec<&str> = u.fixes.iter().map(|m| m.short()).collect();
        let mut pieces = vec![(format!("fixes {}", fixes.join(", ")), GREEN)];
        if !u.still_open.is_empty() {
            let open: Vec<&str> = u.still_open.iter().map(|m| m.short()).collect();
            pieces.push((format!("{} still open", open.join(", ")), YELLOW));
        }
        if !u.via.is_empty() {
            pieces.push((format!("via {}", u.via.join(", ")), DIM));
        }
        // A piece that does not fit goes on the next line, under the first,
        // without a leading separator.
        for (i, (text, style)) in pieces.iter().enumerate() {
            if i > 0 {
                if o.col() + width(sep) + 2 + width(text) <= o.width {
                    o.spaces(1);
                    o.put(DIM, sep);
                    o.spaces(1);
                } else {
                    o.nl();
                    o.spaces(col);
                }
            }
            o.prose(*style, text, col);
        }
        o.nl();
    }
}

/// Renders the migration plan alone (`ready plan`).
pub fn render_plan(plan: &[PlanStep], opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    let n = plural(plan.len(), "step", "steps");
    o.section("Plan", Some(&n));
    if plan.is_empty() {
        o.spaces(2);
        o.put(GREEN, "Nothing to do: no migration step found.");
        o.nl();
    } else {
        plan_steps(&mut o, plan);
    }
    o.finish()
}
