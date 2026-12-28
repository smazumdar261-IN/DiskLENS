---
version: 2.1.0
name: DiskLENS-design-system
description: "A dark, high-density Linux storage-analytics interface built from neutral charcoal, ONE orange accent and macOS-style liquid glass. Surfaces are translucent white tints over #0F0F0F with a 1 px hairline, a specular top edge and a soft orange ambient glow behind the content. Orange (#F86102) marks actions and the single 'lit' element per screen; categories use an orange-to-grey ramp, never a rainbow. Layout is a bento grid with a 14 px gap, measured card heights, vertically centred text and vector icons. Supersedes 1.1.0 (blue/violet 'voltage' palette)."

colors:
  page: "#0F0F0F"
  track: "#2B2B2B"                 # idle bars, ring tracks, toggle-off
  accent: "#F86102"                # primary action, active state, lit element
  accent-hi: "#FF7A2A"             # top of orange gradients, hover
  accent-soft: "#FBC7A6"           # peach: focus ring, text on orange tint, ramp
  on-accent: "#FFFFFF"             # label on solid orange (3.1:1; flip to #1A0A00 for 6.2:1)
  text: "#F4F4F4"
  text-secondary: "#D0D0D0"
  text-muted: "#A0A0A0"            # about 6.9:1 on #161616
  success: "#6FD98A"
  warning: "#FFC66B"
  error: "#FF8F8A"
  pill-ok: { fill: "#234829", border: "#3C7A48", text: "#9BEAAE" }
  pill-error: { fill: "#4C2A2A", border: "#8A4A4A", text: "#FFB0AC" }
  pill-warn: { fill: "#4A4420", border: "#85792F", text: "#EBDF92" }
  pill-accent: { fill: "rgba(248,97,2,0.18)", border: "rgba(248,97,2,0.5)", text: "#FBC7A6" }
  category-ramp: ["#F86102", "#FF9A5C", "#FBC7A6", "#E8E8E8", "#9A9A9A", "#6A6A6A", "#3E3E3E"]

material:                          # absolute alphas, white over the backdrop; never tune per card
  body-tint: 0.035
  top-sheen: 0.05                  # fades to 0 within 40 px (never proportional to card height)
  top-sheen-max-height: 40
  hairline: 0.09                   # hover 0.14 (egui renders 1 px lines at ~70% coverage)
  specular-line: 0.18
  nested-row: 0.035
  table-header-row: 0.07
  ambient-glow: { top-right: 0.26, bottom-left: 0.16, centre-peach: 0.05 }
  lit-rim: 0.75                    # orange rim on the one lit card
  lit-halo: 0.16                   # spread 36 px
  shadow: 0.22                     # spread 26 px, offset 3 px

typography:                        # one geometric sans (semibold weight required) + monospace
  hero-title:   { size: 28, weight: 600 }
  number:       { size: 30, weight: 600, family: "mono for values" }
  card-title:   { size: 16, weight: 600 }
  item-title:   { size: 14, weight: 600 }
  button:       { size: 13, weight: 600 }
  pill:         { size: 11.5, weight: 600 }
  eyebrow:      { size: 11, weight: 600, case: "upper", tracking: 0.9 }
  body:         { size: 13, weight: 400, color: "text-secondary" }
  caption:      { size: 12, weight: 400, color: "text-muted" }
  mono:         { size: 12, weight: 400 }
  max-line-width: 720

rounded:
  card: 18
  modal: 20
  row-and-button: "11 - 12"
  pill: "height / 2"
  tab-capsule: 16

spacing:
  gap: 14                          # between ALL cards, every direction, every page
  card-padding-x: 18
  card-padding-y: 16               # content never closer than this to the bottom edge
  page-gutter: 16
  content-max-width: 1180          # pages; tables scroll horizontally below 900
  eyebrow-to-title: 6
  title-to-content: 12
  icon-to-text: 12

