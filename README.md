<p align="center">
  <img src="assets/brand_logo.png" width="96" alt="DiskLENS Logo" />
</p>

<h1 align="center">DiskLENS</h1>
<p align="center"><strong>High-Performance Native Linux Disk Space Analyzer &amp; Storage Diagnostic Suite</strong></p>

<p align="center">
  <a href="https://smazumdar261-in.github.io/DiskLENS/"><img src="https://img.shields.io/badge/Website-GitHub%20Pages-F86102?style=for-the-badge&logo=githubpages&logoColor=white" alt="Live Website" /></a>
  <img src="https://img.shields.io/badge/Rust-2021%20Edition-orange?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 2021 Edition" />
  <img src="https://img.shields.io/badge/Tests-216%20%2F%2030%20Suites-brightgreen?style=for-the-badge&logo=rust&logoColor=white" alt="216 Tests" />
  <img src="https://img.shields.io/badge/GUI-egui%200.30%20(60%20FPS)-1f1f1f?style=for-the-badge" alt="egui 0.30" />
  <img src="https://img.shields.io/badge/Platform-Linux%20(Wayland%20%2F%20X11)-2b2b2b?style=for-the-badge&logo=linux&logoColor=white" alt="Linux Native" />
  <img src="https://img.shields.io/badge/License-GPLv3-F86102?style=for-the-badge&logo=gnu&logoColor=white" alt="License: GPLv3" />
</p>

<p align="center">
  <a href="https://smazumdar261-in.github.io/DiskLENS/">Live Site</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="ARCHITECTURE.md">Architecture</a> ·
  <a href="DESIGN.md">Design System</a> ·
  <a href="SECURITY.md">Security</a>
</p>

---

## Overview

**DiskLENS** is a native, immediate-mode Linux disk space analyzer and storage reclamation suite written in **safe Rust** with `eframe` / `egui` and styled with the **Obsidian Liquid-Glass** design system (`#0F0F0F` neutral charcoal, translucent glass surfaces, and `#F86102` orange accents).

Developed by **Sayantan Mazumdar**, DiskLENS focuses on speed, strict local privacy, and non-destructive storage management:

- **Sub-Second Multi-Core Crawling:** Parallel filesystem traversal powered by `rayon` work-stealing thread pools and Linux `statx` syscalls via `rustix`.
- **Zero UI Latency:** GPU-accelerated immediate-mode rendering (Wayland & X11 via `glow`) targeting a steady 60 FPS with idle repaint budgeting.
- **Anti-Freeze Non-Blocking Pipeline:** Storage scans, cache inspection, `smartctl` health probes, SHA-256 duplicate hashing, and bulk deletions run on isolated background threads over `crossbeam-channel` queues — backed by a 2.5s watchdog monitor to prevent `_NET_WM_PING` stalls.
- **Strict Linux Boundary Isolation:** Enforces `-xdev` mount boundary safety so scans don't accidentally spill across mounted drives, network shares (NFS/CIFS), Btrfs subvolumes, or pseudo-filesystems (`/proc`, `/sys`).
- **Strictly Offline & Zero Telemetry:** No analytics, no network phone-home, no background daemons. Outbound links open only when explicitly clicked.

---

## Key Capabilities

### 1. Interactive Squarified Treemap & Scoped Overview
- Proportional space visualization using the Bruls, Huizing, and van Wijk squarified treemap algorithm.
- Interactive drill-down, dynamic breadcrumbs, quick preview modal, bloat diagnostics inspector, and vim-style keyboard navigation (`j` / `k` / `/`).
- Direct quick-target access for both home directories and root (`/`) OS drives.

### 2. 4-Tier SHA-256 Duplicate Finder
- Parallel metadata size bucketing followed by chunked, byte-level cryptographic SHA-256 verification.
- Ranked duplicate groups with smart selection rules and batch cleanup actions.

