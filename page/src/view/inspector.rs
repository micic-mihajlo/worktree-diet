//! The selected worktree: what it is, how much it would give back, and exactly what moves.

use std::cmp::Reverse;

use rune::{El, ScrollSpec, Span, col, el, hairline, rich, row, text};

use super::Screen;
use crate::format::{Scale, age, bytes};
use crate::model::{folder_label, location, verdict};
use crate::page::{MOVE_BUTTON, Page};
use crate::report::{Directory, GitStatus, Report, Worktree};
use crate::theme::{Theme, button, dot, line, mono, pixel, prose, sans};

pub fn view(s: &Page, theme: Theme, screen: Screen) -> El {
    let pane = col().key("inspector").role("complementary").label("Selected worktree").fill(theme.panel);
    let (Some(worktree), Some(report)) = (s.selected(), &s.report) else {
        return pane.child(
            el().w_full().h(180.0).px(32.0).center().child(
                prose("Select a worktree to see what would move to Trash.", sans(13.5, 400.0), theme.muted)
                    .max_w(240.0)
                    .align(rune::Align::Center),
            ),
        );
    };
    let margin = if screen.compact { 16.0 } else { 28.0 };
    let content = col()
        .key("inspector-content")
        .w_full()
        .px(margin)
        .pt(if screen.compact { 24.0 } else { 34.0 })
        .pb(24.0)
        .child(summary(s, worktree, report, theme))
        .child(folders(worktree, theme).mt(32.0))
        .child(details(s, worktree, report, theme).mt(32.0));
    // Side by side, the folders scroll and the action stays in reach.
    let content = if screen.side_by_side {
        content.grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false })
    } else {
        content
    };
    pane.child(content).child(hairline(theme.line)).child(action(worktree, theme).px(margin).pt(16.0).pb(20.0))
}

fn summary(s: &Page, worktree: &Worktree, report: &Report, theme: Theme) -> El {
    let size = Scale::of(worktree.generated_allocated_bytes);
    let number = row()
        .items_baseline()
        .gap(5.0)
        .mt(24.0)
        .child(text(size.trimmed(worktree.generated_allocated_bytes)).font(pixel(56.0).tracking(-1.1)).color(theme.ink))
        .child(text(size.unit).font(pixel(23.5)).color(theme.soft));
    col()
        .w_full()
        .child(row().items_center().gap(7.0).child(dot(theme.state(worktree.activity.state))).child(line(
            worktree.activity.state.label(),
            sans(13.0, 520.0),
            theme.ink,
        )))
        .child(
            prose(&worktree.branch, sans(21.5, 600.0).lh(25.0).tracking(-0.65), theme.ink)
                .key("branch")
                .role("heading")
                .level(2)
                .mt(9.5),
        )
        .child(prose(location(worktree, &s.ambiguous), sans(13.5, 400.0), theme.muted).mt(1.5))
        .child(number)
        .child(
            prose(verdict(worktree, report.scanned_at), sans(13.5, 400.0).lh(20.5), theme.muted)
                .key("verdict")
                .mt(10.0),
        )
}

fn heading(label: &str, theme: Theme) -> El {
    line(label, sans(12.0, 560.0), theme.muted).role("heading").level(3).mb(8.0)
}

fn folders(worktree: &Worktree, theme: Theme) -> El {
    let section = col().key("folders").w_full().child(heading("Moves to Trash", theme));
    let mut directories: Vec<&Directory> = worktree.generated_directories.iter().collect();
    directories.sort_by_key(|directory| Reverse(directory.allocated_bytes));
    let Some(largest) = directories.first().map(|directory| directory.allocated_bytes.max(1)) else {
        return section.child(line("No generated folders found.", sans(13.0, 400.0), theme.muted));
    };
    let compare = directories.len() > 1;
    section.child(col().role("list").label("Folders").w_full().children(directories.into_iter().map(|directory| {
        let entry = col().role("listitem").w_full().child(hairline(theme.line_strong)).child(
            row()
                .w_full()
                .items_baseline()
                .gap(9.5)
                .pt(10.5)
                .pb(if compare { 8.0 } else { 11.0 })
                .child(prose(folder_label(&worktree.path, &directory.path), mono(13.0), theme.ink).w_fit().shrink())
                .child(text(directory.category.label()).font(sans(12.0, 400.0)).color(theme.soft).grow(1.0))
                .child(text(bytes(directory.allocated_bytes)).font(sans(13.5, 560.0)).color(theme.ink)),
        );
        if !compare {
            return entry;
        }
        let share = (directory.allocated_bytes as f32 / largest as f32).max(0.01);
        entry.child(el().w_frac(share).h(4.0).radius(2.0).fill(theme.soft.alpha(0.6)).mb(11.0))
    })))
}

fn details(s: &Page, worktree: &Worktree, report: &Report, theme: Theme) -> El {
    let value = |content: &str| prose(content, sans(13.0, 400.0), theme.ink);
    let commit = match worktree.last_commit_at {
        None => value("Unavailable"),
        Some(time) => {
            let ago = age(Some(time), report.scanned_at);
            let content = format!("{ago} · {}", s.host.date(time));
            let span = Span::new(ago.len(), content.len()).color(theme.soft);
            rich(content, vec![span]).font(sans(13.0, 400.0)).color(theme.ink).w_full().wrap()
        }
    };
    let (light, status) = match worktree.status {
        GitStatus::Clean => (theme.green, "Clean"),
        GitStatus::Dirty => (theme.amber, "Uncommitted changes"),
        GitStatus::Unknown => (theme.soft, "Unknown"),
    };
    let tree =
        row().items_center().gap(6.5).child(dot(light).radius(4.0)).child(line(status, sans(13.0, 400.0), theme.ink));
    let detail = |label: &str, value: El| {
        col().w_full().child(hairline(theme.line_strong)).child(
            row()
                .w_full()
                .gap(16.0)
                .py(9.0)
                .child(line(label, sans(13.0, 400.0), theme.muted).w(104.0))
                .child(el().grow(1.0).min_w(0.0).child(value)),
        )
    };
    col()
        .key("details")
        .w_full()
        .child(heading("Details", theme))
        .child(detail("Last commit", commit))
        .child(detail("Working tree", tree))
        .child(detail("Logical size", value(&bytes(worktree.generated_bytes))))
        .child(detail("Path", prose(&worktree.path, mono(12.0), theme.ink).selectable(true)))
}

fn action(worktree: &Worktree, theme: Theme) -> El {
    let movable = !worktree.generated_directories.is_empty();
    let label = if movable {
        format!("Move {} to Trash", bytes(worktree.generated_allocated_bytes))
    } else {
        "Nothing to move".to_owned()
    };
    let mut move_button = primary(MOVE_BUTTON, label, theme).w_full().disabled(!movable);
    move_button = if movable { move_button.on_press(|s: &mut Page| s.confirm()) } else { move_button.opacity(0.45) };
    col().w_full().gap(9.5).child(move_button).child(
        prose("Source, branches and history stay put. Restore anytime from Trash.", sans(12.0, 400.0), theme.muted)
            .align(rune::Align::Center),
    )
}

pub fn primary(key: &str, label: String, theme: Theme) -> El {
    button(key, label.clone())
        .h(44.0)
        .px(16.0)
        .radius(9.5)
        .fill(theme.accent)
        .hover_fill(theme.accent_strong)
        .press_scale(0.99)
        .child(text(label).font(sans(14.0, 580.0)).color(rune::Color::WHITE))
}
