//! The one number this tool exists to produce, and the pixel meter under it.

use rune::{El, Span, col, el, rich, row, text};

use super::Screen;
use crate::format::{bytes, plural};
use crate::page::Page;
use crate::theme::{Theme, dot, line, pixel, sans};

const CELL: f32 = 10.0;
const GAP: f32 = 3.0;
const PITCH: f32 = CELL + GAP;
const ROWS: usize = 3;

pub fn view(s: &Page, theme: Theme, screen: Screen) -> El {
    let columns = ((screen.pane - 2.0 * screen.margin + GAP) / PITCH).max(0.0) as usize;
    let headline = col().gap(6.0).child(line("Ready to reclaim", sans(13.0, 560.0), theme.muted)).child(number(
        s,
        theme,
        if screen.compact { 68.0 } else { 100.0 },
    ));
    let detail = detail(s, theme);
    let head = if screen.compact {
        col().gap(12.0).child(headline).child(detail.w_full())
    } else {
        row().items_end().justify_between().gap(40.0).child(headline).child(detail.w(352.0).mb(6.0))
    };
    col()
        .key("hero")
        .w_full()
        .px(screen.margin)
        .pt(if screen.compact { 24.0 } else { 34.0 })
        .pb(if screen.compact { 20.0 } else { 26.0 })
        .child(head.w_full().mb(26.0))
        .child(meter(s, theme, columns))
        .child(legend(s, theme, columns))
}

/// The number, over an invisible copy of the widest text it counts through, so the unit after it stays put.
fn number(s: &Page, theme: Theme, size: f32) -> El {
    let style = pixel(size).lh(size * 0.85).tracking(size * -0.03);
    let unit_style = pixel(size * 0.42);
    let number = row().key("ready").role("status").items_baseline().gap(6.0);
    let Some(ready) = s.meter.ready() else {
        return number.label("Measuring").child(text("—").font(style).color(theme.ink));
    };
    let value = text(ready.value).font(style).color(theme.ink);
    let value = match ready.widest {
        Some(widest) => el().child(text(widest).font(style).opacity(0.0)).child(value.absolute(0.0, 0.0)),
        None => value,
    };
    number
        .label(format!("{} ready to reclaim", bytes(s.totals.bytes[0])))
        .child(value)
        .child(text(ready.unit).font(unit_style).color(theme.soft))
}

fn detail(s: &Page, theme: Theme) -> El {
    let Some(report) = &s.report else {
        return line("Scanning your worktrees…", sans(14.5, 400.0), theme.muted);
    };
    let generated = bytes(report.generated_allocated_bytes);
    let worktrees = plural(report.worktrees.len(), "worktree");
    let (content, bold) = match s.totals.count[0] {
        0 => (format!("Nothing looks abandoned yet — {generated} generated across {worktrees}."), 0..0),
        count => {
            let (lead, idle) = ("sitting in ", plural(count, "worktree"));
            let that_look = if count == 1 { "that looks" } else { "that look" };
            (
                format!(
                    "{lead}{idle} {that_look} abandoned, out of {generated} of generated files across {worktrees}."
                ),
                lead.len()..lead.len() + idle.len(),
            )
        }
    };
    rich(content, vec![Span::new(bold.start, bold.end).weight(580.0).color(theme.ink)])
        .key("hero-detail")
        .font(sans(14.5, 400.0).lh(22.0))
        .color(theme.muted)
        .wrap()
}

fn meter(s: &Page, theme: Theme, columns: usize) -> El {
    let cells = s.meter.columns(columns).into_iter().map(|layer| {
        let color = theme.layer(layer);
        col().gap(GAP).children((0..ROWS).map(|_| el().size(CELL, CELL).fill(color)))
    });
    row().key("meter").role("image").label(s.meter.describe()).gap(GAP).h(ROWS as f32 * PITCH - GAP).children(cells)
}

/// Each entry is at least as wide as its segment, so one that fits sits under its segment and one that
/// doesn't pushes the rest along, wrapping if needed. The last stays flush right, even on a line of its own.
fn legend(s: &Page, theme: Theme, columns: usize) -> El {
    let entries = s.meter.legend(columns);
    let last = entries.len().saturating_sub(1);
    let labels = entries.into_iter().enumerate().map(|(index, entry)| {
        let label = row()
            .items_center()
            .gap(6.5)
            .child(dot(theme.layer(Some(entry.layer))))
            .child(text(bytes(entry.bytes)).font(sans(13.0, 560.0)).color(theme.ink))
            .child(text(entry.layer.word()).font(sans(13.0, 400.0)).color(theme.muted))
            .opacity(if entry.shown { 1.0 } else { 0.0 });
        let segment = entry.cells as f32 * PITCH;
        if index == last && index > 0 {
            row().grow(1.0).justify_end().child(label.min_w(segment - GAP))
        } else {
            label.min_w(segment).pr(14.5)
        }
    });
    row()
        .key("legend")
        .a11y_hidden()
        .flex_wrap()
        .gaps(5.5, 0.0)
        .w(columns as f32 * PITCH - GAP)
        .min_h(19.0)
        .mt(10.5)
        .children(labels)
}
