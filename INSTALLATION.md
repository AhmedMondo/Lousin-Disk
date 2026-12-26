# Installation
Target Windows 10 or 11 x64 with Microsoft Edge WebView2 Evergreen Runtime. Use a current Windows build. The binaries are unsigned. Check SHA256SUMS.txt against Get-FileHash for accidental changes. Hashes distributed with the binaries do not establish publisher identity.

* **Portable** • Launch Lousin-Disk-x64.exe. A WebView2 runtime must already be installed. Local preferences and scans stay in the Windows profile even if you move the executable.
* **Installed** • Run Lousin-Disk-x64-Setup.exe. The NSIS package uses the Microsoft bootstrapper if WebView2 is absent. For machines without internet access, preinstall the [Evergreen standalone x64 runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). No Rust or Node installation is needed on end-user machines.
* **Removal** • Clear scan history in Settings if desired. Uninstall through Installed apps or remove the standalone executable. The profile folder may remain. Run one copy at a time.

## Building from source
Use PowerShell 7 on Windows x64, stable Rust MSVC with rustfmt and Clippy, Visual Studio Build Tools with Desktop development with C++ and Windows SDK, Node 24 or newer and npm. The first build needs network access for packages and Tauri packaging tools. The checked-in icon is ready to build. Regenerating it separately requires Python and Pillow.

Run `./build.ps1` from the project directory. The script checks tools, installs locked npm packages, validates TypeScript, runs lint and tests, builds release assets and bundles NSIS into release/. Add -DesktopTest for interactive Windows navigation testing. The optional `./tests/desktop.ps1 -ScanSource` uses Windows UI Automation in an unlocked desktop session and leaves a real snapshot of the UI source folder in local history.

Keep dist/ available before invoking cargo directly. The app embeds local frontend assets. There is no development server dependency.
