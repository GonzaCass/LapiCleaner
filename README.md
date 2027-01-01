**English** | [Español](README.es.md)

# LapiCleaner

Lightweight, portable Windows system cleaning, optimization, and maintenance utility written in **Rust** (under 3 MB, no background service).

![LapiCleaner](docs/screenshot.png)

## Modes

- **Easy Mode**: select what to include via checkboxes (*Windows Junk*, *Windows Updates*, *Recycle Bin*, *Browser Cache*, *Apps & Games*, *Work & Office*, *Cookies & History*, *Registry*, and *Free RAM*), inspect **the exact list of files and sizes to be removed** before cleaning, and execute in one click.
- **Open programs**: the scan names the programs holding files, and a checkbox lets you pick which ones to close before cleaning. The result shows what was left and who was using it.
- **Pro Mode**: unlocks the complete 10-tool maintenance suite.
- **Built-in `?` technical guide**: every section and card includes a `?` button detailing the underlying Win32 APIs, target paths, registry keys, and safety guarantees.

## Features

- **Deep Cleaner**: Windows temporary files, native Recycle Bin (`SHEmptyRecycleBinW`), BSOD/CrashDumps, thumbnail & icon caches, Windows logs (preserving `PFRO.log`), WER, DirectX Shader Cache, Windows Defender scan history/logs, Microsoft Store/Winget/WebView2 caches, **deep Windows Update cleanup** (service-aware `SoftwareDistribution\Download` & `DeliveryOptimization` pause/clean/restart, `DISM /StartComponentCleanup /ResetBase` for WinSxS, optional `Windows.old` / `$WINDOWS.~BT`, unused superseded OEM drivers via `pnputil`, extracted `C:\NVIDIA` & `C:\AMD` driver installers), browsers (Chrome, Edge, Brave, Firefox, Opera, Opera GX, Vivaldi) with **SQLite `VACUUM`** compaction, **work & office apps** (Microsoft Office, Classic/New Outlook, Classic/New Teams, Amazon WorkSpaces, WhatsApp Desktop, Slack, Zoom, OneDrive logs, Adobe, Notion, Telegram, Webex — preserving emails, chats, and sessions), apps/gaming caches (Discord, Spotify, Steam, Epic, NVIDIA/AMD shader cache, VS Code), and developer caches (npm, pip, NuGet, Yarn, pnpm, uv, Go).
- **Registry Cleaner with automatic `.reg` backup**: scans 8 categories of orphaned references and exports a `.reg` backup before applying changes, with 1-click restore.
- **RAM, Processes & Power Plans**: trims background process working sets (`EmptyWorkingSet`) without closing running applications, process monitor, Windows Power Plan switcher (`powercfg`), and native maintenance utilities (Flush DNS, Winsock Reset, DISM, WinSxS cleanup, Winget).
- **Virtual Memory (Paging) & Hibernation**: inspect and configure `pagefile.sys`, toggle hibernation (`hiberfil.sys`), control Windows Memory Compression, and toggle `ClearPageFileAtShutdown`.
- **Defragmentation & SSD TRIM**: automatically detects **NVMe/SSD** vs **HDD** drives — runs **Re-TRIM** on SSDs (avoiding unnecessary wear) and analysis/defragmentation on mechanical HDDs.
- **Startup & Services Manager**: reversibly enable/disable startup entries (`StartupApproved\Run`) and control Windows services while protecting critical system services.
- **Disk Analyzer & Duplicate Finder**: breakdown by file type, largest folders/files, and 3-stage parallel exact duplicate detection using **BLAKE3** hashing.
- **Software Uninstaller**: Win32 installed programs and removable Microsoft Store (`AppX`) packages.
- **Privacy Tweaks & Secure Shredder**: Windows privacy switches, multi-pass file shredding (1-pass zero, 3-pass DoD 5220.22-M, or 7-pass with MFT rename), and safe free-space wiping.
- **Automatic Updates**: checks GitHub Releases on startup and, in one click, downloads the new installer and applies it silently; LapiCleaner reopens by itself.

## Download

Download the installer `LapiCleaner-Setup-1.6.0.exe` from [Releases](https://github.com/GonzaCass/LapiCleaner/releases/latest). It installs per user into `%LOCALAPPDATA%\Programs\LapiCleaner` without admin rights and uninstalls from Windows Settings. A portable `LapiCleaner-1.6.0-portable-windows-x64.exe` is also available.

- **Requirements**: Windows 10 / 11 (x64) with WebView2 (pre-installed on Windows).
- For elevated operations (Paging, TRIM/Defrag, HKLM Registry, Services), use the in-app **Administrator Mode** button.

## Android

LapiCleaner for Android (8.0 or newer) lives in [`android/`](android). Download `LapiCleaner-1.6.0-android.apk` from [Releases](https://github.com/GonzaCass/LapiCleaner/releases/latest) and open it on the phone. It shares the React interface and never deletes anything before showing it to you.

- **Clean**: temporary files, cut-off downloads, thumbnails, viewed WhatsApp statuses, empty folders, APK installers and the photo trash.
- **App cache**: empties the cache of the apps you pick. Without root, Android only allows this from each app's settings page, so an optional accessibility service opens those pages and taps "Clear cache" for you, with a Stop button always visible. The space freed is measured, not estimated.
- **Databases**: compacts SQLite databases in shared storage. Damaged or in-use databases are left untouched.
- **Files and apps**: largest files, exact duplicates, size and last use of each app, and uninstalling.

Android does not let any app open another app's private data without root, so those databases cannot be compacted.

```bash
cd android
./gradlew assembleRelease
```

It needs JDK 17 and the Android SDK. Without `android/keystore.properties` the APK is signed with your debug key.

## Build from source

```powershell
cargo build --release
```

The optimized standalone executable is written to `target/release/lapicleaner.exe`.

The interface is built with React and Tailwind from `web/`. Its output is committed, so Node is only needed to change it: `cd web && npm install && npm run build`.
