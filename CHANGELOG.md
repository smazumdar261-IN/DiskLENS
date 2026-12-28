# Changelog

All notable changes to **DiskLens** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [0.2.0-rel] - 2026-11-07

### Added
- **S.M.A.R.T. Drive Health & Storage Diagnostics**: Complete hardware health dashboard with asynchronous device inspection, live drive temperatures, wear & health indicators, short self-tests, SSD block TRIM (`fstrim`), and Btrfs subvolume diagnostics.
- **Storage Volumes Dashboard V2**: Interactive multi-volume overview with live ring gauges, filesystem detection, mount point search & filtering ("Filter by name or license...", filter by filesystem type), and needs-attention diagnostics.
- **Storage History & Snapshot Growth**: Historical timeline tracking, KPI metrics, interactive growth charts with nice ticks, custom date range picker, and folder-level snapshot comparison (`A → B` diffing).
- **Deep Safe Trash & Cache Cleaning**: Deep system cache scanner, regenerable cache identification, non-blocking asynchronous trashing, and safe confirmation dialogs with error badges.
- **High-Performance Duplicate Finder**: Parallel metadata size bucketing, chunked SHA-256 hash detection, size-ranked duplicate groups visualization, and batch selection.
- **Scanned Directory Overview & Drill-down**: Scoped breadcrumb drill-down, file bloat diagnostic inspector, vim-style keyboard navigation (`j`/`k`/`/`), and quick preview modal.
- **Direct Root & OS SSD Scanning**: Quick targets access to scan root filesystem and default system SSD beyond home directory boundary.
- **Anti-Freeze Non-Blocking UI Architecture**: Background worker channels for all disk I/O, subprocesses (`smartctl`), and bulk file deletions. Added a 2.5s watchdog monitor to completely eliminate Linux window manager `_NET_WM_PING` "Force Quit or Wait" freezes.
- **Search & Filter in Legal Dependencies**: Interactive search filtering by crate name or license in the Legal tab of the About page.

### Changed
- **Obsidian Liquid-Glass Design System**: Refined high-contrast dark aesthetic with frosted cards, sleek scrollbars, and warm orange accents.
- **High-Frequency Disk I/O Caching**: Cached snapshot JSON deserialization and sysinfo mount queries with 60-second validity, eliminating 60Hz disk thrashing in the render loop.
- **Sleek Floating Scrollbars**: Redesigned scrollbars with margin alignment, ultra-thin 4px floating handles, and clean gap separation from grid borders.

### Removed
- **Day / Night Theme Toggle**: Removed legacy Day/Night toggle across headers, command palettes, and shortcut modals in favor of a cohesive signature dark glass design.

### Fixed
- Fixed Linux window manager `_NET_WM_PING` freeze popup by offloading `smartctl` and file trashing to background threads.
- Fixed scanning modal 60Hz redundant disk I/O and snapshots reloading.
- Fixed right margin and scrollbar overlap with grid borders across modals and views.
- Fixed custom date range filtering and reset in Storage History.
- Fixed context menu gap and margin symmetry across pages.

## [0.1.0-rel] - 2026-10-09

### Added
- **About Page Redesign**: Premium product introduction hero card with night sky artwork, glowing moon, and silhouetted mountain ridges.
- **Open Capability Highlights**: 3-column open summaries for Fast Analysis, Safe by Design, and Native Linux.
- **Developer Credit**: Credited developer Sayantan Mazumdar — Developer & Maintainer with circular 'S' avatar, bio, and social actions.
- **4-Column Application Information**: Compact system panel showing Version, Build Target (`Linux (x86_64)`), Engine (`Rust / egui`), and License (`GPL-3.0`).
- **Sidebar Redesign**: Brand header with squircle drive glyph, grouped navigation (`EXPLORE`, `SYSTEM`, `SETTINGS`), Lucide-style vector outline icons, and vibrant blue capsule active pills (`#2563EB`).
- **Non-Blocking Safe Trash Traversal**: Asynchronous background discovery for cache directories preventing UI lockups and OS "Force Quit or Wait" dialogs.
- **Centralized Metadata**: Single source of truth in `src/metadata.rs` for versioning, developer details, offline GPL-3.0 text, and GitHub links.
- **Interactive License Modal**: In-app viewer for the GNU General Public License v3.0.
- **Comprehensive Integration Tests**: Test suite covering responsive rendering, navigation lifecycle, and metadata integrity.

### Fixed
- Fixed UI freeze in Safe Trash when enumerating large directories (>300,000 files in `~/.cache`).
- Fixed table and card clipping on narrow window resolutions.
- Removed redundant technical bento grids and permanent keyboard shortcut panels from the About view.
