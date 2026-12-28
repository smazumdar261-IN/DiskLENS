---
name: disklens-data-integrity
description: Prevents DiskLENS from showing numbers that contradict each other or aren't real (sizes, percentages, counts, free space, reclaimable space, history series). Use when building or changing any view that displays scan results, drive usage, cleanup totals, snapshots or charts, and when a screen "looks wrong" because the numbers don't add up.
---

# DiskLENS data integrity

A disk analyser that shows impossible numbers loses trust instantly. Polish never compensates for wrong data. These rules apply to every screen.

## Instructions
1. **One source of truth per metric.** If the same figure appears in several places (Home cleanup, History "reclaimable", the sidebar Cleanup badge, Overview totals), compute it once in the model and read it everywhere. If two views legitimately measure different things, give them different **names** and explain the difference in a tooltip.
2. **Parts must add up to totals** within a stated tolerance, and a breakdown of one drive can never exceed that drive's capacity. Use `viz::data_checks` (`breakdown_vs_capacity`, `parts_vs_total`, `same_metric`) where the page model is built: `debug_assert!` in debug builds, `log::warn!` in release. Never silently clamp or hide a failing check.
3. **Never invent or default a number.** Unknown → "n/a" or an explanatory empty state. No `0 B` placeholders next to real results, no "0 files" beside a populated breakdown, no sample data outside tests and design mocks.
4. **Label the scope.** Every size says what it measures: logical size (`st_size`) vs disk allocation (`st_blocks`), one drive vs all drives, which scan target, which time range.
5. **Series are per target.** Never plot or compare scans of different targets in one series (a `/tmp` 0 B scan next to `/home` 55 GB scans flattens everything). Hide empty (0 B) scans by default.
6. **Units are global.** Keep the app's current convention (decimal GB/MB in the UI today) everywhere; format with `viz::fmt_size / fmt_delta / fmt_pct`. Don't mix MiB and GB between pages.
7. **Derived KPIs come from the same rows the user can see** (e.g. "Top grower" = first row of the Expanding table).
8. **Tests encode the rule** using real numbers from screenshots or fixtures: write the failing test first, then fix the cause (not the symptom).

## Known contradictions seen in the app (re-check each; fix at the source)
| ID | Where | Observed |
|---|---|---|
| D1 | Home → Storage breakdown | "496.44 GB analysed" on a 124.90 GB drive |
| D2 | History → "Disk used" KPI | `0 B of 812.53 GB` (read the newest 0 B `/tmp` scan) |
| D3 | History → "Top grower" | "— no space increase" while the Expanding table shows Downloads +2.98 GB |
| D4 | "Reclaimable" | Home 6.36 GB · History 11.74 GB · (sidebar badge was 1.54 GB, later 6.36 GB) |
| D5 | Home footer | "0 files · 0 files/s" next to a full breakdown |
| D6 | History chart | all targets plotted together → flat 0 B line |
| D7 | History snapshots | 100 rows, mostly empty `/tmp` scans, no pagination |

Consistent in the latest Overview screenshot (keep it that way): files + folders = total items (1,439,022 + 69,355 = 1,508,377); row share = row size ÷ logical total (12.72 GB / 60.10 GB = 21.2 %).

## Report
In every UI task report: which checks were wired, which contradictions you found in real data, and what you changed at the source.
