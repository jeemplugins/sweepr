<p align="center">
  <img src="src-tauri/icons/128x128.png" width="96" alt="Sweepr icon" />
</p>

<h1 align="center">Sweepr</h1>

<p align="center">
  A safety-first disk cleaner for Windows, macOS, Linux, Android and iOS.<br/>
  Free up space without worrying about what gets deleted.
</p>

<p align="center">
  <a href="https://github.com/jeemplugins/sweepr/actions/workflows/security.yml"><img src="https://github.com/jeemplugins/sweepr/actions/workflows/security.yml/badge.svg" alt="security"></a>
  <a href="https://github.com/jeemplugins/sweepr/actions/workflows/ci.yml"><img src="https://github.com/jeemplugins/sweepr/actions/workflows/ci.yml/badge.svg" alt="ci"></a>
  <a href="https://github.com/jeemplugins/sweepr/actions/workflows/release.yml"><img src="https://github.com/jeemplugins/sweepr/actions/workflows/release.yml/badge.svg" alt="installers"></a>
</p>

---

## What it is

Sweepr finds temporary files, caches, large files and duplicates, and manages the apps that open at sign-in. It's one codebase: a Rust core does the work, and a Tauri 2 shell renders a small web UI in each platform's native WebView, so installers are around 10 MB.

**Why another cleaner?** Most cleaners are built to show a big number. Sweepr is built to make every delete safe to undo or safe to lose:

- It shows what it found before anything is removed.
- Large files and duplicates go to the Recycle Bin / Trash. They aren't deleted outright.
- Turning off a startup app never deletes it.
- A single safety layer (`core/src/safety.rs`) checks every delete, so a UI bug can't reach system folders.

## Features

| | Windows | macOS | Linux | Android | iOS |
|---|:-:|:-:|:-:|:-:|:-:|
| **Junk Cleaner**: temp files, app caches, logs, crash dumps, browser caches, Trash, recent-file lists | ✓ | ✓ | ✓ | own cache | own cache |
| **Large Files**: biggest files in any folder | ✓ | ✓ | ✓ | ✓ ¹ | — |
| **Duplicates**: byte-identical files, keeps at least one copy | ✓ | ✓ | ✓ | ✓ ¹ | — |
| **Startup Apps**: turn sign-in apps on or off | ✓ | ✓ ² | ✓ | — | — |
| **File Shredder**: overwrite, then delete | ✓ | ✓ | ✓ | ✓ ¹ | — |
| **Overview**: system, memory and drive space | ✓ | ✓ | ✓ | ✓ | partial |

¹ Only folders the user picks; Android doesn't let apps browse shared storage freely.<br/>
² Changes apply at the next login.

iOS restricts every app to its own container, so a system cleaner can only clear its own cache there. That's an Apple platform rule, not something the app can work around.

## Quick start

**You need:** [Rust](https://rustup.rs) (stable), Node.js 20+, and your platform's WebView SDK:

| OS | Install |
|---|---|
| Windows | Nothing extra. WebView2 ships with Windows 10/11. Install the "Desktop development with C++" workload from Visual Studio Build Tools. |
| macOS | `xcode-select --install` |
| Ubuntu / Debian | `sudo apt install libwebkit2gtk-4.1-dev librsvg2-dev build-essential` |

**Run it:**

```bash
npm install          # Tauri CLI
npm run setup        # UI dependencies
npm run dev          # opens the app with hot reload
```

**Build installers** (`.msi`/`.exe`, `.dmg`/`.app`, `.deb`/`.AppImage`/`.rpm`):

```bash
npm run build        # output: target/release/bundle/
```

**Only working on the UI?** `cd ui && npm run dev` and open http://localhost:5173. Outside the app it runs in *preview mode* with sample data and never touches your files.

## Mobile

Mobile builds use the same code. You need Android Studio + NDK for Android, or a Mac with Xcode for iOS ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)).

```bash
npm run android:init   # once: generates src-tauri/gen/android
npm run android:dev    # run on an emulator or device
npm run android:build  # signed APK/AAB (needs your keystore)

npm run ios:init       # once, macOS only
npm run ios:dev
npm run ios:build
```

On phones the UI swaps the sidebar for a bottom tab bar and hides features the OS doesn't allow.

## Using Sweepr

| Screen | What to do | What happens |
|---|---|---|
| Overview | Read your drive and memory use; click **Scan for junk** | Nothing is changed |
| Junk Cleaner | **Scan**, untick anything you want to keep, **Clean** | Files are deleted; folders are kept. Files changed in the last 24 h are skipped because apps may be using them |
| Large Files | **Choose folder**, set a minimum size, **Find**, tick files | Ticked files move to the Recycle Bin / Trash |
| Duplicates | **Choose folder**, **Find** | The oldest copy in each set is kept by default; Sweepr refuses to remove every copy, and re-checks each copy against a kept one just before removing it |
| Startup Apps | Flip a switch | Windows: same flag Task Manager uses. macOS: plist moved to `Disabled by Sweepr`. Linux: `Hidden=true` user override |
| File Shredder | **Choose files**, **Shred files** | Files are overwritten with random data, renamed, then deleted |

