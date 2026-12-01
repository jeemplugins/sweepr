# Security Policy

Sweepr deletes files, so a bug in how it decides *what* to delete is a security issue, not just a functional one. Thank you for helping keep its users' data safe.

## Supported versions

| Version | Supported |
|---|:-:|
| 0.1.x (latest release) | ✅ |
| Older builds, unreleased branches | ❌ |

Fixes are released as a new version. Please update to the latest release before reporting.

## Reporting a vulnerability

**Please don't open a public issue, discussion or pull request for security problems.**

Report privately using either option:

1. **GitHub (preferred):** go to the repository's **Security** tab → **Report a vulnerability**. This opens a private advisory only the maintainers can see.
2. **Email:** jassim.mohammad@jeemplugins.com with the subject `[Sweepr security]`.

Include as much of this as you can:

- Sweepr version and operating system (e.g. 0.1.0 on Windows 11 23H2)
- What an attacker can do and what they need first (a local account? a crafted file or folder? a malicious app already installed?)
- Steps to reproduce, ideally a folder layout or script we can run in a test VM
- Whether you've seen it delete or change data outside what the user selected

Please test only on systems and data you own, and don't access, delete or change other people's data.

## What happens next

| Step | Target time |
|---|---|
| We confirm we received your report | 3 business days |
| We confirm whether it's a vulnerability and how severe it is | 10 business days |
| Fix released for critical/high issues | 30 days |
| Fix released for other issues | 90 days |

We'll keep you updated, agree a disclosure date with you, and credit you in the release notes and advisory unless you'd rather stay anonymous. If a fix will take longer than these targets, we'll tell you why and when to expect it.

We don't currently offer a paid bug bounty.

## Scope

### In scope: please report

- **Deleting outside the chosen scope:** any way to make Junk Cleaner, Large Files, Duplicates or the Shredder remove, overwrite or move a file outside the folder or junk location it was given. This includes path traversal (`..`), symlinks, junctions, hard links, mount points, case or Unicode tricks, and race conditions (TOCTOU) between scan and delete.
- **Bypassing protected locations:** deleting from system folders (`C:\Windows`, `Program Files`, `/usr`, `/etc`, `/System`, …), a drive root or the home folder itself.
- **Removing every copy of a duplicate** despite the keep-one rule.
- **Startup manager abuse:** making Sweepr write a startup entry that runs a program, or changing entries other than the one selected.
- **Privilege escalation:** using Sweepr, its installer or uninstaller to gain rights the user didn't already have (e.g. DLL search-order hijacking or writable install paths).
- **App/WebView issues:** script injection through file names or paths shown in the UI, Content-Security-Policy bypasses, or calling Tauri commands from content that isn't the app's own UI.
- **Supply chain:** compromised or vulnerable dependencies that are reachable in Sweepr, or tampering with the build and release workflow.

### Out of scope

- An attacker who already has admin/root rights, or can already write to Sweepr's install folder.
- **Data recovery after shredding on SSDs, phones or copy-on-write file systems** (APFS, Btrfs). This is a documented limitation of overwriting, not a vulnerability; use full-disk encryption.
- Files Sweepr *skips* (locked or in use). Skipping is intended.
- Warnings from Windows SmartScreen or macOS Gatekeeper because releases aren't code-signed yet.
- Automated scanner output with no demonstrated impact, missing best-practice headers, or social engineering.
- Denial of service that only slows down or stops a scan the user started (it can be cancelled).

## How Sweepr protects users

Useful context when looking for issues:

- Every delete passes `safety::Scope::check` in `core/src/safety.rs`: the path is resolved without following the final symlink, must sit strictly inside the granted root, can't be a folder, and (for folders the user picks) can't be in a protected system location.
- Directory walks never follow symlinks and stay on one file system.
- The keep-one-copy rule for duplicates is enforced in Rust (`core/src/ops.rs`), not only in the UI.
- Text from the file system is only inserted into the UI with `textContent`, never as HTML.
- The app ships a strict Content-Security-Policy, and the WebView can only call Sweepr's own commands plus the file-picker and dialog permissions in `src-tauri/capabilities/default.json`.

Tests covering these rules live next to the code in `core/src/`. A report that comes with a failing test is the fastest to fix.