sizes:
  pill-height: 22
  button-height: 34
  chip-height: 30
  segmented-height: 34
  badge: 22
  toggle: { width: 36, height: 20 }
  kpi-card-height: 126
  table-row: 40
  table-header: 32
  table-row-two-line: 58
  menu-item: 32
  sidebar-width: 216

motion:
  hover: "0.12s animate_bool"
  tab-indicator: "0.18s slide"
  page-reveal: "fade + scale 0.985 to 1 over ~0.5s, 40ms stagger; skip when reduced motion"
  repaint: "only while an animation value is changing; an idle page requests zero frames"

modal_dimensions:
  width: { default: 720, min: 520, max: 760 }
  height: { default: 540, min: 440, max: 600 }
  header: 48
  footer: 48
  rail: 160                        # settings modal category rail

rules:
  - "Exactly one accent (orange). Categories use the orange-to-grey ramp. Semantic colours only for status."
  - "At most one 'lit' (glowing) element per screen."
  - "Translucent colours use absolute alpha built as premultiplied rgb*a (never from_rgba_unmultiplied)."
  - "Card heights come from measured content; cards in a row share top and bottom; the shorter column's last card absorbs the difference."
  - "All gaps are 14 px. Card padding is 18 x 16. Content never touches a card edge."
  - "Single-line text is vertically centred in its row/pill/button/tab by measured height; pills, buttons and tabs are centred on both axes."
  - "Headers look like headers: 16 px semibold titles under 11 px uppercase tracked eyebrows; list-item titles 14 px semibold; body 13 px regular."
  - "No paragraph wider than 720 px. Buttons are content-width, never full-bleed bars (except sidebar 'New scan')."
  - "Icons are vector drawings, never font glyphs. Never use the stock egui checkbox: use the 36x20 capsule toggle."
  - "Destructive actions are never solid orange: error-tinted, separated from safe actions, behind a confirmation. An orange primary may open a confirmation; the final irreversible button is error-tinted."
  - "The glow is painted once per frame on the window-level background layer; panels are transparent; cards are 3.5% glass tints so the glow shows through (no opaque or milky cards, no clipped glow)."
  - "Rings use the volume-ring style: halo, thin rim, dark inner ring, gradient arc (dark tail to bright head), white head dot, centred label. Critical (>= 90%) is red-tint."
  - "Clickable cards (>= 48 px high) get the concentric orange hover halo over 0.15 s; buttons never do."
  - "Every modal sits on a blurred, dimmed backdrop (screenshot + worker-thread blur; fallback: stronger dim)."
  - "Every number shown is measured; the same metric has one source across all views; parts add up to totals."
  - "Design every state: hover, focus (2 px peach ring), disabled, loading, empty, error."
---

# DiskLENS Design System 2.0

## 1. What changed from 1.1.0, and why this file replaces it
Version 1.1.0 described a **blue/violet "voltage" theme**: canvas `#0B0F19`, five neon accents, 8-10 px radii, 24 px margins, 10-15 px type, and a settings-modal focus. The product has moved to **neutral charcoal + one orange accent + liquid glass**, and several rules in 1.1.0 now contradict the shipped screens (blue active states, rainbow categories, card radii, spacing, type sizes). An agent following 1.1.0 would rebuild the old look. Kept from 1.1.0: the capsule toggle (restyled), segmented pills (restyled), the modal anatomy (restyled), "never clip text", clamp widths to the available width, scrollable content in `ScrollArea`.

## 2. Principles
1. **Calm density.** Many numbers, little ornament. Hierarchy comes from size, weight and spacing, not from colour.
2. **One thing is lit.** Orange attracts the eye; so it is used for the primary action, the active state and the single key data point on a screen.
3. **Honest numbers.** The interface never shows a figure it didn't measure, and never shows two figures that disagree.
4. **Native and quiet.** Pure Rust/egui. An idle screen costs zero frames.
5. **Safe by construction.** Destructive actions look different, sit apart and always confirm.

