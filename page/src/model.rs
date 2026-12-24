//! What the page derives from a report: totals, filtering, labels and the verdict on a worktree.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use crate::format::{base_name, days_since};
use crate::report::{Category, Cause, State, Worktree};

pub const STATES: [State; 3] = [State::LikelyInactive, State::Review, State::Recent];

impl State {
    pub fn label(self) -> &'static str {
        match self {
            State::LikelyInactive => "Ready to clean",
            State::Review => "Needs review",
            State::Recent => "Recently active",
        }
    }
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Dependencies => "Dependencies",
            Category::BuildOutput => "Build output",
            Category::Caches => "Cache",
        }
    }
}

/// How many worktrees are in each state and what they hold, in `STATES` order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Totals {
    pub bytes: [u64; 3],
    pub count: [usize; 3],
}

impl Totals {
    pub fn of(worktrees: &[Worktree]) -> Self {
        let mut totals = Self::default();
        for worktree in worktrees {
            let state = worktree.activity.state as usize;
            totals.bytes[state] += worktree.generated_allocated_bytes;
            totals.count[state] += 1;
        }
        totals
    }
}

/// Indexes of the worktrees to list: those in `state` (or all) that match `query`, sorted by generated size.
pub fn visible(worktrees: &[Worktree], state: Option<State>, query: &str, descending: bool) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    let matches = |worktree: &Worktree| {
        needle.is_empty()
            || [&worktree.branch, &worktree.repository_path, &worktree.path]
                .iter()
                .any(|text| text.to_lowercase().contains(&needle))
    };
    let mut shown: Vec<usize> = (0..worktrees.len())
        .filter(|&index| state.is_none_or(|state| worktrees[index].activity.state == state))
        .filter(|&index| matches(&worktrees[index]))
        .collect();
    let size = |&index: &usize| worktrees[index].generated_allocated_bytes;
    if descending {
        shown.sort_by_key(|index| Reverse(size(index)))
    } else {
        shown.sort_by_key(size)
    }
    shown
}

/// "storefront · storefront-checkout-v2", naming the folder only when it differs from the repository.
fn short_location(worktree: &Worktree) -> String {
    let (repository, folder) = (base_name(&worktree.repository_path), base_name(&worktree.path));
    if folder == repository { repository.to_owned() } else { format!("{repository} · {folder}") }
}

/// Paths of worktrees whose branch and short location would read identically, so they need their full path.
pub fn ambiguous_paths(worktrees: &[Worktree]) -> HashSet<String> {
    let mut alike: HashMap<(&str, String), Vec<&str>> = HashMap::new();
    for worktree in worktrees {
        alike.entry((&worktree.branch, short_location(worktree))).or_default().push(&worktree.path);
    }
    alike.into_values().filter(|paths| paths.len() > 1).flatten().map(str::to_owned).collect()
}

pub fn location(worktree: &Worktree, ambiguous: &HashSet<String>) -> String {
    if ambiguous.contains(&worktree.path) { worktree.path.clone() } else { short_location(worktree) }
}

/// Generated folders can share a name (packages/web/dist, packages/docs/dist), so show where each lives.
pub fn folder_label<'a>(worktree_path: &str, path: &'a str) -> &'a str {
    path.strip_prefix(worktree_path).and_then(|rest| rest.strip_prefix('/')).unwrap_or_else(|| base_name(path))
}

/// One sentence explaining the recommendation, from the cause the scanner reported.
pub fn verdict(worktree: &Worktree, now: i64) -> String {
    let days = worktree.last_commit_at.map_or(0, |time| days_since(time, now));
    if worktree.generated_directories.is_empty() {
        return "Nothing generated here to reclaim.".to_owned();
    }
    match worktree.activity.cause {
        Cause::Idle => format!(
            "Clean, and nobody has committed here in {days} days. Its generated folders are safe to move — \
             reinstall if you come back."
        ),
        Cause::Aging => format!(
            "Last commit was {days} days ago — past this week, but not idle long enough to call inactive. \
             Worth a quick look first."
        ),
        Cause::Dirty => "Has uncommitted changes. Moving generated folders won’t touch them, but you may still be \
                         working here."
            .to_owned(),
        Cause::NoCommitTime => "Couldn’t read the last commit time, so there’s no evidence either way. Check it \
                                before cleaning."
            .to_owned(),
        Cause::StatusUnknown => "Couldn’t read Git status, so uncommitted work can’t be ruled out. Check it before \
                                 cleaning."
            .to_owned(),
        Cause::Active => "Committed to this week — expect to reinstall dependencies if you clean it.".to_owned(),
        Cause::NothingToReclaim => "Nothing generated here to reclaim.".to_owned(),
    }
}

