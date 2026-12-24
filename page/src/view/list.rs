//! The worktrees: identity, status, recency, then size as a bar. Length is size, colour the recommendation.

use rune::{Color, Cursor, El, GrowthSpec, KeyEvent, Tx, col, el, memo, row, spacer, text};

use super::Screen;
use crate::format::{age, bytes, plural};
use crate::model::location;
use crate::page::{LIST, Page, row_key};
use crate::report::{State, Worktree};
use crate::theme::{Theme, button, dot, icon, line, paths, sans};

const ROW_HEIGHT: f32 = 58.0;
const GAP: f32 = 20.0;
const STATUS_WIDTH: f32 = 136.0;
const AGE_WIDTH: f32 = 112.0;
const SIZE_WIDTH: f32 = 72.0;
const BAR_GAP: f32 = 12.0;
/// Row bars use the meter's cells at a smaller grain.
const CELL: f32 = 6.0;
const PITCH: f32 = 8.0;

/// The first screen of bars grows in, one row after another.
const INTRO_ROWS: usize = 14;
const INTRO_DELAY_MS: f64 = 140.0;
const INTRO_STAGGER_MS: f64 = 40.0;
const INTRO_GROW_MS: f64 = 520.0;

/// The width of the column with the bar and the size.
fn storage_width(screen: Screen) -> f32 {
    if screen.compact {
        return 112.0;
    }
    let identity = 160.0;
    let free = screen.pane - 2.0 * (screen.margin + 12.0) - identity - STATUS_WIDTH - AGE_WIDTH - 3.0 * GAP;
    free.clamp(144.0, 256.0)
}

pub fn header(s: &Page, theme: Theme, screen: Screen) -> El {
    let heading = |label: &str, width: f32| line(label, sans(11.5, 520.0), theme.soft).w(width).a11y_hidden();
    let order = if s.descending { "largest" } else { "smallest" };
    let sort = button("sort", format!("Sort by generated storage, {order} first"))
        .h(24.0)
        .gap(4.0)
        .radius(4.0)
        .on_press(|s: &mut Page, tx: &mut Tx| s.list_by(tx, |s| s.descending = !s.descending))
        .child(text("Generated").font(sans(11.5, 560.0)).color(theme.muted))
        .child(icon(if s.descending { paths::DOWN } else { paths::UP }, 12.0, theme.muted));
    let count = if s.report.is_some() { plural(s.visible.len(), "worktree") } else { "Worktrees".to_owned() };
    let mut columns = row()
        .items_center()
        .gap(GAP)
        .px(12.0)
        .pb(4.0)
        .child(line(count, sans(11.5, 520.0), theme.soft).key("count").role("status").grow(1.0));
    if !screen.compact {
        columns = columns.child(heading("Status", STATUS_WIDTH)).child(heading("Last commit", AGE_WIDTH));
    }
    col()
        .key("list-header")
        .px(screen.margin)
        .child(columns.child(row().w(storage_width(screen)).child(spacer()).child(sort)))
        .child(el().w_full().h(1.0).fill(theme.line))
}

/// A single tab stop: the list keeps focus while the arrow keys move the selection, and names the selected
/// row to screen readers. Only the rows near the viewport exist.
pub fn view(s: &Page, theme: Theme, screen: Screen) -> El {
    let selected = s.selected_index().map(row_key).unwrap_or_default();
    col()
        .key(LIST)
        .role("listbox")
        .label("Worktrees")
        .w_full()
        .px(screen.margin - 12.0)
        .pt(5.5)
        .pb(32.0)
        .focusable(true)
        .no_focus_ring()
        .active_descendant(selected)
        .on_key(|s: &mut Page, event: &KeyEvent, tx: &mut Tx| s.select_with_key(&event.key, tx))
        .growth(GrowthSpec::default())
        .virtual_rows(
            s.visible.len(),
            ROW_HEIGHT,
            |s: &Page, row| row_key(s.visible[row]).into(),
            move |s: &Page, row| worktree(s, row, theme, screen),
        )
}