Long tasks show a progress dialog: press **Cancel** or <kbd>Esc</kbd> to stop. Files not yet processed are left alone, and the summary says how much was removed before you stopped. If you cancel while a file is being shredded, that one file may already be partly overwritten, and the summary names it.

> **Shredding on SSDs:** SSDs, phones and copy-on-write file systems (APFS, Btrfs) may keep old copies of data no matter what an app writes. For real protection, turn on full-disk encryption (BitLocker, FileVault, LUKS).

## How it's built

```
sweepr/
├── core/              Rust library: all logic, no UI (39 tests)
│   └── src/
│       ├── safety.rs  Scope checks every delete must pass
│       ├── junk.rs    Per-OS junk locations + scan/clean
│       ├── large.rs   Top-N largest files (min-heap)
│       ├── dupes.rs   size → 64 KiB BLAKE3 → full BLAKE3, in parallel
│       ├── startup.rs Registry / LaunchAgents / XDG autostart
│       ├── shred.rs   Overwrite, rename, delete
│       ├── ops.rs     User-chosen deletes (Trash or permanent)
│       └── system.rs  OS, CPU, memory, drives
├── src-tauri/         Tauri 2 app: async command wrappers, config, icons
├── ui/                Vite + TypeScript (no framework), ~9 KB gzipped JS
└── .github/workflows/ CI: Win/Mac/Linux tests + installers, Android/iOS compile checks
```

**Request flow:** UI (`ui/src/api.ts`) → `invoke()` → Tauri command (`src-tauri/src/lib.rs`) → runs on a background thread → `sweepr_core` → result or error message back to the UI. Each long command gets its own cancel flag, and **Cancel** reaches every running one, so it stops scans and deletes cleanly between files.

### The safety layer

Every junk, large-file and duplicate delete goes through `safety::Scope::check` (the shredder, which works on files you pick one by one, applies rules 2 to 4 and also refuses files with other hard-linked names):

1. **Must be inside the granted folder:** the junk location, or the folder you scanned. `..` tricks are resolved first.
2. **Never follows links:** walks don't follow symlinks or cross onto other drives (so `/proc` and network mounts are skipped), and deleting a link removes the link, not its target.
3. **Protected locations:** in folders you choose yourself, system paths (`C:\Windows`, `Program Files`, `/usr`, `/etc`, `/System`, …), drive roots and your home folder itself are refused.
4. **Files only:** folders are never deleted.

The duplicate rule ("keep at least one copy") is enforced in Rust too (`ops::validate_dupe_selections`), not only in the UI. Right before removing a copy, Rust hashes it again and compares it with a copy that's being kept; if either changed or vanished since the scan, the file is kept.

Junk categories never overlap: when one location sits inside another (Thumbnails inside App caches, for example), the outer category skips it, so unticking a category always keeps its files.

### Design decisions

| Decision | Why |
|---|---|
| Tauri over Flutter/Electron | One Rust core for 5 platforms; small installers; native file APIs; testable without a UI |
| No registry cleaner | Microsoft doesn't support registry cleaners and they can break Windows; leftover keys don't measurably slow it down |
| No "memory booster" | Operating systems use spare RAM as cache on purpose; forcing it free makes apps slower afterwards |
| No defragmenter | Windows already schedules it for hard drives, and it wears out SSDs for no benefit |
| No "recover deleted files" | Needs raw-disk access and file carving; tools like PhotoRec do it properly |
| No app locker / folder hider | Can't be made secure from a normal app; use OS encryption instead |
| Browser history/cookies not cleaned | Easy to add as an opt-in category, but it signs you out of every site, so it shouldn't be one click |

### Design system

