//! Drives the whole page headless, the way a person would, and checks what assistive technology sees.

use std::cell::RefCell;
use std::rc::Rc;

use rune::memo::MemoVerifyMode;
use rune::rune_json::Value;
use rune::{Env, Key, KeyEvent, Runtime};
use serde::de::IgnoredAny;

use crate::fixtures::{reply, sized};
use crate::page::{Host, Page, Request};
use crate::report::{State, TrashResult, Warning};
use crate::view;

const WIDE: (f32, f32) = (1440.0, 900.0);
const NARROW: (f32, f32) = (390.0, 800.0);

#[derive(Default)]
struct Sent(RefCell<Vec<Request>>);

impl Host for Sent {
    fn send(&self, request: Request) {
        self.0.borrow_mut().push(request);
    }
    fn date(&self, _: i64) -> String {
        "Jan 15, 2027".into()
    }
    fn time(&self, _: i64) -> String {
        "9:41 AM".into()
    }
    fn reduced_motion(&self) -> bool {
        true
    }
}

struct Driver {
    rt: Runtime<Page>,
    sent: Rc<Sent>,
}

fn open(size: (f32, f32)) -> Driver {
    let sent = Rc::new(Sent::default());
    let mut rt = rune::App::new(view::spec())
        .strict_keys(true)
        .with_state(Page::new(sent.clone()))
        .headless_runtime(size, Env::new(false, 1.0));
    rt.verify_memos(MemoVerifyMode::STRICT);
    let mut driver = Driver { rt, sent };
    driver.settle();
    driver.rt.update(|page, tx| page.rescan(tx));
    driver.settle();
    driver
}

/// The page after its first scan found one worktree per state: old, risky and fresh.
fn scanned(size: (f32, f32)) -> Driver {
    let mut driver = open(size);
    driver.answer(Ok(reply(vec![
        sized("risky", 200, State::Review),
        sized("old", 700, State::LikelyInactive),
        sized("fresh", 100, State::Recent),
    ])));
    driver
}

impl Driver {
    fn settle(&mut self) {
        for _ in 0..4 {
            self.rt.frame(1.0 / 60.0);
        }
        self.rt.settle_all();
    }
    fn answer(&mut self, outcome: Result<crate::report::Reply, String>) {
        self.rt.update(|page, tx| page.answer(outcome, tx));
        self.settle();
    }
    fn click(&mut self, role: &str, name: &str) {
        self.rt.click_by_role(role, name);
        self.settle();
    }
    fn press(&mut self, key: Key) {
        self.rt.key(KeyEvent::from(key));
        self.settle();
    }
    fn sent(&self) -> Vec<Request> {
        self.sent.0.borrow().clone()
    }
    fn nodes(&self) -> Vec<Value> {
        fn walk(node: &Value, out: &mut Vec<Value>) {
            out.push(node.clone());
            for child in node.get("children").and_then(Value::as_array).into_iter().flatten() {
                walk(child, out);
            }
        }
        let mut out = Vec::new();
        walk(&self.rt.accessibility_json(), &mut out);
        out
    }
    fn node(&self, key: &str) -> Option<Value> {
        self.nodes().into_iter().find(|node| node.get("key").and_then(Value::as_str) == Some(key))
    }
    fn name(&self, key: &str) -> String {
        let node = self.node(key).unwrap_or_else(|| panic!("no element `{key}`"));
        node.get("name").and_then(Value::as_str).unwrap_or_default().to_owned()
    }
    /// The branches listed, top to bottom.
    fn rows(&self) -> Vec<String> {
        self.nodes()
            .iter()
            .filter(|node| node.get("role").and_then(Value::as_str) == Some("list-box-option"))
            .filter_map(|node| node.get("name")?.as_str()?.split(' ').next().map(str::to_owned))
            .collect()
    }
}

#[test]
fn a_scan_lists_worktrees_and_selects_the_largest() {
    let mut page = open(WIDE);
    assert_eq!(page.sent(), [Request::Report]);
    assert!(page.node("loading").is_some());
    page.answer(Ok(reply(vec![sized("small", 100, State::Review), sized("large", 900, State::LikelyInactive)])));
    assert!(page.node("loading").is_none());
    assert_eq!(page.rows(), ["large", "small"]);
    assert_eq!(page.name("branch"), "large");
    let mirror = page.rt.a11y_json();
    assert_eq!(mirror.matches("\"se\":true").count(), 1, "the DOM mirror marks one row selected");
    assert_eq!(page.name("status"), "Scanned 9:41 AM");
    assert_eq!(page.name("meter"), "900 B ready, 100 B review");
}

#[test]
fn filters_search_and_order_narrow_the_list() {
    let mut page = scanned(WIDE);
    page.click("button", "Needs review, 1 worktree");
    assert_eq!(page.rows(), ["risky"]);
    assert_eq!(page.name("branch"), "old", "filtering keeps the selection");
    page.click("button", "All, 3 worktrees");
    page.click("button", "Sort by generated storage, largest first");
    assert_eq!(page.rows(), ["fresh", "risky", "old"]);
    page.rt.click("search");
    for letter in ["R", "I", "S"] {
        page.press(Key::Text(letter.into()));
    }
    assert_eq!(page.rows(), ["risky"]);
    page.press(Key::Text("?".into()));
    assert!(page.rows().is_empty());
    assert!(page.node("empty").is_some());
}

