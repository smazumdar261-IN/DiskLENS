---
name: egui-030-pitfalls
description: Verified egui/eframe 0.30 behaviours and traps that affect rendering, text, strokes, fonts, repaint policy and headless testing in the DiskLENS app. Use when writing or debugging egui painting code, colours with alpha, rings/arcs, fonts, animations, or tests that render shapes.
---

# egui 0.30 pitfalls (verified)

Every item below was reproduced in a test harness against `egui = 0.30.0`. Do **not** upgrade egui as part of a UI task. Details and the test recipe are in [references/verified-facts.md](references/verified-facts.md).

## Instructions
1. Before writing paint code that uses alpha, strokes of closed shapes, bold text or fonts, read the table below.
2. When something renders "too bright / too thick / misplaced", **measure** it (rasterise in a test, or sample a screenshot with `.agent/skills/disklens-ui-verification/scripts/probe.py`) instead of guessing.
3. If you discover a new behaviour, add it to `references/verified-facts.md` with the test that proves it.

## Traps
| Trap | Reality (0.30) | Do this |
|---|---|---|
| `Color32::from_rgba_unmultiplied(255,255,255,9)` | becomes `(53,53,53,9)`: premultiplied in **gamma space**, then blends ~8× too bright | `glass::with_alpha` (builds `rgb × a, a` directly, like CSS `rgba()`) |
| `painter.circle_stroke(c, r, stroke)` | stroke is drawn **outside** r (ring spans r … r + width) | rings/tracks from `viz::ring_gauge` / `ring_stroke` (almost-closed arc) |
| `rect_stroke`, `Shape::line` | centred on the path; a 1 px hairline renders at ≈ 70 % coverage | compensate alpha (kit constants do); inset rect by 0.5 px for card borders |
| `RichText::strong()` | changes colour only, does **not** embolden | register a semibold font (`layout_kit::add_semibold`) and use the type styles |
| `ctx.fonts(..).definitions()` | does not exist in 0.30 | extend your own `FontDefinitions` where the app builds them, before `ctx.set_fonts` |
| `FontFamily::Name("semibold")` not registered | panics at layout time | `layout_kit` falls back to a 0.5 px overdraw if not installed; install it for real |
| `ScrollArea::id_source` | renamed | `.id_salt(..)` |
| `painter.galley(pos, galley)` | needs a 3rd arg | `painter.galley(pos, galley, fallback_color)` |
| Continuous `ctx.request_repaint()` | burns CPU while idle | only while an animation value is changing; egui's `animate_*_with_time` already does this |
| Mesh vertex colours | premultiplied, interpolated in gamma space | gradients to transparent must end in `with_alpha(c, 0.0)` |
| Shared triangle edges in a test rasteriser | pixel centres on an edge are blended twice | sample a hair off-centre (see recipe) |

## Idle-repaint proof (use it)
After the last animation frame, one more frame with no input must report `viewport_output[&ViewportId::ROOT].repaint_delay == Duration::MAX`.