## 3. Material and depth
Egui has no backdrop blur, so glass is built in layers (bottom to top): halo/shadow (outside the card only, one gradient mesh) → body tint (white 3.5 %, so the ambient glow shows through) → top sheen (5 %, ≤ 40 px) → 1 px hairline → 1 px specular edge fading at both corners → inner bottom shade. Measured on `#0F0F0F`: body `#171717`, sheen ≤ `#232323`, hairline pixel `#24-#2C`, specular ≈ `#48`. Ambient glow is painted **once per page, first**: `#49230C` top-right, `#331C0D` bottom-left. Nested rows are flat (white 3.5 %), never glass-on-glass.

## 4. Layout
- **Bento grid**, 14 px gap. Columns are fractions of the content width (e.g. 2:1, 5:7, 1:1); below 1100 px they stack in the same order.
- **Measure, then paint.** Heights = measured content + padding. Rows of cards share `max(heights)`; columns end together.
- **Tables:** one column split (`Fixed`/`Flex`) used for the header and every row; numerics right-aligned monospace; text truncates with an ellipsis only on real overflow, full value in a tooltip.
- **Sidebar:** one glass panel, padding 14, brand row 44, 36 px nav rows, 16 px icons in a 28 px column; active item = orange gradient pill; disk card with the ring gauge at the bottom.

