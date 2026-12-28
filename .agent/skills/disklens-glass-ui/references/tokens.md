# Tokens (dark theme)

Source of truth is `DESIGN.md`; values below are what `glass.rs` / `layout_kit.rs` implement.

## Colour
| Token | Value |
|---|---|
| page | `#0F0F0F` |
| idle / track | `#2B2B2B` |
| accent `ORANGE` | `#F86102` · hi `#FF7A2A` · peach `#FBC7A6` (focus ring, soft text on orange tint) |
| text / secondary / muted | `#F4F4F4` / `#D0D0D0` / `#A0A0A0` (muted ≈ 6.9 : 1 on `#161616`) |
| OK pill | fill `#234829` · border `#3C7A48` · text `#9BEAAE` |
| Error pill | `#4C2A2A` · `#8A4A4A` · `#FFB0AC` |
| Warn pill | `#4A4420` · `#85792F` · `#EBDF92` |
| Orange pill | orange @18 % · @50 % border · `#FBC7A6` text |
| Label on solid orange | `ORANGE_LABEL` (white, matches the approved preview; ≈ 3.1 : 1; one constant to flip to `#1A0A00`) |
| Category ramp `RAMP` | `#F86102 #FF9A5C #FBC7A6 #E8E8E8 #9A9A9A #6A6A6A #3E3E3E` |

## Material (absolute alphas; never tune per card)
body tint white **3.5 %** · top sheen **5 %** fading within ≤ **40 px** · hairline **9 %** (hover 14 %; egui draws 1 px lines at ~70 % coverage) · specular line **18 %** · nested row **3.5 %** · table header row **7 %** · ambient glow **26 % / 16 % / 5 %**.

Expected pixels over a neutral `#0F0F0F`: body `#171717`, sheen ≤ `#232323`, hairline pixel `#24`–`#2C`, specular ≈ `#48`, glow `#49230C` (top-right) / `#331C0D` (bottom-left). If you measure `#5B` at a card top you are painting a layer twice or using the unmultiplied helper.

## Geometry
`GAP 14` · card padding `18 × 16` · card radius `18` · rows/buttons `11–12` · pills `h/2` · pill 22 high · button 34 high · badge 22 px · table row 40 / header 32 · KPI card 126 high · max paragraph 720.

## Type scale (the only allowed styles)
`HERO_TITLE 28 sb` · `NUMBER 30 sb` · `TITLE 16 sb` · `ITEM 14 sb` · `BUTTON 13 sb` · `PILL 11.5 sb` · `EYEBROW 11 sb caps +0.9 tracking` · `BODY 13` · `CAPTION 12` · `MONO 12`.
Semibold needs a real font file registered once with `layout_kit::add_semibold` before `ctx.set_fonts`.