/// Splits `cells` between `values` by largest remainder, giving any non-zero value at least one cell.
pub fn apportion<const N: usize>(values: [u64; N], cells: usize) -> [usize; N] {
    let total: u64 = values.iter().sum();
    if total == 0 {
        return [0; N];
    }
    let exact = values.map(|value| value as f64 / total as f64 * cells as f64);
    let mut counts = exact.map(|cells| cells as usize);
    let mut by_remainder: [usize; N] = std::array::from_fn(|index| index);
    by_remainder.sort_by(|&a, &b| exact[b].fract().total_cmp(&exact[a].fract()));
    for &index in by_remainder.iter().take(cells.saturating_sub(counts.iter().sum())) {
        counts[index] += 1;
    }
    for index in 0..N {
        let largest = *counts.iter().max().unwrap_or(&0);
        if values[index] > 0 && counts[index] == 0 && largest > 1 {
            let donor = counts.iter().position(|&count| count == largest).unwrap_or(index);
            counts[donor] -= 1;
            counts[index] = 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{DAY, NOW, worktree};
    use crate::report::GitStatus;

    #[test]
    fn apportioned_cells_always_fill_the_meter() {
        for values in [[1, 1, 1, 0], [5, 3, 2, 0], [1000, 1, 1, 0], [3, 3, 4, 7]] {
            assert_eq!(apportion(values, 75).iter().sum::<usize>(), 75);
        }
    }

    #[test]
    fn any_size_gets_at_least_one_cell() {
        assert_eq!(apportion([1_000_000, 1, 0], 10), [9, 1, 0]);
        assert_eq!(apportion([0, 0], 10), [0, 0]);
        assert_eq!(apportion([1, 2], 0), [0, 0]);
    }

    #[test]
    fn locations_name_the_folder_only_when_it_differs() {
        let none = HashSet::new();
        assert_eq!(location(&worktree(|_| {}), &none), "storefront");
        let linked = worktree(|w| w.path = "/work/storefront-checkout".into());
        assert_eq!(location(&linked, &none), "storefront · storefront-checkout");
    }

    #[test]
    fn worktrees_that_read_alike_show_full_paths() {
        let at = |repository: &str, path: &str| {
            worktree(|w| {
                w.repository_path = repository.into();
                w.path = path.into();
            })
        };
        let all = [
            at("/clients/a/app", "/clients/a/app"),
            at("/clients/b/app", "/clients/b/app"),
            at("/clients/c/web", "/clients/c/web"),
        ];
        let ambiguous = ambiguous_paths(&all);
        assert_eq!(ambiguous, HashSet::from(["/clients/a/app".into(), "/clients/b/app".into()]));
        assert_eq!(location(&all[0], &ambiguous), "/clients/a/app");
        assert_eq!(location(&all[2], &ambiguous), "web");
    }

    #[test]
    fn folders_are_labelled_by_their_path_inside_the_worktree() {
        assert_eq!(folder_label("/work/app", "/work/app/packages/web/dist"), "packages/web/dist");
        assert_eq!(folder_label("/work/app", "/work/app-two/dist"), "dist");
    }

    #[test]
    fn listing_sorts_filters_and_searches() {
        let sized = |branch: &str, path: &str, size: u64, state: State| {
            worktree(|w| {
                w.branch = branch.into();
                w.path = path.into();
                w.generated_allocated_bytes = size;
                w.activity.state = state;
            })
        };
        let all = [
            sized("feat/checkout", "/work/a", 300, State::LikelyInactive),
            sized("main", "/work/b", 100, State::Review),
            sized("fix/flash", "/work/c", 200, State::LikelyInactive),
        ];
        assert_eq!(visible(&all, None, "", true), [0, 2, 1]);
        assert_eq!(visible(&all, None, "", false), [1, 2, 0]);
        assert_eq!(visible(&all, Some(State::Review), "", true), [1]);
        assert_eq!(visible(&all, None, " CHECKOUT ", true), [0]);
        assert_eq!(visible(&all, None, "storefront", true).len(), 3);
        assert_eq!(visible(&all, None, "nothing like this", true), [0usize; 0]);
    }

    #[test]
    fn verdicts_say_how_long_a_worktree_has_been_idle() {
        let after = |days: i64, cause: Cause| {
            worktree(|w| {
                w.last_commit_at = Some(NOW - days * DAY);
                w.activity.cause = cause;
                w.status = GitStatus::Clean;
            })
        };
        assert!(verdict(&after(45, Cause::Idle), NOW).contains("in 45 days"));
        assert!(verdict(&after(12, Cause::Aging), NOW).contains("12 days ago"));
        let mut emptied = after(45, Cause::Idle);
        emptied.generated_directories.clear();
        assert_eq!(verdict(&emptied, NOW), "Nothing generated here to reclaim.");
    }
}
