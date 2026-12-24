//! Reports for tests.

use crate::report::{Activity, Category, Cause, Directory, GitStatus, Reply, Report, State, Worktree};

pub const DAY: i64 = 86_400_000;
pub const NOW: i64 = 1_800_000_000_000;

/// A clean, idle worktree at /work/storefront with one generated folder, changed by `edit`.
pub fn worktree(edit: impl FnOnce(&mut Worktree)) -> Worktree {
    let mut worktree = Worktree {
        repository_path: "/work/storefront".into(),
        branch: "main".into(),
        path: "/work/storefront".into(),
        status: GitStatus::Clean,
        last_commit_at: Some(NOW - 45 * DAY),
        generated_bytes: 900,
        generated_allocated_bytes: 1000,
        activity: Activity { state: State::LikelyInactive, cause: Cause::Idle },
        generated_directories: vec![Directory {
            path: "/work/storefront/node_modules".into(),
            category: Category::Dependencies,
            allocated_bytes: 1000,
        }],
    };
    edit(&mut worktree);
    worktree
}

/// The worktree on `branch` at /work/`branch`, holding one node_modules of `size` bytes.
pub fn sized(branch: &str, size: u64, state: State) -> Worktree {
    worktree(|worktree| {
        worktree.branch = branch.into();
        worktree.path = format!("/work/{branch}");
        worktree.generated_allocated_bytes = size;
        worktree.activity.state = state;
        worktree.generated_directories[0].path = format!("/work/{branch}/node_modules");
        worktree.generated_directories[0].allocated_bytes = size;
    })
}

pub fn reply(worktrees: Vec<Worktree>) -> Reply {
    Reply {
        report: Report {
            roots: vec!["/work".into()],
            generated_allocated_bytes: worktrees.iter().map(|worktree| worktree.generated_allocated_bytes).sum(),
            worktrees,
            warnings: Vec::new(),
            scanned_at: NOW,
        },
        mutation_token: "t0".into(),
        result: None,
    }
}
