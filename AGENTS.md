# AGENTS.md — DiskLENS

Always-on rules for any coding agent in this repo. Detailed, on-demand guidance lives in `.agent/skills/` (loaded when relevant) and the design contract in `DESIGN.md`.

## Project
DiskLENS is a Linux disk-space analyser and storage diagnostics tool. Rust, **egui/eframe 0.30** (immediate mode), GPL-3.0. No web view, no Electron. Do not upgrade egui, edition or toolchain as a side effect of a task.

## Commands
- Build: `cargo build` · Test: `cargo test` · Lint: `cargo clippy --all-targets` · Format: `cargo fmt`
- UI lint: `bash .agent/skills/disklens-ui-verification/scripts/lint-ui.sh src/ui`

## Skills (use by name when relevant)
| Skill | Use for |
|---|---|
| `disklens-glass-ui` | any visible UI change (design system, kit helpers) |
| `disklens-nonblocking-ui` | anti-freeze invariants, preventing 'Quit or Wait' popups, async workers, render loop caching |
| `egui-030-pitfalls` | painting, alpha, strokes, fonts, repaint, rendering tests |
| `disklens-ui-verification` | proving a UI change is correct (lint, audit, pixels) |
| `disklens-data-integrity` | any screen that shows numbers from scans |
| `disklens-safety-invariants` | scanning, deletion, Trash, privileges, dependencies, user-facing promises |

## Non-negotiables
1. **Privacy:** no network calls, no telemetry. Links open the browser only on explicit click.
2. **Safety:** deletion goes to the Trash after an explicit confirmation (regenerable caches may be removed permanently, only after a confirmation that says so). Never delete or rename without it.
3. **Non-blocking UI:** the GUI thread (`update()`) frame budget is < 16ms. Never run synchronous disk I/O, subprocesses (`smartctl`, `pkexec`), or bulk deletion on the UI thread. Any heavy operation must run in a background worker with MPSC channel polling to prevent Linux `_NET_WM_PING` "Application is not responding / Quit or Wait" dialogs.
4. **Honest data:** never show a number you didn't measure; numbers that appear in several places come from one source; fix contradictions at the source.
5. **One change at a time:** small commits that build and pass `cargo test`. Don't change behaviour that the task didn't mention.
6. **When the brief and the code disagree, stop and report.** Don't guess or silently reinterpret.

## Report format for every task
What changed per file · commands run and results · screenshots (UI tasks) · measured values vs targets · anything in real data or code that contradicted the task.
