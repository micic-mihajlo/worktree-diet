import type { Activity, WorktreeRecord } from "../src/public/report.ts";

export const DAY = 86_400_000;
export const now = Date.UTC(2026, 9, 1);

/** A plausible worktree record, active unless it is dirty; overrides win. */
export function record(overrides: Partial<WorktreeRecord> = {}): WorktreeRecord {
  const path = overrides.path ?? "/work/storefront";
  const activity: Activity =
    overrides.status === "dirty"
      ? { state: "review", cause: "dirty", reasons: [] }
      : { state: "recent", cause: "active", reasons: [] };
  return {
    repositoryId: "repo",
    repositoryPath: "/work/storefront",
    branch: "main",
    path,
    status: "clean",
    lastCommitAt: now - 2 * DAY,
    sizes: { dependencies: 0, buildOutput: 0, caches: 0, sourceOther: 0 },
    allocatedSizes: { dependencies: 0, buildOutput: 0, caches: 0, sourceOther: 0 },
    totalBytes: 0,
    allocatedBytes: 0,
    generatedBytes: 100,
    generatedAllocatedBytes: 100,
    activity,
    generatedDirectories: [
      { path: `${path}/dist`, name: "dist", category: "buildOutput", logicalBytes: 100, allocatedBytes: 100 },
    ],
    warnings: [],
    ...overrides,
  };
}
