//! The page: a title bar over two panes, the worktrees and the selected one.

mod confirm;
mod hero;
mod inspector;
mod list;

use rune::{
    Align, AppSpec, Color, Cx, El, LoopSpec, ScrollSpec, Shadow, Tx, col, el, hairline, row, spacer, text, text_input,
};

use crate::format::{base_name, plural};
use crate::model::STATES;
use crate::page::{Page, Tone};
use crate::theme::{Theme, button, dot, icon, line, mono, paths, pixel, prose, sans};

const INSPECTOR_WIDTH: f32 = 400.0;

/// How the page fits the window: side by side, stacked, or stacked and tight.
#[derive(Clone, Copy)]
pub struct Screen {
    pub side_by_side: bool,
    pub compact: bool,
    /// The width of the pane with the worktrees.
    pub pane: f32,
    /// Space left and right of the content.
    pub margin: f32,
}

impl Screen {
    fn new(window: f32) -> Self {
        let side_by_side = window > 1080.0;
        let compact = window <= 720.0;
        Self {
            side_by_side,
            compact,
            pane: if side_by_side { window - INSPECTOR_WIDTH } else { window },
            margin: if compact { 16.0 } else { 32.0 },
        }
    }
}

pub fn spec() -> AppSpec<Page> {
    AppSpec {
        families: ("Geist", "Geist Mono"),
        poll: Some(Page::poll),
        ..AppSpec::without_init("Worktree Diet", (1440.0, 900.0), view)
    }
}

pub fn view(s: &Page, cx: &mut Cx<Page>) -> El {
    let theme = Theme::new(cx.system_dark(), cx.system_increased_contrast());
    cx.foreground(theme.ink);
    cx.focus_ring(2.0, 2.0, theme.accent);
    cx.web_focus();
    cx.press_on_return();
    let screen = Screen::new(cx.window_size().0);

    let panes = if screen.side_by_side {
        row()
            .child(overview(s, theme, screen).w(screen.pane).h_full().scroll(ScrollSpec { stick_bottom: false }))
            .child(el().w(1.0).h_full().fill(theme.line))
            .child(inspector::view(s, theme, screen).w(INSPECTOR_WIDTH - 1.0).h_full())
    } else {
        col()
            .scroll(ScrollSpec { stick_bottom: false })
            .child(overview(s, theme, screen).w_full())
            .child(col().w_full().child(hairline(theme.line)).child(inspector::view(s, theme, screen).w_full()))
    };
    let mut page = col()
        .key("page")
        .w_full()
        .h_full()
        .fill(theme.surface)
        .child(title_bar(s, theme, screen))
        .child(hairline(theme.line))
        .child(panes.key("panes").w_full().grow(1.0).min_h(0.0));
    if let Some(confirming) = &s.confirming {
        page = page.child(confirm::view(confirming, theme));
    }
    page
}

fn title_bar(s: &Page, theme: Theme, screen: Screen) -> El {
    let stripe = |width: f32| el().size(width, 2.0).radius(1.0).fill(Color::WHITE);
    let mark = col().size(24.0, 24.0).radius(6.5).px(5.0).gap(2.5).justify_center().items_start().fill(theme.accent);
    let brand = row()
        .items_center()
        .gap(10.0)
        .child(mark.child(stripe(14.0)).child(stripe(9.5)).child(stripe(5.5)))
        .child(text("Worktree Diet").font(pixel(15.0)).color(theme.ink).role("heading").level(1));

    let mut meta = row().items_center().gap(14.0).min_w(0.0).shrink();
    if !screen.compact {
        let roots = s.report.as_ref().map_or(&[][..], |report| &report.roots);
        let place = match roots {
            [] => "Awaiting scan".to_owned(),
            [root] => root.clone(),
            many => format!("{} locations", many.len()),
        };
        meta = meta
            .child(
                row()
                    .key("roots")
                    .items_center()
                    .gap(6.0)
                    .min_w(0.0)
                    .shrink()
                    .help(roots.join("\n"))
                    .child(icon(paths::FOLDER, 15.0, theme.muted))
                    .child(line(place, mono(11.5), theme.muted)),
            )
            .child(text(s.status.clone()).key("status").role("status").font(sans(12.0, 400.0)).color(theme.muted));
    }
    let mut arrow = icon(paths::RESCAN, 16.0, theme.muted);
    if s.busy() {
        arrow = arrow.looping(LoopSpec::rotation(0.7));
    }
    let rescan = button("rescan", "Rescan")
        .help("Rescan")
        .size(32.0, 32.0)
        .radius(7.0)
        .hover_fill(theme.hover)
        .on_press(|s: &mut Page, tx: &mut Tx| s.rescan(tx))
        .child(arrow);
    row()
        .key("title-bar")
        .role("banner")
        .w_full()
        .h(52.0)
        .pl(if screen.compact { 16.0 } else { 24.0 })
        .pr(16.0)
        .gap(16.0)
        .items_center()
        .justify_between()
        .child(brand)
        .child(meta.child(rescan))
}

