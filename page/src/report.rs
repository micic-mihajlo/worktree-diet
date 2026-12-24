//! The HTTP contract: the parts of src/report.blood and src/server.blood the page reads. `make smoke` parses
//! a real response from the executable with these types, so the two can't drift unnoticed.

use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};

pub const MUTATION_TOKEN_HEADER: &str = "x-worktree-diet-token";

/// What the scanner recommends, from safest to clean to least.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    LikelyInactive,
    Review,
    Recent,
}

/// Why a worktree got its state; src/report.blood explains each one.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    Idle,
    Dirty,
    NoCommitTime,
    NothingToReclaim,
    StatusUnknown,
    Aging,
    Active,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GitStatus {
    Clean,
    Dirty,
    Unknown,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Dependencies,
    BuildOutput,
    Caches,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Warning {
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Directory {
    pub path: String,
    pub category: Category,
    pub allocated_bytes: u64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Activity {
    pub state: State,
    pub cause: Cause,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub repository_path: String,
    pub branch: String,
    pub path: String,
    pub status: GitStatus,
    pub last_commit_at: Option<i64>,
    pub generated_bytes: u64,
    pub generated_allocated_bytes: u64,
    pub activity: Activity,
    pub generated_directories: Vec<Directory>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub roots: Vec<String>,
    pub worktrees: Vec<Worktree>,
    pub generated_allocated_bytes: u64,
    pub warnings: Vec<Warning>,
    pub scanned_at: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TrashResult {
    /// Only how many matter here.
    pub moved: Vec<IgnoredAny>,
    pub warnings: Vec<Warning>,
}

/// GET /api/report, and POST /api/move-to-trash, which adds `result`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reply {
    pub report: Report,
    pub mutation_token: String,
    pub result: Option<TrashResult>,
}

/// The body of POST /api/move-to-trash. The server moves only folders that are both listed here and in its
/// own latest scan, so nothing that appeared since the user confirmed moves unseen.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveRequest<'a> {
    pub worktree_path: &'a str,
    pub directories: &'a [String],
}

/// Any API response that isn't 200.
#[derive(Deserialize)]
pub struct Refused {
    pub message: String,
}
