//! The confirmation dialog: exactly which folders move, and where they go.

use rune::{Color, El, ScrollSpec, Shadow, Transition, col, el, hairline, row, text};

use super::inspector::primary;
use crate::format::bytes;
use crate::model::folder_label;
use crate::page::{Confirming, MOVE_BUTTON, Page};
use crate::theme::{Theme, button, icon, line, mono, paths, prose, sans};

pub fn view(confirming: &Confirming, theme: Theme) -> El {
    let target = &confirming.target;
    let folders = confirming.directories.iter().map(|directory| {
        col().role("listitem").w_full().child(hairline(theme.line)).child(
            row()
                .w_full()
                .justify_between()
                .gap(11.0)
                .py(8.0)
                .child(prose(folder_label(&target.path, &directory.path), mono(13.0), theme.ink).w_fit().shrink())
                .child(text(bytes(directory.allocated_bytes)).font(sans(13.0, 400.0)).color(theme.muted)),
        )
    });
    let cancel = button("cancel", "Cancel")
        .h(44.0)
        .radius(9.5)
        .fill(theme.field)
        .hover_fill(theme.line_strong)
        .flex_basis(0.0)
        .grow(1.0)
        .on_press(|s: &mut Page| s.cancel())
        .child(text("Cancel").font(sans(14.0, 540.0)).color(theme.ink));
    let confirm = primary("confirm-move", format!("Move {} to Trash", bytes(confirming.bytes)), theme)
        .flex_basis(0.0)
        .grow(1.6)
        .default_button()
        .autofocus()
        .on_press(|s: &mut Page| s.move_confirmed());
    let shadow = |y: f32, blur: f32, spread: f32, color: u32| Shadow {
        x: 0.0,
        y,
        blur,
        spread,
        color: Color::srgba(color),
        inset: false,
    };
    let (edge, drop) = if theme.dark { (0xffff_ff14, 0x0000_00b3) } else { (0x0000_000f, 0x0000_004d) };
    let dialog = col()
        .key("confirm")
        .role("dialog")
        .labelled_by("confirm-title")
        .described_by("confirm-detail")
        .w(416.0)
        .max_w_full()
        .padding(24.0)
        .radius(14.5)
        .fill(theme.surface)
        .box_shadow(shadow(0.0, 0.0, 1.0, edge))
        .box_shadow(shadow(24.0, 64.0, -12.0, drop))
        .modal(true, |s: &mut Page| s.cancel())
        .on_escape(|s: &mut Page, _| s.cancel())
        .focus_return(MOVE_BUTTON)
        .transition(Transition::scale(0.97).combined(Transition::opacity()))
        .child(el().size(40.0, 40.0).radius(20.0).center().fill(theme.accent_soft).child(icon(
            paths::TRASH,
            19.0,
            theme.accent,
        )))
        .child(
            line("Move generated folders to Trash?", sans(17.5, 600.0).tracking(-0.35), theme.ink)
                .key("confirm-title")
                .role("heading")
                .level(2)
                .mt(16.0),
        )
        .child(
            prose(
                format!(
                    "From {}. They go to ~/.Trash/Worktree Diet, so you can put them back if you need to.",
                    target.branch
                ),
                sans(13.5, 400.0),
                theme.muted,
            )
            .key("confirm-detail")
            .mt(6.5),
        )
        .child(
            col()
                .key("confirm-folders")
                .role("list")
                .label("Folders to move")
                .w_full()
                .mt(17.5)
                .max_h(192.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .children(folders),
        )
        .child(row().w_full().gap(8.0).mt(20.0).child(cancel).child(confirm));
    el().key("scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .px(16.0)
        .center()
        .fill(theme.scrim)
        .transition(Transition::opacity())
        .child(dialog)
}
