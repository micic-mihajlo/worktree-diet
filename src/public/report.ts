// The HTTP contract, mirroring the types in src/report.blood and src/server.blood. The smoke test runs the
// page's own view logic over a real response from the executable, so the two can't drift unnoticed.

export type GeneratedCategory = "dependencies" | "buildOutput" | "caches";
export type ActivityState = "likely-inactive" | "review" | "recent";
/** Why a worktree got its state; src/report.blood explains each one. */
export type ActivityCause =
  | "idle"
  | "dirty"
  | "no-commit-time"
  | "nothing-to-reclaim"
  | "status-unknown"
  | "aging"
  | "active";

export interface CategorySizes {
  dependencies: number;
  buildOutput: number;
  caches: number;
  sourceOther: number;
}
export interface ScanWarning {
  path: string;
  message: string;
}
export interface GeneratedDirectory {
  path: string;
  name: string;
  category: GeneratedCategory;
  logicalBytes: number;
  allocatedBytes: number;
}
export interface Activity {
  state: ActivityState;
  cause: ActivityCause;
  reasons: string[];
}
export interface WorktreeRecord {
  repositoryId: string;
  repositoryPath: string;
  branch: string;
  path: string;
  status: "clean" | "dirty" | "unknown";
  lastCommitAt: number | null;
  sizes: CategorySizes;
  allocatedSizes: CategorySizes;
  totalBytes: number;
  allocatedBytes: number;
  generatedBytes: number;
  generatedAllocatedBytes: number;
  activity: Activity;
  generatedDirectories: GeneratedDirectory[];
  warnings: ScanWarning[];
}
export interface ScanReport {
  roots: string[];
  repositories: { id: string; path: string }[];
  worktrees: WorktreeRecord[];
  totals: CategorySizes;
  allocatedTotals: CategorySizes;
  totalBytes: number;
  allocatedBytes: number;
  generatedBytes: number;
  generatedAllocatedBytes: number;
  warnings: ScanWarning[];
  scannedAt: number;
}
export interface TrashResult {
  moved: { from: string; to: string }[];
  warnings: ScanWarning[];
  trashPath: string;
}

export const MUTATION_TOKEN_HEADER = "x-worktree-diet-token";

/** GET /api/report */
export interface ReportResponse {
  report: ScanReport;
  mutationToken: string;
}
/** POST /api/move-to-trash with a `MoveRequest` body and the token header. */
export interface MoveRequest {
  worktreePath: string;
  /**
   * The folders the user confirmed. Only those that are also in the server's latest scan move, so nothing
   * that appeared since is moved unseen. Omit to move every generated folder the scan found.
   */
  directories?: string[];
}
export interface MoveResponse extends ReportResponse {
  result: TrashResult;
}
/** Any non-2xx API response. */
export interface ErrorResponse {
  message: string;
}
