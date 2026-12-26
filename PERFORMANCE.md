# Search and scan timings · 0.2.0

Run `cargo run --release -p engine --example benchmark -- 20000 200000000000 Standard` to reproduce this fixture. One local Windows x64 release run measured 20,002 files and 122 directories. A sparse file accounts for 200 GB of logical size. These were freshly created test files with warm caches. The benchmark checks totals and searches for one package.json.

|Operation|Time|
|---|---:|
|Full Standard analysis and SQLite finalization|856.39 ms|
|Quick Find name index build after scanning|28.65 ms|
|Quick Find lookup in memory|0.31 ms|
|Snapshot filename query including row serialization|7.02 ms|
|Full-table SQL reference query counting matches|35.53 ms|

The reference query forces a table scan and counts results. It is a diagnostic comparison, not a timing of a previous app binary. Lookup timings exclude UI, IPC and typing debounce. Number of entries, directory depth, security software, storage latency and cache state can dominate actual performance. No populated 200 GB drive or competitor was timed.

The [Rustyfiles feature description](https://rustyfiles.com/features) describes a name index maintained through the change journal. Lousin Disk currently keeps one explicitly refreshed name index in memory. Snapshot scans also collect allocation, classification and history.

# Earlier Windows benchmark record · 0.1.0
Release x64 on the working Windows machine, 25 December 2026. Run from the repository root after installing the build prerequisites.

```powershell
cargo run --release -p engine --example benchmark -- 10000 0 Quick
cargo run --release -p engine --example benchmark -- 10000 0 Standard
cargo run --release -p engine --example benchmark -- 10000 0 Deep
```

The harness creates and removes a temporary directory, including Steam-like paths, a project marker, Arabic and nested directories. Counts include the marker. Database creation and fixture generation are outside the scan timer. Results include indexing and summary finalization. Each row is a single sample from newly created files on D: with warm filesystem caches.

|Mode|Files|Folders|Scan seconds|Files/s|Top 100 ms|Category query ms|
|---|---:|---:|---:|---:|---:|---:|
|Quick|10,001|82|0.351|28,475|4.09|21.27|
|Standard|10,001|82|0.451|22,185|4.08|19.07|
|Deep|10,001|82|0.512|19,532|2.22|14.09|

Two additional sparse-file runs checked 64-bit accounting. Standard with arguments 1000 1500000000000 reported 1,500,000,008,002 logical bytes in 0.284 seconds. Quick with 10000 4000000000000 reported 4,000,000,080,002 logical bytes in 29.248 seconds during concurrent compilation. The outlier is retained because load and filesystem state matter. These timings do not measure throughput over terabytes of real data.

## Open validation
The first argument can request up to ten million files. Reserve a dedicated test volume with ample space first. The current machine lacks the harness's free-space requirement for that case. Large NTFS, FAT32, exFAT, ReFS, remote and removable hardware workloads, peak working set, startup distributions and side-by-side competitor timings remain unmeasured.

Full paths and several secondary indexes are stored per entry. Retention applies per root and pruning runs after successful scans. Expect substantial local database growth. The UI requests bounded pages. Aggregations, wildcard and regular expression queries may still read many rows. Duplicate verification can read large files several times.
