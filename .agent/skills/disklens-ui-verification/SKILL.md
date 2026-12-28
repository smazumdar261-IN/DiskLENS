---
name: disklens-ui-verification
description: Verifies DiskLENS UI changes with lint, cargo test, the headless layout audit, an idle-repaint check and pixel measurements of screenshots against the design targets. Use after any UI change, before committing or reporting a UI task as done, and when someone says a screen "looks off".
---

# DiskLENS UI verification

"Looks fine to me" is not evidence here: the previous implementation round shipped overlays 3× too bright, rows hanging outside cards and a missing card, all visible only when measured. Verify with numbers.

## Instructions
Run these in order and **show the output** in your report.

1. **Lint:** `bash .agent/skills/disklens-ui-verification/scripts/lint-ui.sh src/ui`. ERRORs must be zero. WARNs need a one-line justification each.
2. **Static checks:** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` (if the repo already passes clippy; otherwise "no new warnings"), `cargo test`.
3. **Layout audit, per page and per width.** Every card is wrapped in `layout_kit::audit::card(..)`; each page has a headless test that runs at **1100, 1280, 1600 and 1920 px** wide:
   ```rust
   for w in [1100.0, 1280.0, 1600.0, 1920.0] {
       layout_kit::audit::begin();
       render_page_headless(w);               // existing headless render of that page
       let problems = layout_kit::audit::end();
       assert!(problems.is_empty(), "width {w}: {problems:#?}");
   }
   ```
   The audit fails on: text/rows leaving their card's padded area, overlapping text, single-line text off its slot's centre (> 1 px), body lines wider than 720 px, grid-row cards with different top/bottom, card gaps ≠ 14 px.
4. **Idle repaint:** run the page for ~1.2 s of frames, then one frame with no input and assert `repaint_delay == Duration::MAX` (recipe in `egui-030-pitfalls`).
5. **Screenshots:** run the app with the window at **1920 × 1013** and **1280 × 820**, capture each page. Don't crop or scale.
6. **Measure:** `python3 .agent/skills/disklens-ui-verification/scripts/probe.py shot.png X Y0 Y1 8` prints a vertical colour profile (needs Pillow). Use a card **away from the orange glow**, down its centre column from the top edge.

   | Check | Expected (±10 per channel) |
   |---|---|
   | card body | `#171717` |
   | top sheen | ≤ `#232323`, gone after ~40 px |
   | hairline | `#24`–`#2C` |
   | nested row | `#1F1F1F`; table header row `#272727` |
   | glow top-right / bottom-left | `#49230C` / `#331C0D` |
   | lit card rim | ≈ `#6C2B10`, **1 px**, then a smooth halo (no solid band) |

   If you read `#5B…` at a card top, an overlay is painted twice or uses the unmultiplied helper.
7. **Compare** with the reference preview named in the task (same size, same page), element by element: hierarchy, alignment, spacing, colour, icons.
8. **Report**: commands run + results, screenshots, measured values vs targets, and every place the real data contradicted the spec.

## Definition of done
Lint clean · tests green · audit clean at 4 widths · idle page requests no frames · pixel targets met · screenshots attached · no behaviour changed beyond the task.
