# Component → helper → spec

| Need | Use | Notes |
|---|---|---|
| Card | `glass::glass_card(p, rect, CARD_RADIUS, lit, hover)` | `lit` = orange rim + halo; max one per page |
| Nested row | `glass::flat_row(p, rect, header, hover)` | never a card inside a card |
| Primary button | `glass::solid_orange_button` + `layout_kit::button_label(.., ORANGE_LABEL, arrow)` | content-width (`button_width`), 34 px |
| Secondary button | glass pill + `button_label` | same height |
| Status pill | `layout_kit::pill(p, name, row, x_right, PillKind, text)` | centred in its row, text + 20 wide |
| Chip / filter | `viz::chip` | 30 px; selected = orange tint |
| Segmented control | `viz::segmented` | time ranges; returns rects for hit-testing |
| KPI | `viz::kpi_card` + `viz::kpi_height()` | all in a row share the height |
| Drive / disk / volume ring | `fx::volume_ring(p, c, r_outer, frac, tone_for(frac), label)` | the Volumes-page style; lit only for the page's key ring; sidebar r ≈ 16 without label |
| Ring-like chart frame | `fx::ring_frame` | halo + rim only (sunburst) |
| Clickable card hover | `fx::card_interaction` + `fx::card_hover_halo` | 0.15 s; after `glass_card`; unclipped painter; never buttons |
| Modal backdrop | `fx::BlurBackdrop::{update, paint}` | screenshot + worker-thread blur; falls back to a stronger dim |
| Page glow | `fx::ambient_backdrop_v2(window_painter, screen_rect, focus)` | once per frame, background layer, panels transparent |
| Selection checkbox | `fx::checkbox` (Off/On/Mixed) | 18 px; never the stock egui checkbox |
| Category chart | `viz::donut` + `viz::ramp` | hover via `donut_hit`; largest segment lit |
| Cleanup split | `viz::segmented_bar` | parts must sum to the total |
| Trend | `viz::line_chart` + `viz::nice_ticks` + `chart_hit` | last point lit; < 2 points → empty state text |
| Table | `viz::columns(row, [Col::Fixed/Flex..], 12, 12)` | same split for header and every row; numerics right-aligned mono; ellipsis only on real overflow |
| % column | `viz::change_bar` + `fmt_pct` | scale to the largest value in that table |
| Sizes | `viz::fmt_size / fmt_delta / fmt_pct` | keep the app's decimal GB/MB convention |
| Icon badge | `layout_kit::icon_badge` | centred on the text block it labels |
| Toggle | capsule 36 × 20, knob white, animated; on = orange | never the stock egui checkbox |
| Modal | see `DESIGN.md` §Modal | fixed 48 px header/footer, scrollable body, dimmed backdrop |
| Context menu | see `DESIGN.md` §Context menu | glass popover, 32 px items, destructive item separated and tinted |
| Sunburst | `arc_stroke` technique from `viz.rs` (strokes, not meshes) | add to `viz.rs` with a hit-test and rasterised tests before using on a page |