## 5. Typography
Hero 28 semibold · number 30 (mono) · card title 16 semibold · item title 14 semibold · button 13 semibold · pill 11.5 semibold · eyebrow 11 caps tracked · body 13 · caption 12 muted · mono 12. A real **semibold font file** is required (egui's `strong()` only changes colour). Headers: *eyebrow (muted caps) → title (white semibold) → content*.

## 6. Components
- **Card (glass):** radius 18, padding 18 × 16. `lit` variant = 1 px orange rim + soft orange halo (one per page).
- **KPI card:** 126 px high: 30 px icon tile + eyebrow; value (mono 26); caption. All KPI cards in a row are identical in height.
- **Buttons:** primary = solid orange gradient + specular top, white label, content-width, 34 px. Secondary = glass pill. Destructive = error tint, never orange. Labels with ↗ centre label and arrow as one group.
- **Pills:** 22 px, text + 20 wide, label centred; ok / error / warn / accent. **Chips:** 30 px, selected = orange tint.
- **Segmented control:** 34 px capsule, 28 px items, active = orange tint with ring. Time ranges, quick ranges, view toggles.
- **Capsule toggle:** 36 × 20; off track `#2B2B2B`, on track orange, white knob animated.
- **Charts:** ring gauge (progress), donut / sunburst (categories, orange ramp, hover thickens, largest or selected segment lit), segmented bar (parts of a total), trend line (orange line, orange area fading to 0, grid white 7 %, last point lit with value label), empty state text when data is insufficient.
- **Volume ring:** layers bottom to top: faint concentric halo discs, 3 px light rim, thin dark inner ring, 12 px gradient arc from 12 o'clock (dark tail to bright head, round caps), glowing white head dot, centred label (big % + small caps). Orange normally, red-tint at 90% or more. Sidebar version r = 16 without label. Sunburst and other ring-like charts use halo + rim only.
- **Hover halo (clickable cards):** wide faint halo (28 px) + tight bright halo (12 px) + 2 px orange rim, animated 0.15 s, keyboard focus counts as hover; never on buttons, rows or disabled cards.
- **Checkbox:** 18 px rounded square, off = dark with hairline, on/mixed = orange with a vector check/dash; tri-state for group headers.
- **Alert banner:** glass tinted with the error colour, 10 px dot with halo, bold message + muted detail + action button on the right; only when a threshold is crossed.
- **Icon badges:** 22 px round, vector glyph, centred on the text block they label.

### Modal (settings, preview, confirmations)
Centred glass panel, radius 20, on a **blurred, dimmed backdrop** (screenshot blurred ≈ 14 px, dim 32 %; stronger dim + frosted veil if the backend can't capture). The modal body stays **near-opaque** (`#151515` at ≈ 96 %) so text is legible. Fixed 48 px header (title, close) and 48 px footer (actions); the body is a `ScrollArea` and **fills the available height**; no large empty regions. Footer order: neutral actions left/centre, **destructive action rightmost-but-one with the primary last**; destructive is error-tinted.
- **Settings modal:** 720 × 540, 160 px category rail, 16 px inner padding.
- **Quick Preview (file/folder):** 720 × 540; left column 40 % (name, full path, type, size, modified), right column 60 % (directory contents: icon, name, size; first 50 items, then "and N more"; scrolls). Footer: `Close` · `Open Folder`/`Open File` (label matches the type) · `Show in Folder` · `Rename…` · `Move to Trash` (error tint, confirm dialog).

### Context menu
Glass popover radius 12, padding 6, min width 200, item height 32, 16 px icon + 12 gap + label, optional mono shortcut right-aligned; hover fill white 7 %; keyboard: ↑/↓/Enter/Esc. Group safe actions (*Copy Path · Open in File Manager · Open Terminal*), then a divider, then the destructive *Move to Trash* (error tint).

## 7. Page patterns
- **Home:** alert banner (≥ 90 % full) → Main Drive (lit ring) | Scan → Storage breakdown (donut + list) | Cleanup + Largest files → status strip.
- **Overview:** left, sunburst card (centre label: root name + size; inner ring = top-level folders, outer ring = children, orange ramp by size rank, unexplored remainder in neutral grey, hover tooltip; the selected/largest segment lit). Right, four equal KPI cards (Logical usage `st_size`; Disk footprint `st_blocks`; Indexed objects; Mount & boundaries `-xdev`) with mono identifier chips as captions. Toolbar: segmented tabs (`All Items (n)` · `Folders` · `Files` · `File Types`), search field, list/grid toggle; buttons `Treemap` and `Open in File Manager` top-right. Table: `Name (icon tile + name + path caption) | Size ▼ | Relative size (change bar + %) | Items | Modified | Category pill | Actions (preview, more)`, row 58 px, header 36 px, sort headers show a vector caret and the active one is orange-tinted, selected row = orange tint. Folder icons are neutral glass tiles with peach glyphs (no per-folder rainbow).
- **History:** header + range control → five KPI cards → trend chart (target chips, one series per target) | compare card → Expanding | Shrinking tables → snapshots table (filters, "Hide empty scans" on by default, pagination).
- **About:** hero header, five tabs (Overview · What's new · System · Support · Legal), 2:1 bento on Overview, equal-height rows elsewhere.
- **Any new page:** pick the pattern closest to it; one lit element; every number sourced once.

## 8. Motion and accessibility
Hover 0.12 s; tab indicator slide 0.18 s; page reveal ~0.5 s (skipped when `animation_time == 0`). Repaint only while animating. Keyboard: ←/→ and number keys switch tabs, Esc closes modals and menus, Tab order follows visual order, 2 px peach focus ring on every interactive element, `widget_info` on custom-painted controls. Body text ≥ 4.5 : 1; colour is never the only signal (pills carry text, deltas carry ▲/▼ and sign).

## 9. Implementation map and status
| Spec area | Where | Status |
|---|---|---|
| Material, gradients, cards, buttons, spacing constants | `glass.rs` | implemented, rasterised pixel tests |
| Type scale, centring, pills, icons, layout audit | `layout_kit.rs` | implemented, tests |
| Rings, donut, line chart, KPI, chips, segmented, table columns, formatters, data checks | `viz.rs` | implemented, rasterised tests |
| Window-level ambient glow, volume ring, hover halo, modal blur, checkbox | `fx.rs` | implemented, rasterised pixel tests (blur backend support unverified in-app) |
| Volumes and Cleanup pages | `DiskLENS_FX_Volumes_Cleanup_Brief.md` | specified, not yet built |
| Sunburst, context menu, Overview page, Quick Preview | this document | specified; Overview implemented by the team, unreviewed |
| Home / History / About pages | briefs + preview artifacts | specified; implementation in progress |