White background, blue `#1D4ED8` for actions, cyan `#06B6D4` for accents and the brand gradient. All text meets WCAG AA contrast. Motion follows [animations.dev](https://animations.dev) rules: enter/exit animations ease out in 180–300 ms, only `transform` and `opacity` animate, and every animation is switched off under *Reduce motion*.

## Testing

```bash
npm test                              # Rust tests + UI type-check
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check                      # vulnerabilities, licences, sources (deny.toml)
```

The core tests use real temp folders to cover traversal attempts, symlink escapes, the 24-hour age rule, hard links, cancellation, XDG overrides and LaunchAgent round-trips. CI runs them on Windows, macOS and Linux, and compile-checks Android and iOS. A weekly security workflow checks Rust and npm dependencies for known vulnerabilities, enforces the licence policy (no GPL dependencies), and scans the GitHub workflows with zizmor. CodeQL runs through GitHub's default setup (repository settings, not a workflow file), only while the repository is public, because its licence doesn't cover private proprietary code.

## Troubleshooting

| Problem | Fix |
|---|---|
| Built app shows *"Could not connect to localhost"* | You ran `cargo build`, which makes a dev binary that expects the Vite server. Use `npm run build`. |
| Linux build: `webkit2gtk-4.1 not found` | Install the packages in [Quick start](#quick-start). |
| Linux: blank window under VMs / remote desktops | Run with `WEBKIT_DISABLE_DMABUF_RENDERER=1`. |
| Many files "skipped" while cleaning | Normal: they're in use or belong to another user. Close the app that owns them, or run as administrator for system temp folders. |
| macOS: Trash shows 0 bytes | Give Sweepr **Full Disk Access** in System Settings → Privacy & Security. |
| Windows: can't change an "all users" startup item | Those live in `HKLM` and need administrator rights. |

## Contributing

Contributions are welcome, and by submitting one you agree to the contribution terms in Section 5 of [LICENSE](LICENSE).

1. Add logic to `core/` with a test next to it; keep `src-tauri/` as thin wrappers.
2. Anything that deletes must go through `safety::Scope`. Add a test showing what it refuses.
3. Write UI text that says what happens, starting with a verb ("Move to Trash", not "OK"). Errors should say what happened and what to do next.
4. Any new animation needs its own `prefers-reduced-motion` rule.
5. Run `npm test` and clippy before opening a PR.

## Selling Sweepr Pro (Freemius)

Sweepr Pro is sold and licensed through [Freemius](https://freemius.com). Buyers get a licence key by email and enter it on the **Sweepr Pro** screen.

**How it works:** the app calls Freemius's licence-key endpoints directly (activate, validate, deactivate, report version). These need no secret key. The licence is re-checked at most once a day, and Pro keeps working offline for 30 days after the last successful check. The licence is saved in the app's config folder, readable only by the current user.

**Setup (once):**

1. In the Freemius dashboard, create an **App** product and a Pro plan. Under **Settings → License Keys**, turn on "show license keys to customers".
2. In this repo, open **Settings → Secrets and variables → Actions → Variables** and add:
   - `FREEMIUS_PRODUCT_ID`: your product ID
   - `FREEMIUS_PLAN_ID`: the Pro plan ID
3. Run **installers** (Actions → installers → Run workflow), or push a version tag such as `v0.3.0` that matches `src-tauri/tauri.conf.json`. Official builds now include the IDs; local builds pick them up from the same names prefixed with `SWEEPR_` (for example `SWEEPR_FREEMIUS_PRODUCT_ID=12345 npm run build`).

**Renewals and upgrades** open Freemius checkout with the customer's existing key (`/product/{id}/plan/{plan}/?license_key=…&pricing_id=…`), so they keep one licence instead of buying a second. Each install also reports its app version, device name and OS version to Freemius, only when one of them changes.

**Downloads for customers:** add the installers as *custom download links* in the Freemius dashboard. They must be publicly reachable, and release files in a private GitHub repo aren't, so host them on jeemplugins.com or a public releases-only repo.

**Testing purchases:** use the **Sandbox** link from **Plans → Get Checkout** in the Freemius dashboard with a test card. In-app sandbox tokens need the secret key, so they're intentionally not built into the app.

**Never put the Freemius secret key in the app or this repo.** Anything that needs it (upgrade links, webhooks) belongs on a server.

**Marking features as Pro:** check `licenseStatus().status.state === "pro"` in the UI, and the same status in Rust (`licensing::status(..).is_pro()`) before doing the work, so a modified UI can't unlock it.

**Testing without Freemius:** debug builds accept `SWEEPR_FREEMIUS_API_BASE=http://127.0.0.1:8765` to talk to a local mock server; release builds always use `https://api.freemius.com`.

## Security

Found a way to make Sweepr delete something it shouldn't? Please report it privately. See [SECURITY.md](SECURITY.md).

## License

Sweepr is **proprietary, source-available software**. Copyright © 2026 Jassim T Mohammad (Jeem Plugins). All rights reserved.

- **You may** use the free edition, buy a Pro licence, and read, build and audit the source code to evaluate it, check its security, or prepare a contribution.
- **You may not** redistribute it, publish modified versions, bypass licence checks, use the code in a competing product, or use it to train AI models.

The full terms are in [LICENSE](LICENSE). For other uses, contact jassim.mohammad@jeemplugins.com.

Third-party open-source components keep their own licences; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Copies distributed before 2 December 2026 under GPL-3.0 stay under that licence for the people who received them.
