---
name: disklens-nonblocking-ui
description: Guarantees zero UI freezing, stuttering, or Linux window manager 'Application is not responding / Quit or Wait' prompts. Mandates non-blocking UI thread execution, background workers for disk I/O, subprocesses (smartctl), bulk deletion/trash operations, and frame-rate caching across all views, dialogs, and modals.
---

# DiskLENS Non-Blocking UI & Anti-Freeze Invariants

This skill is **strictly mandatory** for every feature implementation, redesign, bugfix, or refactoring in DiskLENS. 

Under Linux (GNOME Mutter, KDE KWin, X11, Wayland), the window manager sends `_NET_WM_PING` protocol events to application windows. If the main thread's event loop (`eframe::App::update`) blocks for more than **2.5 to 5 seconds**, the desktop environment flags the application as frozen and displays the system dialog:
> **"DiskLENS is not responding — Force Quit or Wait"**

Users interpret this as a crash or low-quality software and will uninstall or quit the app. This guide guarantees that DiskLENS never triggers this popup.

---

## The Core Invariants

| # | Invariant | Rule |
|---|---|---|
| 1 | **Frame Budget < 16ms** | The UI `update()` loop runs in immediate mode (up to 60-144 FPS). Any synchronous operation taking >16ms causes stutter; >1000ms causes freeze; >2500ms triggers OS quit dialog. |
| 2 | **Zero Synchronous Disk I/O in Render Loop** | Never call `load_snapshots()`, `std::fs::read_dir()`, `std::fs::read_to_string()`, `std::fs::metadata()`, or `sysinfo::Disks::new_with_refreshed_list()` directly inside an `update()` or child render function without caching. |
| 3 | **Zero Subprocesses on UI Thread** | Never invoke `std::process::Command::new(...).output()` synchronously on the UI thread. Hardware tools like `smartctl`, `nvme`, `hdparm`, `fstrim`, or `pkexec` often take 3–8 seconds (e.g. spinning up a sleeping SATA/NVMe drive). Always offload to background threads. |
| 4 | **Asynchronous File Operations** | Trashing or deleting multiple files must never be done synchronously in a modal button click. Always dispatch to a background worker thread and poll via `mpsc::channel` (`try_recv`). |
| 5 | **State Caching with Invalidation** | Disk state (snapshots list, mount points, drive health, free space) must be cached with a reasonable TTL (minimum 30–60 seconds) or refreshed only on explicit user actions. |
| 6 | **Watchdog Heartbeat** | The global `UI_HEARTBEAT` must be updated on every `update()` call. A background watchdog thread flags any UI stall exceeding 2.5 seconds. |

---

## Pattern Catalog & Solutions

### 1. External Subprocesses (SMART / Hardware Probes)

❌ **WRONG: Blocking UI thread**
```rust
// In update() or view render:
let output = Command::new("smartctl").args(["--json", "-a", dev]).output(); // Freezes UI for 3-8s while disk spins up!
```

✅ **RIGHT: Background thread with MPSC channel**
```rust
pub struct SmartViewState {
    devices_rx: Option<std::sync::mpsc::Receiver<Vec<SmartDevice>>>,
    pub devices: Vec<SmartDevice>,
    pub is_loading: bool,
}

// In show() / update():
if self.devices.is_empty() && self.devices_rx.is_none() {
    let (tx, rx) = std::sync::mpsc::channel();
    self.devices_rx = Some(rx);
    self.is_loading = true;
    std::thread::spawn(move || {
        let results = probe_smartctl_devices(); // Heavy I/O in background
        let _ = tx.send(results);
    });
}

// Non-blocking poll:
if let Some(ref rx) = self.devices_rx {
    if let Ok(devs) = rx.try_recv() {
        self.devices = devs;
        self.is_loading = false;
        self.devices_rx = None;
    }
}
```

---

### 2. File Trashing & Deletions

❌ **WRONG: Iterating files synchronously on button click**
```rust
if ui.button("Confirm Delete").clicked() {
    for path in &files {
        trash::delete(path); // Freezes UI if trashing 500 files or large folders!
    }
}
```

✅ **RIGHT: Worker thread with progress updates**
```rust
let (tx, rx) = std::sync::mpsc::channel();
self.deletion_rx = Some(rx);

std::thread::spawn(move || {
    let mut deleted = Vec::new();
    let mut errors = Vec::new();
    for path in targets {
        match trash::delete(&path) {
            Ok(_) => deleted.push(path),
            Err(e) => errors.push((path, e)),
        }
        // Send incremental progress batches every 50ms or 10 items
        let _ = tx.send(ProgressBatch { ... });
    }
    let _ = tx.send(ProgressBatch { is_done: true, ... });
});

// In update():
if let Some(ref rx) = self.deletion_rx {
    while let Ok(prog) = rx.try_recv() {
        // Update UI state without blocking
    }
}
```

---

### 3. High-Frequency Disk State (Snapshots, Mounts, Storage Stats)

❌ **WRONG: Deserializing JSON or querying OS disks every frame**
```rust
// Called every frame at 60 FPS in scanning modal or home view:
let snapshots = load_snapshots(); // Reads & parses snapshots.json 60 times/sec!
let disks = Disks::new_with_refreshed_list(); // Queries all mounts 60 times/sec!
```

✅ **RIGHT: Caching with TTL & Invalidation**
```rust
// Cache with 60-second TTL or invalidate on path change / scan completion
if self.cached_data.is_none() || self.cache_time.elapsed().as_secs() > 60 {
    self.cached_data = Some(load_snapshots());
    self.cache_time = std::time::Instant::now();
}
```

---

## Pre-Ship Checklist for Any New Feature or Redesign

Before marking any UI task or feature as done, verify:
- [ ] No `std::thread::sleep` on the main GUI thread.
- [ ] No `std::process::Command` synchronous calls (`.output()`, `.status()`) inside any `update()` or UI rendering code.
- [ ] No unbounded `std::fs` loops (reading directories, trashing items, computing checksums) on the main thread.
- [ ] Any file/snapshot loading is cached or loaded asynchronously.
- [ ] Tested with `cargo test` and verified with the background watchdog.
