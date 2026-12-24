//! The page's state and everything that changes it. Views read it; handlers and API replies call its methods.

use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use rune::{Key, LiveRegion, TextEdit, Tx};

use crate::format::plural;
use crate::meter::Meter;
use crate::model::{Totals, ambiguous_paths, folder_label, visible};
use crate::report::{Directory, Reply, Report, State, Worktree};

/// Element keys that code focuses or scrolls to.
pub const LIST: &str = "worktrees";
pub const MOVE_BUTTON: &str = "move-to-trash";

/// The key of the row for the worktree at `index` in the report. Paths won't do: `/` separates nested keys.
pub fn row_key(index: usize) -> String {
    format!("row-{index}")
}

/// What the page needs from the browser.
pub trait Host {
    /// Sends a request; its outcome comes back through [`Page::answer`].
    fn send(&self, request: Request);
    /// A date and a time of day, in the user's own locale and time zone.
    fn date(&self, ms: i64) -> String;
    fn time(&self, ms: i64) -> String;
    fn reduced_motion(&self) -> bool;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Report,
    Move { token: String, target: MoveTarget },
}

/// What the confirmation dialog lists, so the move acts on exactly that even if a rescan lands first.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveTarget {
    pub path: String,
    pub branch: String,
    pub directories: Vec<String>,
}

pub struct Confirming {
    pub target: MoveTarget,
    pub directories: Vec<Directory>,
    pub bytes: u64,
}

#[derive(Debug, PartialEq)]
enum Task {
    Scan,
    Move(MoveTarget),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Warning,
}

pub struct Notice {
    pub tone: Tone,
    pub message: String,
    /// Scan notes describe the current report, so the next one replaces them. Move results stay.
    about_scan: bool,
}

pub struct Page {
    pub host: Rc<dyn Host>,
    pub report: Option<Report>,
    /// Counts reports, so cached rows know when theirs is out of date.
    pub generation: u64,
    pub totals: Totals,
    pub ambiguous: HashSet<String>,
    pub meter: Meter,
    pub search: TextEdit,
    pub filter: Option<State>,
    pub descending: bool,
    /// Indexes into the report's worktrees, as listed.
    pub visible: Vec<usize>,
    selected: Option<String>,
    pub status: String,
    pub notice: Option<Notice>,
    pub error: Option<String>,
    pub confirming: Option<Confirming>,
    token: String,
    /// Scans and moves run one at a time, in order; the first is under way. A move confirmed during a rescan
    /// waits for it rather than being dropped.
    tasks: VecDeque<Task>,
}

impl Page {
    pub fn new(host: Rc<dyn Host>) -> Self {
        Self {
            host,
            report: None,
            generation: 0,
            totals: Totals::default(),
            ambiguous: HashSet::new(),
            meter: Meter::default(),
            search: TextEdit::default(),
            filter: None,
            descending: true,
            visible: Vec::new(),
            selected: None,
            status: "Preparing scan".to_owned(),
            notice: None,
            error: None,
            confirming: None,
            token: String::new(),
            tasks: VecDeque::new(),
        }
    }

    pub fn worktrees(&self) -> &[Worktree] {
        self.report.as_ref().map_or(&[], |report| &report.worktrees)
    }

    /// The selected worktree's index in the report.
    pub fn selected_index(&self) -> Option<usize> {
        let path = self.selected.as_deref()?;
        self.worktrees().iter().position(|worktree| worktree.path == path)
    }

    pub fn selected(&self) -> Option<&Worktree> {
        self.selected_index().map(|index| &self.worktrees()[index])
    }

    pub fn busy(&self) -> bool {
        !self.tasks.is_empty()
    }

    /// Scans again, unless a scan is already under way or waiting.
    pub fn rescan(&mut self, tx: &mut Tx) {
        tx.instant();
        if !self.tasks.contains(&Task::Scan) {
            self.enqueue(Task::Scan);
        }
    }

    fn enqueue(&mut self, task: Task) {
        self.tasks.push_back(task);
        if self.tasks.len() == 1 {
            self.start_next();
        }
    }

    fn start_next(&mut self) {
        let (status, request) = match self.tasks.front() {
            None => return,
            Some(Task::Scan) => (if self.report.is_some() { "Rescanning…" } else { "Scanning…" }, Request::Report),
            Some(Task::Move(target)) => {
                ("Moving to Trash…", Request::Move { token: self.token.clone(), target: target.clone() })
            }
        };
        self.status = status.to_owned();
        self.error = None;
        self.host.send(request);
    }

