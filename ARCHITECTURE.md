# Architecture
The Cargo workspace separates a testable Windows engine from Tauri. React uses a typed UI state model and Tauri commands. Only the main local window receives event-listening permissions. Native dialogs select a folder or new CSV destination.

## Finding and recycling
Quick Find runs a separate parallel directory traversal with a replaceable in-memory index of parent paths and compact filename buffers. Queries match case-folded substrings and return up to 100 paths. Refresh explicitly after changes. An estimated 256 MiB data budget limits the index, with additional transient worker allocations. Snapshot filename queries use a SQLite covering index ordered by scan and size, materializing only page IDs before fetching metadata. A substring miss can still visit every name.

The native recycle flow resolves the selected snapshot entries, validates complete subtrees twice and submits the batch to the Windows Shell from a dedicated STA thread. Scan snapshots remain historical records. Consult SECURITY.md before using cleanup.

## Scan lifecycle
A process lock prevents concurrent application instances. A job guard permits one scanner, hasher or clear operation at a time. Background jobs run on blocking workers. An atomic state represents running, paused, cancelling or idle. Progress events carry counters and the current path. The frontend reads small pages of indexed rows, renders visible rows with TanStack Virtual and uses ECharts for maps and time series.

* `crates/engine/src/scan.rs` handles Windows enumeration, bounded metadata batches, Rayon workers, directory totals, cancellation and errors. Quick requests FileIdBothDirectoryInfo where supported. Standard also uses this bulk API, retaining launcher metadata analysis. Both fall back to ordinary directory enumeration and file handles. Deep adds package metadata analysis. Custom applies size and extension filters.
* `classify.rs` combines Windows uninstall data, launcher paths, Steam ACF, manifests, project markers and inherited ownership. Each file has one ownership category and one independent format group. Confidence is heuristic. Components such as Build are labels, never deletion authorization.
* `database.rs` owns SQLite schema version 1, WAL, indexes and retention. Integer IDs are local to a snapshot. Paths are stored in full on disk to support comparisons. Directory totals include their children. File-only sums avoid ancestor double counting. Logical totals count names. Allocation coalesces recognized hard links once. An unknown allocation must remain distinct from zero.
* `query.rs` provides paged queries, grouping, path-based history comparisons and cleanup guidance. Renames appear as removal and addition. Live filesystem changes, exclusions and inaccessible entries can also look like deletions.
* `duplicates.rs` stages candidate selection by size, samples, full BLAKE3 and optional streamed byte comparison. Multi-link candidates are conservatively omitted. Cancellation preserves prior published groups.
* `src-tauri/src` contains IPC, Windows volume and Explorer integration and CSV writing. `src/views` contains the dashboard, maps, virtual tables, detail dialogs, trend projection and history. `src/main.tsx` owns navigation, preferences, job status and scheduling.

On restart previously running snapshots become partial. Snapshot comparison requires consistent scope. A scan is a sequence of observations, with no VSS snapshot or journal checkpoint.
