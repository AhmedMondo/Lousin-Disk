<div align="center">

<img src="src/icon.png" width="76" alt="Lousin Disk icon">

# Lousin Disk

**Understand your storage.**

Offline disk analysis, fast filename search and reviewed cleanup for Windows.

![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D4)
![Rust](https://img.shields.io/badge/Rust-stable-CE422B)
![Tauri](https://img.shields.io/badge/Tauri-2-24C8DB)
![Version](https://img.shields.io/badge/preview-0.2.0-7C6CFF)

[Getting started](#getting-started) · [Search](#search) · [Cleanup](#cleanup) · [Build](#build-from-source)

</div>

![Interactive Windows storage map](docs/screenshots/storage-map.png)

Lousin Disk shows where your space went, which application or project owns it, and what changed since the last scan. Your file inventory stays on your PC. No account, telemetry, subscription or background service.

## What you can do

|Question|Open|
|---|---|
|Where is this file? | **Quick Find** builds a searchable list of names for a drive or folder. |
|What filled my SSD? | **Storage Map** lets you drill into folders using a treemap, sunburst, donut or bars. |
|Is that space mostly games, dependencies or media? | **File Categories** separates ownership from actual file formats. |
|Are these copies identical? | **Duplicate Finder** checks size, sample bytes and BLAKE3 digests with optional byte comparison. |
|What grew since last week? | **Storage Changes** compares two local snapshots of the same location. |
|What can I clean up? | **Temporary Files** and **Cleanup Center** show individual candidates and review controls. |

![Ownership and format analysis](docs/screenshots/categories.png)

## Getting started

1. Download the Windows x64 artifact from a successful [Windows build](https://github.com/AhmedMondo/Lousin-Disk/actions/workflows/windows.yml) or build it locally. Extract the archive before launching the portable executable or installer.
2. Use **Quick Find** for names, or **Scan folder** to analyze space. **My Drives** accepts a drive, local path or UNC folder. Start with a smaller folder if the system drive is almost full.
3. Inspect the file or folder details to see its logical size, allocation, ownership and evidence. Check scan issues for inaccessible files and offline placeholders.

The app includes dark, light and system themes and English and Arabic layouts. Windows requires WebView2. See [installation notes](INSTALLATION.md) for offline installation and unsigned builds.

## Search

**Quick Find** builds a list in memory once per selected location. Type part of a name to see up to 100 matches. Click a result to reveal it in Explorer. Refresh after file changes. Closing the app clears this list.

![Quick Find showing two matching file names](docs/screenshots/quick-find.png)

**Snapshot search** uses the local SQLite inventory. Press **Ctrl+K**, type a query and press Enter. Bookmark frequently used queries.

|Example|Find|
|---|---|
|`size:>1GB AND ext:mp4,mkv`|Large videos|
|`category:Games OR category:Projects`|Game or project files|
|`modified:>180d NOT ext:zip`|Older items excluding ZIP files|
|`duplicate:true`|Matches from a completed duplicate search|

See [benchmark results](PERFORMANCE.md) for measured timings and fixture details.

![Largest files in the example folder](docs/screenshots/largest-files.png)

*Screenshots show the native application scanning a dedicated example folder with generated sample files.*

## Cleanup

Right-click a file or folder in a completed scan, or use the row checkboxes for a batch. Choose **Delete**, review every path and confirm **Move to Recycle Bin**. A second Windows dialog asks for confirmation. Selected folders include their entire contents.

![Delete review for one selected sample file](docs/screenshots/review.png)

For temporary files, open **Temporary Files**, scan **%TEMP%** or **Windows Temp**, then review the entries. The seven-day shortcut selects matching file types on the current page. It never deletes them automatically.

- Only eligible items on local fixed drives can be recycled. Changed files, unverified folders, protected paths, links and certain personal or developer files are blocked.
- **Cancel if Windows offers permanent deletion.** The Recycle Bin continues to occupy space. Rescan after cleanup to get current totals.
- Ownership and risk labels are estimates. Keep backups and read [safety notes](SECURITY.md) before deleting anything.

## Build from source

Install stable Rust for x64 MSVC, Visual Studio C++ Build Tools, the Windows SDK, Node.js 24 or newer and PowerShell 7.

```powershell
git clone https://github.com/AhmedMondo/Lousin-Disk.git
Set-Location Lousin-Disk
./build.ps1
```

The script checks the toolchain, installs locked dependencies, runs tests and creates the portable executable, NSIS installer and SHA-256 checksums in `release/`. End users need neither Node.js nor Rust.

[Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md) · [Known limitations](TASKS.md) · [Research](COMPETITOR_ANALYSIS.md)
