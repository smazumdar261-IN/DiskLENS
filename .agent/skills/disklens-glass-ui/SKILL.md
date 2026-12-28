---
name: disklens-glass-ui
description: Builds or restyles any visible DiskLENS screen (Home, Overview, History, About, modals, context menus, sidebar) in the orange liquid-glass design system using the shared glass.rs, layout_kit.rs and viz.rs helpers. Use whenever you create or change UI drawing or layout in the egui app, even for a "small" visual tweak.
---

# DiskLENS glass UI

DiskLENS is a Linux disk-space analyser written in Rust with **egui/eframe 0.30** (immediate mode). Its look is **neutral charcoal + ONE orange accent + macOS-style liquid glass**. All visuals are built from three shared files. Never re-implement what they already provide.

| File | Provides |
|---|---|
| `glass.rs` | palette, absolute-alpha `with_alpha`, `glass_card`, `flat_row`, `solid_orange_button`, `soft_halo`, `ambient_backdrop`, gradients, `GAP`/`CARD_PAD_*`, `card_height`, `column_fill` |
| `layout_kit.rs` | type scale, text placement centred by measured height, `pill`, `button_label`, vector icons, **layout audit** |
| `viz.rs` | `ring_gauge`, `donut`, `line_chart`, `segmented_bar`, `kpi_card`, `chip`, `segmented`, table `columns`, size/delta formatters, `data_checks` |
| `fx.rs` | `ambient_backdrop_v2` (window-level glow), `volume_ring` / `ring_frame` (the Volumes ring style), `card_interaction` + `card_hover_halo` (clickable cards), `BlurBackdrop` (modal blur), `checkbox` |

Find them with `git ls-files | grep -E 'glass|layout_kit|viz'`. The design contract is in `DESIGN.md` at the repo root; read it first.

## When to use
- Adding, restyling or fixing any screen, card, table, chart, modal, menu, toggle, chip or button.
- Reviewing UI code written by someone else.

## When NOT to use
- Scanner, storage, SMART or filesystem logic with no drawing involved.
- Pure refactors that don't change pixels (still run the `disklens-ui-verification` skill).

## Instructions
1. **Read** `DESIGN.md`, then skim the three kit files' public API. See [references/tokens.md](references/tokens.md) and [references/components.md](references/components.md).
2. **Find the page's existing behaviour** (clicks, keyboard, data bindings) and list it. You are changing how things are drawn, not what they do, unless the task says so.
3. **Compose from the kit.** Pick the component from `components.md`; if none fits, extend the kit file (with a test) instead of drawing ad hoc in a page.
4. **Layout = measure, then paint.** Compute each card's natural height from measured content (`card_height(content_h)`); cards in a grid row share `row_height(..)`; the shorter column's last card absorbs `column_fill(..)`. Gap is always `glass::GAP` (14). Never hard-code a card height or a text y-position.
5. **Place all text through `layout_kit`** (`text_row_left/right`, `text_centered`, `text_block`, `button_label`, `pill`). No raw `painter.text(..)`, `ui.label(..)` or `RichText` on restyled pages: the audit cannot see them.
6. **Colour rules.** Translucent colours only via `glass::with_alpha`. One accent (orange). Categories use `viz::RAMP`, never a rainbow. Semantic colours (green OK/shrinking, red-tint error/full, amber warning) only for status. **At most one "lit" element per page.**
7. **Icons are vector** (`icon_badge`, `icon_arrow_ne`, existing icon set), never font glyphs like ✓ ⚠ ↗.
8. **Design every state**: hover (animated, 0.12 s), keyboard focus (2 px `border_focus` ring), disabled, loading, empty, error. Empty data shows a short explanation, never an empty axis or a `0 B` that isn't real.
9. **Wrap each card** in `layout_kit::audit::card(name, rect, glass::CARD_PAD_Y)` and run the audit (see `disklens-ui-verification`).
10. Report what you changed and anything in the real data that contradicted the spec (`disklens-data-integrity`).

## Hard rules (the ones that were broken before)
- `Color32::from_rgba_unmultiplied` for overlays makes them ~8× too bright (see `egui-030-pitfalls`).
- `circle_stroke` draws outside its radius: use `viz` rings.
- `RichText::strong()` does not embolden: use the semibold styles.
- No text or row may touch or cross its card's bottom edge (≥ 16 px padding).
- No paragraph wider than `MAX_LINE_W` (720 px); buttons are content-width, not full-bleed bars.
- Never request continuous repaints; an idle page must request none.
- **Glow is window-level.** Paint `fx::ambient_backdrop_v2` once on the background layer; panels have transparent frames; cards are 3.5 % glass tints (an opaque or milky card creates seams against the glow).
- **Rings** are `fx::volume_ring` (smooth gradient arc, head dot, rim, halo); never `circle_stroke`, never stamped circles.
- **Hover halo** (`fx::card_hover_halo`) only on clickable cards/tiles (≥ 48 px high), never on buttons.
- **Every modal** goes through `fx::BlurBackdrop`; the final irreversible button in a confirm dialog is error-tinted.