fn worktree(s: &Page, position: usize, theme: Theme, screen: Screen) -> El {
    let index = s.visible[position];
    let worktree = &s.worktrees()[index];
    let selected = s.selected_index() == Some(index);
    let width = storage_width(screen);
    let track = if screen.compact { width } else { width - SIZE_WIDTH - BAR_GAP };
    let cells = bar_cells(s, worktree, position, track);
    let version = (s.generation, selected, theme.dark, theme.ink == theme.line, width.to_bits(), screen.compact, cells);
    memo(row_key(index), version, || {
        let recent = worktree.activity.state == State::Recent;
        let ink = if recent { theme.muted } else { theme.ink };
        let mut content = row()
            .role("option")
            .focus_selected(selected)
            .cursor(Cursor::Pointer)
            .help(worktree.path.clone())
            .w_full()
            .h(ROW_HEIGHT)
            .px(24.0)
            .gap(if screen.compact { 12.0 } else { GAP })
            .items_center()
            .radius(9.5)
            .focus_ring_for(LIST, 2.0, -2.0, if selected { theme.accent } else { Color::TRANSPARENT })
            .on_press({
                let path = worktree.path.clone();
                move |s: &mut Page, tx: &mut Tx| {
                    s.select(&path, tx);
                    tx.focus(LIST, false);
                }
            })
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(line(&worktree.branch, sans(14.5, 560.0).tracking(-0.14), ink))
                    .child(line(location(worktree, &s.ambiguous), sans(12.0, 400.0), theme.muted)),
            );
        content = if selected { content.fill(theme.selected) } else { content.hover_fill(theme.hover) };
        let size = text(bytes(worktree.generated_allocated_bytes)).font(sans(14.0, 560.0)).color(ink);
        let bar = row()
            .gap(PITCH - CELL)
            .children((0..cells).map(|_| el().size(CELL, CELL).fill(theme.state(worktree.activity.state))));
        if screen.compact {
            return content.child(col().w(width).gap(5.0).items_end().child(size).child(bar));
        }
        let status = row()
            .items_center()
            .gap(7.0)
            .w(STATUS_WIDTH)
            .child(dot(theme.state(worktree.activity.state)))
            .child(line(worktree.activity.state.label(), sans(13.0, 400.0), theme.muted));
        let now = s.report.as_ref().map_or(0, |report| report.scanned_at);
        content
            .child(status)
            .child(line(age(worktree.last_commit_at, now), sans(13.0, 400.0), theme.muted).w(AGE_WIDTH))
            .child(
                row()
                    .w(width)
                    .gap(BAR_GAP)
                    .items_center()
                    .child(bar.w(track))
                    .child(row().w(SIZE_WIDTH).justify_end().child(size)),
            )
    })
}

/// Bars share one scale across the whole report, so filtering never rescales them.
fn bar_cells(s: &Page, worktree: &Worktree, position: usize, track: f32) -> usize {
    if worktree.generated_allocated_bytes == 0 {
        return 0;
    }
    let largest = s.worktrees().iter().map(|worktree| worktree.generated_allocated_bytes).max().unwrap_or(1);
    let fraction = worktree.generated_allocated_bytes as f32 / largest as f32;
    let most = ((track + PITCH - CELL) / PITCH) as usize;
    let cells = ((fraction * track / PITCH).ceil() as usize).clamp(1, most.max(1));
    match s.meter.intro() {
        Some(elapsed) if position < INTRO_ROWS => {
            let grown = (elapsed - INTRO_DELAY_MS - position as f64 * INTRO_STAGGER_MS) / INTRO_GROW_MS;
            (cells as f64 * grown.clamp(0.0, 1.0)).ceil() as usize
        }
        _ => cells,
    }
}