fn overview(s: &Page, theme: Theme, screen: Screen) -> El {
    let mut pane = col()
        .key("overview")
        .role("main")
        .label("Worktrees")
        .child(hero::view(s, theme, screen))
        .child(controls(s, theme, screen));
    if let Some(notice) = &s.notice {
        let (fill, ink) = match notice.tone {
            Tone::Success => (theme.green_soft, theme.green),
            Tone::Warning => (theme.amber_soft, theme.amber_ink),
        };
        pane = pane.child(banner("notice", &notice.message, fill, ink, screen).role("status"));
    }
    if let Some(message) = &s.error {
        pane = pane.child(banner("error", message, theme.red_soft, theme.red, screen).role("alert"));
    }
    pane = pane.child(list::header(s, theme, screen));
    pane = match &s.report {
        None if s.error.is_none() => pane.child(
            row()
                .key("loading")
                .h(128.0)
                .w_full()
                .center()
                .gap(9.0)
                .child(icon("M10 2a8 8 0 0 1 8 8", 18.0, theme.accent).looping(LoopSpec::rotation(0.7)))
                .child(line("Measuring generated folders…", sans(13.5, 400.0), theme.muted)),
        ),
        Some(_) if !s.visible.is_empty() => pane.child(list::view(s, theme, screen)),
        report => pane.child(el().key("empty").h(128.0).w_full().center().child(line(
            if report.is_some() { "No worktrees match this view." } else { "No scan to show yet." },
            sans(13.5, 400.0),
            theme.muted,
        ))),
    };
    let notes = s.report.as_ref().map_or(&[][..], |report| &report.warnings);
    if notes.is_empty() {
        return pane;
    }
    let mut card = col()
        .key("scan-notes")
        .role("region")
        .label("Scan notes")
        .mx(screen.margin)
        .mb(32.0)
        .px(16.0)
        .py(14.0)
        .gap(6.0)
        .radius(9.5)
        .fill(theme.panel)
        .child(text("Scan notes").font(sans(13.0, 700.0)).color(theme.ink).role("heading").level(2));
    for note in notes {
        card = card.child(prose(format!("{}: {}", note.path, note.message), sans(12.5, 400.0), theme.muted));
    }
    pane.child(card)
}

fn banner(key: &str, message: &str, fill: Color, ink: Color, screen: Screen) -> El {
    el().key(key).mx(screen.margin).mb(12.0).px(13.0).py(9.5).radius(8.0).fill(fill).child(prose(
        message,
        sans(13.0, 400.0),
        ink,
    ))
}

/// Filters, which double as the meter's legend, and search. They stay put while the list scrolls.
fn controls(s: &Page, theme: Theme, screen: Screen) -> El {
    let all = s.report.as_ref().map(|report| report.worktrees.len());
    let mut filters = row().key("filters").role("group").label("Filter worktrees").gap(4.0);
    filters = filters.child(filter(s, theme, screen, None, all));
    for (index, state) in STATES.into_iter().enumerate() {
        filters = filters.child(filter(s, theme, screen, Some(state), all.map(|_| s.totals.count[index])));
    }
    let search = row()
        .key("search-box")
        .h(34.0)
        .pl(10.5)
        .pr(4.0)
        .gap(8.0)
        .items_center()
        .radius(8.0)
        .fill(theme.field)
        .focus_within_ring(1.0, 0.0, theme.accent)
        .child(icon(paths::SEARCH, 14.5, theme.soft))
        .child(
            text_input(&s.search, sans(13.0, 400.0))
                .key("search")
                .label("Search worktrees")
                .placeholder("Search branches", theme.soft)
                .single_line()
                .color(theme.ink)
                .no_focus_ring()
                .grow(1.0)
                .shrink()
                .h(34.0)
                .align_y(Align::Center)
                .on_edit(|s: &mut Page| &mut s.search)
                .on_input_change(|s: &mut Page, tx: &mut Tx| s.list_by(tx, |_| {})),
        );
    let bar = if screen.side_by_side {
        row().items_center().child(filters).child(spacer()).child(search.w(240.0))
    } else {
        col().child(search.w_full()).child(filters.scroll_x())
    };
    bar.key("controls").w_full().gap(16.0).px(screen.margin).pt(11.0).pb(14.5).fill(theme.surface).sticky_top(0.0)
}

fn filter(s: &Page, theme: Theme, screen: Screen, state: Option<crate::report::State>, count: Option<usize>) -> El {
    let on = s.filter == state;
    let name = state.map_or("All", |state| state.label());
    let ink = if on { theme.ink } else { theme.muted };
    let label = count.map_or_else(|| name.to_owned(), |count| format!("{name}, {}", plural(count, "worktree")));
    let mut chip = button(&format!("filter-{}", base_name(name)), label)
        .checked(on)
        .h(34.0)
        .px(12.0)
        .gap(7.0)
        .radius(8.0)
        .on_press(move |s: &mut Page, tx: &mut Tx| s.list_by(tx, |s| s.filter = state));
    chip = match (on, theme.dark) {
        (true, true) => chip.fill(theme.field).border(1.0, theme.line_strong),
        (true, false) => chip.fill(theme.surface).border(1.0, theme.line_strong).box_shadow(Shadow {
            x: 0.0,
            y: 1.0,
            blur: 2.0,
            spread: 0.0,
            color: Color::srgba(0x1114_180f),
            inset: false,
        }),
        (false, _) => chip.hover_fill(theme.hover),
    };
    if let Some(state) = state {
        chip = chip.child(dot(theme.state(state)));
    }
    chip = chip.child(text(name).font(sans(13.0, 520.0)).color(ink));
    if screen.compact {
        return chip;
    }
    let count = count.map_or_else(|| "—".to_owned(), |count| count.to_string());
    chip.child(text(count).font(sans(13.0, 450.0)).color(if on { theme.muted } else { theme.soft }))
}