#[test]
fn arrow_keys_move_the_selection_through_listed_rows_only() {
    let mut page = scanned(WIDE);
    page.click("button", "Sort by generated storage, largest first");
    page.rt.update(|_, tx| tx.focus("worktrees", true));
    page.settle();
    for (key, branch) in
        [(Key::Home, "fresh"), (Key::Up, "fresh"), (Key::Down, "risky"), (Key::End, "old"), (Key::Down, "old")]
    {
        page.press(key);
        assert_eq!(page.name("branch"), branch);
    }
}

#[test]
fn a_long_list_builds_only_nearby_rows_and_scrolls_to_the_selection() {
    let mut page = open(WIDE);
    let many = (0..400).map(|index| sized(&format!("branch-{index}"), 1000 - index, State::Review)).collect();
    page.answer(Ok(reply(many)));
    assert!(page.rows().len() < 100, "{} rows built", page.rows().len());
    page.rt.update(|_, tx| tx.focus("worktrees", true));
    page.press(Key::End);
    assert_eq!(page.name("branch"), "branch-399");
    assert!(page.rows().contains(&"branch-399".to_owned()));
}

#[test]
fn a_move_sends_exactly_the_confirmed_folders() {
    let mut page = scanned(WIDE);
    page.click("button", "Move 700 B to Trash");
    assert!(page.node("confirm").is_some());
    page.press(Key::Escape);
    assert!(page.node("confirm").is_none(), "Escape closes the dialog");
    assert_eq!(page.sent().len(), 1, "and moves nothing");

    page.click("button", "Move 700 B to Trash");
    // A rescan that was already under way finds another folder while the dialog is open.
    page.rt.update(|page, tx| page.rescan(tx));
    let mut grown = reply(vec![sized("old", 700, State::LikelyInactive)]);
    let mut extra = grown.report.worktrees[0].generated_directories[0].clone();
    extra.path = "/work/old/dist".into();
    grown.report.worktrees[0].generated_directories.push(extra);
    page.answer(Ok(grown));
    page.press(Key::Enter);
    let Some(Request::Move { token, target }) = page.sent().pop() else { panic!("no move was sent") };
    assert_eq!(token, "t0");
    assert_eq!(target.path, "/work/old");
    assert_eq!(target.directories, ["/work/old/node_modules"]);

    let mut moved = reply(vec![sized("risky", 200, State::Review)]);
    moved.result = Some(TrashResult {
        moved: vec![IgnoredAny],
        warnings: vec![Warning { path: "/work/old/dist".into(), message: "gone".into() }],
    });
    page.answer(Ok(moved));
    let message = "Moved 1 folder from old to Trash. Skipped dist (gone).";
    assert_eq!(page.rt.state.notice.as_ref().map(|notice| notice.message.as_str()), Some(message));
    assert_eq!(page.name("branch"), "risky", "the selection moves on when its worktree is gone");
}

#[test]
fn a_move_confirmed_during_a_rescan_waits_for_it() {
    let mut page = scanned(WIDE);
    page.click("button", "Rescan");
    page.click("button", "Rescan");
    page.click("button", "Move 700 B to Trash");
    page.press(Key::Enter);
    assert_eq!(page.sent(), [Request::Report, Request::Report], "one rescan, and the move waits");
    page.answer(Ok(reply(vec![sized("old", 700, State::LikelyInactive)])));
    assert!(matches!(page.sent().last(), Some(Request::Move { .. })));
}

#[test]
fn a_failed_scan_says_why_and_can_be_retried() {
    let mut page = open(WIDE);
    page.answer(Err("Git is not installed.".into()));
    assert!(page.node("loading").is_none());
    assert_eq!(page.name("status"), "Scan failed");
    assert_eq!(page.rt.state.error.as_deref(), Some("Git is not installed."));
    page.click("button", "Rescan");
    assert_eq!(page.rt.state.error, None);
    assert_eq!(page.sent().len(), 2);
}

#[test]
fn scan_notes_clear_with_a_clean_rescan() {
    let mut page = open(WIDE);
    let mut partial = reply(vec![sized("old", 700, State::LikelyInactive)]);
    partial.report.warnings.push(Warning { path: "/work/gone".into(), message: "No such folder".into() });
    page.answer(Ok(partial));
    assert!(page.node("scan-notes").is_some());
    assert!(page.node("notice").is_some());
    page.click("button", "Rescan");
    page.answer(Ok(reply(vec![sized("old", 700, State::LikelyInactive)])));
    assert!(page.node("scan-notes").is_none());
    assert!(page.node("notice").is_none());
}

#[test]
fn every_layout_is_accessible() {
    for size in [WIDE, (900.0, 800.0), NARROW] {
        let mut page = scanned(size);
        assert_eq!(page.rows().len(), 3, "at {size:?}");
        assert_eq!(page.rt.a11y_audit(), [], "at {size:?}");
        assert!(page.rt.overflow_warnings().is_empty(), "at {size:?}: {:?}", page.rt.overflow_warnings());
        page.rt.update(|page, _| page.confirm());
        page.settle();
        assert_eq!(page.rt.a11y_audit(), [], "with the dialog open at {size:?}");
        assert!(page.rt.stale_memo_reuses().is_empty());
    }
}
