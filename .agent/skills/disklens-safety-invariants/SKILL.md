---
name: disklens-safety-invariants
description: Protects DiskLENS's privacy and safe-deletion promises (no network, no telemetry, confirm before delete, Trash only, mount boundaries, pkexec per action, no file-content reads outside the duplicate finder). Use when touching scanning, deletion, cleanup, Trash, duplicates, preview, file actions, privileges, dependencies, or any copy that makes a promise to the user.
---

# DiskLENS safety and privacy invariants

The app's own About page promises the following to users. They are **product requirements**, not marketing copy: code must keep them true, and any copy must stay accurate.

| Promise shown to users | Invariant in code |
|---|---|
| "Network: None. No network requests. Links open in your browser only when you click them." | No networking crate in the dependency tree for runtime features; links use the OS opener on an explicit click only. No update checks, no fonts or images fetched at runtime. |
| "Telemetry: None. No usage data and no crash reports are collected or sent." | No analytics/crash-report SDKs; logs stay local. |
| "Files are deleted only after you confirm in a dialog." | Every destructive path (context menu *Move to Trash*, Quick Preview *Move to Trash*, Cleanup *Reclaim*, duplicate removal) ends in an explicit confirmation dialog naming what will be removed and how much. Regenerable caches (Cleanup page) may be deleted **permanently only after that confirmation**, and the dialog says "Permanent"; everything else goes to the Trash. An orange primary may *open* the confirmation; the final irreversible button is error-tinted. |
| "Writes: its own settings and log files." | Nothing else is written, moved or renamed without a user action. *Rename…* is a user action with a confirm/cancel. |
| "File contents are read only to compare files when you run the duplicate finder." | Scanner, preview and treemap read **metadata only** (names, sizes, times, `st_size`/`st_blocks`). Directory preview lists names only. |
| "Needs administrator rights … you are asked each time via pkexec." | Privileged work goes through `pkexec` per action; never cache elevated state, never run the whole app as root. |
| Overview shows `-xdev enforced` and "single filesystem boundary" | The scan never crosses mount points unless the user opts in; the UI says which mode is active. |

## Instructions
1. Before changing any of the areas in the description, list which invariants your change could affect.
2. **Deletion = Trash, not unlink.** Use the FreeDesktop Trash specification path; permanent delete only as a separate, explicitly named action with its own confirmation. Never delete outside the selected scope; resolve and re-check the path at confirm time (it may have changed since the scan).
3. **Symlinks:** don't follow them when walking or deleting (verify this in the scanner code; don't assume).
4. **Destructive buttons are never primary orange.** Use the error-tint style, separate them from safe actions (divider in menus, right edge of the footer), and show them disabled with a reason when not allowed. A destructive action must be unreachable by keyboard Enter on a default-focused button.
5. **Dependencies check** (before merging a dependency change):
   ```bash
   cargo tree -e normal | grep -Ei 'reqwest|hyper|ureq|curl|isahc|attohttpc|surf|tungstenite|websocket|sentry|posthog' || echo "no network/telemetry crates"
   ```
   Review every hit: some transitive hits are benign (and must be justified in the PR), a runtime network feature is not.
6. **Copy audit:** if you change behaviour, update the user-facing promise text in the same commit; if you can't keep a promise true, say so and stop.
7. Add a test for each invariant you touch (e.g. delete without confirmation is impossible; scan with `-xdev` never yields entries from another device).

## Never
Add auto-update checks, "anonymous" usage stats, remote fonts/icons, or background network calls. Read file contents outside the duplicate finder. Delete without confirmation. Run the UI process elevated.