### 3. Safe Trash, Cache Cleanup & Collector Drawer
- FreeDesktop.org Trash specification compliance — reclaimed files move safely to `~/.local/share/Trash` instead of irreversible unlinking.
- Deep regenerable cache scanner (`~/.cache`, browser caches, build artifacts, thumbnails) with age-threshold and stale dev-junk workflows.
- **Collector Staging Drawer** for queuing files across views, with optional **backup-before-delete** support.

### 4. DoD 5220.22-M 3-Pass Secure Shredder
- Explicit opt-in permanent file shredding with confirmation modal when sensitive files need irreversible erasure.

### 5. S.M.A.R.T. Drive Health & Btrfs Diagnostics
- Asynchronous hardware health polling (`smartctl`) for NVMe, SATA, and SCSI drives: temperatures, wear indicators, health status, and short self-tests.
- Integrated SSD block TRIM (`fstrim`) and Btrfs subvolume diagnostics.

### 6. Storage Volumes Dashboard V2 & Real-Time Space Sync
- Multi-volume overview with live ring gauges, filesystem filters, and mount point search.
- Non-blocking background disk space sync on cleanup, deletion, and periodic timers.

### 7. Storage History & Snapshot Growth
- Local historical snapshot tracking with KPI summaries, interactive growth charts, custom date range filtering, and folder-level `A -> B` snapshot diffing.

---

## Architecture Pipeline

```mermaid
flowchart TD
    A["Target Filesystem Path"] --> B["DefaultScanService (Rayon + statx)"]
    B -->|crossbeam-channel| C["AnalysisSession Engine"]
    C --> D1["Interactive Treemap & Scoped Overview"]
    C --> D2["4-Tier SHA-256 Duplicate Engine"]
    C --> D3["Safe Trash & Collector Drawer"]
    C --> D4["Volumes V2 & S.M.A.R.T. Health"]
    C --> D5["Storage History & Snapshot Diffs"]
    C --> D6["Secure Shredder (DoD 5220.22-M)"]
    D1 & D2 & D3 & D4 & D5 & D6 --> E["egui 0.30 Liquid-Glass Renderer (60 FPS)"]
    E --> F["Native Linux Desktop (Wayland / X11)"]
```

---

## Keyboard Shortcuts

| Shortcut | Destination / Action |
|---|---|
| `Ctrl+K` | Open Global Command Palette & Quick Search |
| `Alt+Left` / `Alt+Right` | Universal History Back / Forward Navigation |
| `1` | Jump to **Overview** Dashboard |
| `2` | Jump to **Duplicates** Finder (SHA-256) |
| `3` | Jump to **Trash** Manager |
| `4` | Jump to **History** & Growth |
| `M` | Jump to **Volumes** & Mount Points |
| `H` | Jump to **Drive Health** (S.M.A.R.T.) |
| `L` | Jump to System **Logs** |
| `D` | Jump to **About** Page |
| `R` | Trigger Instant Rescan of Target Directory |
| `,` or `S` | Open Settings & Exclusion Rules |
| `Esc` | Dismiss Open Modals |

---

## Build & Installation

### Prerequisites
- **Rust:** 1.75+ (`cargo` & `rustc`)
- **Linux Graphics Libraries (Debian / Ubuntu):**
  ```bash
  sudo apt install build-essential libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev
  ```

### Build from Source
```bash
# Clone the repository
git clone https://github.com/smazumdar261-IN/DiskLENS.git
cd DiskLENS

# Compile optimized release binary
cargo build --release

# Run DiskLENS
./target/release/disk-lens
```

### Running the Test Suite
```bash
cargo test
```

The repository includes **30 integration test files** and **216 `#[test]` functions** across `src/` and `tests/`.

---

## Repository Stats

- **65** Rust source files (~57.9K lines under `src/`)
- **30** integration test files / **216** unit & integration tests
- **0** telemetry endpoints

---

## Author & License

- **Developer & Maintainer:** Sayantan Mazumdar ([@smazumdar261-IN](https://github.com/smazumdar261-IN))
- **Website:** [https://smazumdar261-in.github.io/DiskLENS/](https://smazumdar261-in.github.io/DiskLENS/)
- **License:** [GNU General Public License v3.0 (GPL-3.0)](LICENSE)
