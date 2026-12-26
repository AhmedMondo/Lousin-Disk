# Delivery ledger • 0.2.0

## Completed and exercised
- [x] Research and technical architecture. Source links in COMPETITOR_ANALYSIS.md.
- [x] Native Tauri window, customized React components, icon, local Inter, dark/light/system, English and Arabic navigation. All 26 destinations are wired to real capabilities.
- [x] Windows directory metadata Quick mode, standard fallback, Deep package inspection and Custom filters. Pause, cancel, streaming counters, SQLite WAL history, partial recovery, access errors and exclusions.
- [x] Owner and file-format classification, project markers, Steam manifests, registry matches, path rules, owner components and per-file evidence.
- [x] Dashboard, bounded visualizations, folder drill-down, paginated virtual tables, search, snapshots, comparison, CSV and rule-based cleanup review.
- [x] Duplicate size groups, identity safeguards, partial and full BLAKE3, optional byte verification, newest/oldest review. Explicit Recycle Bin workflow for eligible items.
- [x] Reproducible benchmark and Windows workflow. Local cargo fmt, Clippy, cargo test, release build, ESLint, strict TypeScript production build, frontend tests and NSIS packaging.
- [x] Windows native smoke test navigated Settings and Dashboard. A real source-folder scan populated Largest Files. The final standalone executable opened successfully. 15 engine tests and 10 frontend tests passed.

- [x] Quick Find with a reusable session index, bulk Standard scan metadata, indexed snapshot name queries, user and Windows Temp shortcuts, file and folder recycle review.

## Outstanding requirements and current alternatives
- [ ] Direct NTFS journal acceleration and incremental rescans. The read-only directory API requires no elevation. Rescans rebuild the requested scope. No reliable ETA. Worker limits and throttling provide load control without precise CPU or I/O quotas.
- [ ] Index compaction and scale verification. Full paths are stored per snapshot and aggregate queries can be expensive. Maps visualize the current page. No ten-million-file or populated multi-terabyte benchmark on this low-space machine.
- [ ] Wider launcher manifests, signatures, installed game icons, reliable play history, moved/abandoned installations, separate DLC, duplicate installations, automatic launcher actions, container internals and advanced app-specific attribution. Folder heuristics can merge same-name owners. Use file evidence and manual rules.
- [ ] Perceptual image similarity, content preview, preferred-directory retention and side-by-side duplicate viewer. Current comparison is exact only, with path and metadata review.
- [ ] Direct move, permanent removal, measured reclaimed space, cleanup history and default deletion settings. Shell recycling can fall back to permanent removal on unsupported targets. A race-safe, fail-closed Windows deletion workflow has not been validated. The app uses native recycling with Windows warnings and explicit confirmation. See SECURITY.md for limitations.
- [ ] Advanced category growth, richer application insights, dedicated regeneration checks, scheduled scans while closed, OS notifications. Current scheduling runs only while open, alerts are in-app, baseline changes use paths, and trends require five distinct days over at least two weeks with a strong linear fit.
- [ ] Complete Arabic translation of backend reasons and some control values, all optional table columns and context actions, simultaneous nested tree, fully independent resize panels, exhaustive DPI and accessibility testing.
- [ ] Validate installer install/uninstall, signing, WebView2 bootstrap on clean Windows 10/11, mapped drives, ReFS, FAT, compressed files, live junction changes, cloud providers, lock/disconnect and truly full-volume scenarios. Test physical recovery after crashes beyond SQLite rollback. CI file has not run remotely.
- [ ] Full competitor hands-on and screenshot study and broader user feedback. The research is desk-based.