    /// The outcome of the request under way: what the server replied, or why it failed.
    pub fn answer(&mut self, outcome: Result<Reply, String>, tx: &mut Tx) {
        let task = self.tasks.pop_front();
        match outcome {
            Ok(Reply { report, mutation_token, result }) => {
                self.token = mutation_token;
                self.status = format!("Scanned {}", self.host.time(report.scanned_at));
                self.show(report);
                if let (Some(Task::Move(target)), Some(result)) = (&task, result) {
                    // Say what the server actually moved: scanned sizes describe intent, not outcome.
                    let skipped: Vec<String> = result
                        .warnings
                        .iter()
                        .map(|warning| format!("{} ({})", folder_label(&target.path, &warning.path), warning.message))
                        .collect();
                    let mut message = match result.moved.len() {
                        0 => format!("Nothing moved from {}.", target.branch),
                        moved => format!("Moved {} from {} to Trash.", plural(moved, "folder"), target.branch),
                    };
                    if !skipped.is_empty() {
                        message.push_str(&format!(" Skipped {}.", skipped.join(", ")));
                    }
                    let clean = skipped.is_empty() && !result.moved.is_empty();
                    let tone = if clean { Tone::Success } else { Tone::Warning };
                    tx.announce(message.as_str(), LiveRegion::Polite);
                    self.notice = Some(Notice { tone, message, about_scan: false });
                }
            }
            Err(message) => {
                self.status =
                    if matches!(task, Some(Task::Move(_))) { "Move failed" } else { "Scan failed" }.to_owned();
                tx.announce(message.as_str(), LiveRegion::Assertive);
                self.error = Some(message);
            }
        }
        self.start_next();
        tx.instant();
        tx.wake_after(Duration::ZERO); // starts the meter
    }

    fn show(&mut self, report: Report) {
        self.generation += 1;
        self.ambiguous = ambiguous_paths(&report.worktrees);
        self.totals = Totals::of(&report.worktrees);
        self.meter.update(self.totals.bytes, !self.host.reduced_motion());
        match report.warnings.len() {
            0 if self.notice.as_ref().is_some_and(|notice| notice.about_scan) => self.notice = None,
            0 => {}
            notes => {
                let message = format!("{} — results may be partial.", plural(notes, "scan note"));
                self.notice = Some(Notice { tone: Tone::Warning, message, about_scan: true });
            }
        }
        self.report = Some(report);
        self.relist();
        if self.selected().is_none() {
            self.selected = self.visible.first().map(|&index| self.worktrees()[index].path.clone());
        }
    }

    fn relist(&mut self) {
        self.visible = visible(self.worktrees(), self.filter, &self.search.text, self.descending);
    }

    /// Changes which worktrees are listed, or their order.
    pub fn list_by(&mut self, tx: &mut Tx, change: impl FnOnce(&mut Self)) {
        change(self);
        self.relist();
        tx.instant();
    }

    pub fn select(&mut self, path: &str, tx: &mut Tx) {
        self.selected = Some(path.to_owned());
        tx.instant();
    }

    /// Up, Down, Home and End move the selection through the listed worktrees.
    pub fn select_with_key(&mut self, key: &Key, tx: &mut Tx) -> bool {
        let selected = self.selected_index();
        let current = self.visible.iter().position(|&index| Some(index) == selected);
        let last = self.visible.len().saturating_sub(1);
        let next = match key {
            Key::Home => 0,
            Key::End => last,
            Key::Down => current.map_or(0, |row| last.min(row + 1)),
            Key::Up => current.map_or(0, |row| row.saturating_sub(1)),
            _ => return false,
        };
        if let Some(&index) = self.visible.get(next) {
            self.selected = Some(self.worktrees()[index].path.clone());
            tx.scroll_into_view(row_key(index));
            tx.instant();
        }
        true
    }

    /// Asks before moving the selected worktree's generated folders.
    pub fn confirm(&mut self) {
        let confirming = self.selected().map(|worktree| Confirming {
            target: MoveTarget {
                path: worktree.path.clone(),
                branch: worktree.branch.clone(),
                directories: worktree.generated_directories.iter().map(|directory| directory.path.clone()).collect(),
            },
            directories: worktree.generated_directories.clone(),
            bytes: worktree.generated_allocated_bytes,
        });
        self.confirming = confirming;
    }

    pub fn cancel(&mut self) {
        self.confirming = None;
    }

    pub fn move_confirmed(&mut self) {
        if let Some(confirming) = self.confirming.take() {
            self.enqueue(Task::Move(confirming.target));
        }
    }

    /// Runs at the start of every frame, and asks for another only while the meter moves.
    pub fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let moved = self.meter.tick(now);
        if self.meter.moving() {
            tx.wake_after(Duration::ZERO);
        }
        if moved {
            tx.instant();
        }
        moved
    }
}
