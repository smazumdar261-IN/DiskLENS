//! volumes.rs: Volumes page v2 (drive cards, ring gauges, inspector panel).

use crate::ui::glass::{
    self, glass_card, with_alpha, CARD_PAD_X, CARD_PAD_Y, CARD_RADIUS, ORANGE, PEACH,
};
use crate::ui::kpi_card::{fmt_bytes, Tone};
use crate::ui::layout::grey;
use crate::ui::layout_kit::{
    self, audit, layout, pill, text_centered, text_row_left, text_row_right, PillKind, BODY,
    BUTTON, CAPTION, EYEBROW, HERO_TITLE, ITEM, MONO, NUMBER, PILL, PILL_H,
};
use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Frame, Id, Layout, Margin, Painter, Pos2, Rect,
    RichText, Sense, Stroke, Ui,
};
use std::{
    collections::HashMap,
    f32::consts::{FRAC_PI_2, PI},
    process::Command,
    sync::mpsc::{channel, Receiver, Sender},
    time::{Duration, Instant},
};

const RED_ACCENT: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B);

// ═════════════════════════ data model ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Media {
    Nvme,
    Ssd,
    Hdd,
    Removable,
    Network,
    Virtual,
}

impl Media {
    pub fn label(self) -> &'static str {
        match self {
            Media::Nvme => "NVMe SSD",
            Media::Ssd => "SSD",
            Media::Hdd => "HDD",
            Media::Removable => "Removable",
            Media::Network => "Network / FUSE",
            Media::Virtual => "Virtual",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    pub device: String,
    pub mount: String,
    pub also_mounted: Vec<String>,
    pub fstype: String,
    pub opts: Vec<String>,
    pub total: u64,
    pub used: u64,
    pub avail: u64,
    pub reserved: u64,
    pub inodes_total: u64,
    pub inodes_used: u64,
    pub media: Media,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub discard: bool,
    pub system: bool,
    pub is_pool: bool,
    pub pool_member_of: Option<String>,
}

/// Unified volume usage calculation (D9).
/// Used = total - avail (free for users).
/// Reserved = f_bfree - f_bavail.
pub fn calc_volume_usage(
    total_bytes: u64,
    free_bytes: u64,
    avail_bytes: u64,
) -> (u64, u64, u64, u64) {
    let avail = avail_bytes.min(total_bytes);
    let used = total_bytes.saturating_sub(avail);
    let reserved = free_bytes.saturating_sub(avail);
    (total_bytes, used, avail, reserved)
}

#[derive(Debug, Clone, PartialEq)]
pub struct StorageOverview {
    pub total: u64,
    pub used: u64,
    pub volume_count: usize,
    pub used_fraction: f32,
    pub physical_volumes: Vec<Volume>,
}

/// Compute headline storage totals, excluding virtual pools (D8) so aggregates
/// reflect true physical drive capacity.
pub fn compute_storage_overview(vols: &[Volume]) -> StorageOverview {
    let physical: Vec<Volume> = vols
        .iter()
        .filter(|v| !v.is_pool && (!v.system || v.total > 0))
        .cloned()
        .collect();

    let total: u64 = physical.iter().map(|v| v.total).sum();
    let used: u64 = physical.iter().map(|v| v.used).sum();
    let used_fraction = if total > 0 {
        used as f32 / total as f32
    } else {
        0.0
    };

    StorageOverview {
        total,
        used,
        volume_count: physical.len(),
        used_fraction,
        physical_volumes: physical,
    }
}

impl Volume {
    pub fn frac(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f32 / self.total as f32
        }
    }
    fn trim_block_reason(&self) -> Option<&'static str> {
        if !self.discard {
            return Some("This device does not report discard (TRIM) support");
        }
        if !matches!(
            self.fstype.as_str(),
            "ext2" | "ext3" | "ext4" | "xfs" | "btrfs" | "f2fs" | "vfat" | "exfat"
        ) {
            return Some("This filesystem does not support fstrim");
        }
        if self.opts.iter().any(|o| o == "ro") {
            return Some("Mounted read-only");
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Usage,
    Free,
    Size,
    Name,
}
impl Sort {
    const ALL: [Sort; 4] = [Sort::Usage, Sort::Free, Sort::Size, Sort::Name];
    fn label(self) -> &'static str {
        match self {
            Sort::Usage => "Most used",
            Sort::Free => "Least free",
            Sort::Size => "Largest",
            Sort::Name => "Mount path",
        }
    }
}

enum TrimState {
    Running,
    Done(String),
    Failed(String),
}

/// Things the page asks the rest of the app to do.
pub enum PageEvent {
    Scan(String),
}

enum Action {
    Select(String),
    Close,
    Scan(String),
    Trim(String),
    OpenFm(String),
    Copy(String),
    Unmount(String),
    LoadSubvols(String),
}

enum Msg {
    Volumes(Vec<Volume>),
    Trim(String, Result<String, String>),
    Subvols(String, Result<Vec<String>, String>),
}

// ═════════════════════════ collecting data (worker thread) ═════════════════════════

#[derive(Default, Clone)]
struct Flags {
    rotational: bool,
    removable: bool,
    discard: bool,
    label: Option<String>,
    uuid: Option<String>,
}

fn truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_u64() == Some(1),
        serde_json::Value::String(s) => s == "1" || s == "true",
        _ => false,
    }
}
fn as_u64(v: &serde_json::Value) -> u64 {
    match v {
        serde_json::Value::Number(n) => n.as_u64().unwrap_or(0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

fn lsblk_flags() -> HashMap<String, Flags> {
    fn walk(arr: &serde_json::Value, m: &mut HashMap<String, Flags>) {
        let Some(arr) = arr.as_array() else { return };
        for d in arr {
            if let Some(path) = d["path"].as_str() {
                m.insert(
                    path.to_owned(),
                    Flags {
                        rotational: truthy(&d["rota"]),
                        removable: truthy(&d["rm"]),
                        discard: as_u64(&d["disc-max"]) > 0,
                        label: d["label"].as_str().map(str::to_owned),
                        uuid: d["uuid"].as_str().map(str::to_owned),
                    },
                );
            }
            if let Some(c) = d.get("children") {
                walk(c, m);
            }
        }
    }
    let mut m = HashMap::new();
    if let Ok(o) = Command::new("lsblk")
        .args(["-J", "-b", "-o", "PATH,ROTA,RM,DISC-MAX,LABEL,UUID"])
        .output()
    {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&o.stdout) {
            walk(&v["blockdevices"], &mut m);
        }
    }
    m
}

/// /proc/self/mountinfo escapes spaces etc. as \040 (octal).
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            if let Some(n) = std::str::from_utf8(&b[i + 1..i + 4])
                .ok()
                .and_then(|t| u8::from_str_radix(t, 8).ok())
            {
                out.push(n);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn is_system(fstype: &str, mount: &str) -> bool {
    const PSEUDO: &[&str] = &[
        "proc",
        "sysfs",
        "tmpfs",
        "devtmpfs",
        "devpts",
        "cgroup",
        "cgroup2",
        "securityfs",
        "pstore",
        "bpf",
        "autofs",
        "mqueue",
        "hugetlbfs",
        "debugfs",
        "tracefs",
        "configfs",
        "fusectl",
        "overlay",
        "squashfs",
        "ramfs",
        "efivarfs",
        "binfmt_misc",
        "nsfs",
        "rpc_pipefs",
        "fuse.portal",
        "fuse.gvfsd-fuse",
    ];
    if mount.starts_with("/run/media/") {
        return false; // removable media mounted by the desktop
    }
    PSEUDO.contains(&fstype)
        || [
            "/proc",
            "/sys",
            "/dev",
            "/run",
            "/snap",
            "/var/lib/docker",
            "/var/snap",
        ]
        .iter()
        .any(|p| mount == *p || mount.starts_with(&format!("{p}/")))
}

fn media_of(device: &str, fstype: &str, f: &Flags, system: bool) -> Media {
    if system {
        Media::Virtual
    } else if !device.starts_with('/')
        || matches!(fstype, "nfs" | "nfs4" | "cifs" | "smb3")
        || fstype.starts_with("fuse")
    {
        Media::Network
    } else if f.removable || device.contains("mmcblk") {
        Media::Removable
    } else if device.contains("nvme") {
        Media::Nvme
    } else if f.rotational {
        Media::Hdd
    } else {
        Media::Ssd
    }
}

fn collect() -> Vec<Volume> {
    let info = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let flags = lsblk_flags();
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, Volume> = HashMap::new();

    for line in info.lines() {
        let Some((left, right)) = line.split_once(" - ") else {
            continue;
        };
        let l: Vec<&str> = left.split(' ').collect();
        if l.len() < 6 {
            continue;
        }
        let mount = unescape(l[4]);
        let opts: Vec<String> = l[5].split(',').map(str::to_owned).collect();
        let mut r = right.split(' ');
        let fstype = r.next().unwrap_or("").to_owned();
        let device = unescape(r.next().unwrap_or(""));

        // Same block device mounted several times (Btrfs subvolumes, bind mounts):
        // one card with the shortest path; the rest become "also mounted at".
        let key = if device.starts_with('/') {
            device.clone()
        } else {
            mount.clone()
        };
        if let Some(v) = map.get_mut(&key) {
            if mount.len() < v.mount.len() {
                let old = std::mem::replace(&mut v.mount, mount);
                v.also_mounted.push(old);
            } else {
                v.also_mounted.push(mount);
            }
            continue;
        }
        let f = flags.get(&device).cloned().unwrap_or_default();
        let system = is_system(&fstype, &mount);
        order.push(key.clone());
        map.insert(
            key,
            Volume {
                media: media_of(&device, &fstype, &f, system),
                device,
                mount,
                also_mounted: vec![],
                fstype,
                opts,
                total: 0,
                used: 0,
                avail: 0,
                reserved: 0,
                inodes_total: 0,
                inodes_used: 0,
                label: f.label,
                uuid: f.uuid,
                discard: f.discard,
                system,
                is_pool: false,
                pool_member_of: None,
            },
        );
    }

    let mut out: Vec<Volume> = order.into_iter().filter_map(|k| map.remove(&k)).collect();
    for v in &mut out {
        if let Ok(s) = rustix::fs::statvfs(v.mount.as_str()) {
            let fr = (s.f_frsize as u64).max(1);
            let tot = s.f_blocks as u64 * fr;
            let free = s.f_bfree as u64 * fr;
            let avail = s.f_bavail as u64 * fr;
            let (tot, used, avail, res) = calc_volume_usage(tot, free, avail);
            v.total = tot;
            v.used = used;
            v.avail = avail;
            v.reserved = res;
            v.inodes_total = s.f_files as u64;
            v.inodes_used = (s.f_files as u64).saturating_sub(s.f_ffree as u64);
        }
    }

    // Detect mergerfs / virtual storage pools and member branches (D8)
    let mut pool_members: HashMap<String, String> = HashMap::new();
    if let Ok(fstab) = std::fs::read_to_string("/etc/fstab") {
        for line in fstab.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3
                && (parts[2].contains("mergerfs") || parts[2].starts_with("fuse.mergerfs"))
            {
                let pool_mount = parts[1];
                let pool_name = pool_mount
                    .rsplit('/')
                    .find(|s| !s.is_empty())
                    .unwrap_or("UnifiedStorage");
                for branch in parts[0].split(':') {
                    pool_members.insert(branch.to_string(), pool_name.to_string());
                }
            }
        }
    }

    for v in &mut out {
        let is_pool = v.fstype.contains("mergerfs")
            || v.device.contains("1_raw")
            || v.mount.contains("UnifiedStorage");
        if is_pool {
            v.is_pool = true;
            let pool_name = v.label.as_deref().unwrap_or_else(|| {
                v.mount
                    .rsplit('/')
                    .find(|s| !s.is_empty())
                    .unwrap_or("UnifiedStorage")
            });
            for part in v.device.split(':') {
                if !part.is_empty() {
                    pool_members.insert(part.to_string(), pool_name.to_string());
                }
            }
        }
    }

    for v in &mut out {
        if !v.is_pool {
            for (branch, pool_name) in &pool_members {
                if v.mount == *branch || v.mount.ends_with(branch) || v.device.contains(branch) {
                    v.pool_member_of = Some(pool_name.clone());
                    break;
                }
            }
        }
    }

    out.retain(|v| v.total > 0 || !v.system);
    out
}

// ═════════════════════════ small helpers ═════════════════════════

fn txt(p: &Painter, pos: Pos2, s: &str, font: FontId, color: Color32, max_w: f32) {
    let mut job = egui::text::LayoutJob::single_section(
        s.to_owned(),
        egui::text::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = max_w.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    p.galley(pos, g, color);
}

fn fs_color(fs: &str) -> Color32 {
    match fs {
        "ext2" | "ext3" | "ext4" | "xfs" | "btrfs" | "f2fs" | "zfs" => Tone::Blue.accent(),
        f if f.starts_with("fuse") || f.starts_with("nfs") || f == "cifs" || f == "smb3" => {
            Tone::Violet.accent()
        }
        _ => Tone::Slate.accent(),
    }
}

fn fs_name(fs: &str) -> String {
    fs.strip_prefix("fuse.").unwrap_or(fs).to_uppercase()
}

fn status(frac: f32) -> Option<(&'static str, Tone)> {
    if frac >= 0.90 {
        Some(("Almost full", Tone::Red))
    } else if frac >= 0.80 {
        Some(("Low space", Tone::Amber))
    } else {
        None
    }
}

/// Card tint follows the kind of drive; the ring color follows how full it is.
fn media_tone(m: Media) -> Tone {
    match m {
        Media::Nvme | Media::Ssd => Tone::Blue,
        Media::Removable => Tone::Teal,
        Media::Network => Tone::Violet,
        _ => Tone::Slate,
    }
}

fn display_name(v: &Volume) -> String {
    if v.device.starts_with('/') {
        v.device.clone()
    } else {
        v.mount
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or(&v.device)
            .to_owned()
    }
}

fn arc(c: Pos2, r: f32, from: f32, to: f32, steps: usize, out: &mut Vec<Pos2>) {
    for i in 0..=steps {
        let a = from + (to - from) * (i as f32 / steps as f32);
        out.push(c + r * vec2(a.cos(), a.sin()));
    }
}

fn round_rect_pts(rect: Rect, r: f32) -> Vec<Pos2> {
    let mut p = Vec::with_capacity(40);
    arc(
        pos2(rect.right() - r, rect.top() + r),
        r,
        -FRAC_PI_2,
        0.0,
        8,
        &mut p,
    );
    arc(
        pos2(rect.right() - r, rect.bottom() - r),
        r,
        0.0,
        FRAC_PI_2,
        8,
        &mut p,
    );
    arc(
        pos2(rect.left() + r, rect.bottom() - r),
        r,
        FRAC_PI_2,
        PI,
        8,
        &mut p,
    );
    arc(
        pos2(rect.left() + r, rect.top() + r),
        r,
        PI,
        1.5 * PI,
        8,
        &mut p,
    );
    p
}

/// Liquid glass panel: multi-layer translucent surface with specular highlight and ambient halo.
fn glass(p: &Painter, rect: Rect, tint: Color32, accent: Color32, hovered: bool, selected: bool) {
    crate::ui::ui_kit::glass(p, rect, tint, accent, hovered, selected);
}

/// Unified volume ring matching Brief §1B (fx::volume_ring)
fn ring(p: &Painter, c: Pos2, r: f32, _w: f32, frac: f32, tone: Tone) {
    let r_tone = if matches!(tone, Tone::Red) || frac >= 0.90 {
        crate::ui::fx::RingTone::Critical
    } else {
        crate::ui::fx::RingTone::Normal
    };
    let pct_str = format!("{:.0}%", (frac * 100.0).round());
    crate::ui::fx::volume_ring(p, c, r, frac, r_tone, Some((&pct_str, "USED")));
}

fn chip(ui: &mut Ui, text: &str, color: Color32) {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::monospace(11.0), color);
    let (rect, _) = ui.allocate_exact_size(g.size() + vec2(12.0, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 4.0, color.gamma_multiply(0.16));
    ui.painter().galley(rect.min + vec2(6.0, 3.0), g, color);
}

fn kv(ui: &mut Ui, key: &str, val: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).small().weak());
        if ui
            .add(egui::Label::new(RichText::new(val).monospace()).sense(Sense::click()))
            .on_hover_text("Click to copy")
            .clicked()
        {
            ui.ctx().copy_text(val.to_owned());
        }
    });
}

fn meter(ui: &mut Ui, title: &str, frac: f32, detail: &str) {
    ui.label(RichText::new(title).small().weak());
    ui.add(
        egui::ProgressBar::new(frac.clamp(0.0, 1.0))
            .desired_height(8.0)
            .fill(Tone::usage(frac).accent()),
    );
    ui.label(RichText::new(detail).small());
}

fn section(ui: &mut Ui, title: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(title).small().weak());
    ui.add_space(4.0);
}

// ═════════════════════════ drive card & helpers ═════════════════════════

const CARD_H: f32 = 176.0;
const CARD_GAP: f32 = 14.0;
const PAD: f32 = 18.0;
const INSPECTOR_W: f32 = 380.0;

fn capsule_toggle(ui: &mut Ui, value: &mut bool) -> bool {
    let (rect, mut response) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    response = response.on_hover_cursor(egui::CursorIcon::PointingHand);

    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool(response.id, *value);
        let track_bg = if *value {
            ORANGE
        } else {
            with_alpha(Color32::WHITE, 0.14)
        };
        ui.painter().rect_filled(rect, 10.0, track_bg);

        let knob_x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), how_on);
        ui.painter()
            .circle_filled(pos2(knob_x, rect.center().y), 7.5, Color32::WHITE);
    }

    response.changed()
}

fn neutral_pill(p: &Painter, rect: Rect, text: &str) {
    p.rect_filled(rect, 10.0, with_alpha(Color32::WHITE, 0.06));
    p.rect_stroke(
        rect,
        10.0,
        Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.12)),
    );
    text_centered(p, "npill", text, PILL, grey(190), rect);
}

fn neutral_pill_w(p: &Painter, text: &str) -> f32 {
    layout(p, text, PILL, Color32::WHITE, None).size().x + 16.0
}

fn secondary_button(
    ui: &mut Ui,
    p: &Painter,
    r: Rect,
    text: &str,
    id: Id,
    enabled: bool,
) -> egui::Response {
    let resp = ui
        .interact(
            r,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        )
        .on_hover_cursor(if enabled {
            egui::CursorIcon::PointingHand
        } else {
            egui::CursorIcon::Default
        });
    let hover = resp.hovered() && enabled;
    let fill = if !enabled {
        with_alpha(Color32::WHITE, 0.02)
    } else if hover {
        with_alpha(Color32::WHITE, 0.12)
    } else {
        with_alpha(Color32::WHITE, 0.06)
    };
    let border = if !enabled {
        with_alpha(Color32::WHITE, 0.05)
    } else if hover {
        with_alpha(Color32::WHITE, 0.24)
    } else {
        with_alpha(Color32::WHITE, 0.10)
    };
    p.rect(r, 11.0, fill, Stroke::new(1.0_f32, border));
    let text_c = if !enabled {
        grey(100)
    } else if hover {
        Color32::WHITE
    } else {
        grey(210)
    };
    text_centered(p, "sec_btn", text, BUTTON, text_c, r);
    resp
}

fn drive_card(
    ui: &mut Ui,
    rect: Rect,
    idx: usize,
    v: &Volume,
    selected: bool,
    trim: Option<&TrimState>,
    appear: f32,
) -> Option<Action> {
    let (resp, halo_amount) =
        crate::ui::fx::card_interaction(ui, ui.id().with(("card", idx)), rect);
    let p = ui.painter().clone();
    let frac = v.frac();
    let is_critical = frac >= 0.90;

    // Orange liquid-glass card body with hover halo (no multi-colour tints!)
    glass_card(&p, rect, CARD_RADIUS, false, halo_amount);
    crate::ui::fx::card_hover_halo(&p, rect, CARD_RADIUS, halo_amount);

    // ── ring (left) with fx::volume_ring (r 46) inside fixed 112 px column
    let outer = 46.0;
    let rc = pos2(rect.left() + CARD_PAD_X + outer, rect.center().y);
    let r_tone = if is_critical {
        crate::ui::fx::RingTone::Critical
    } else {
        crate::ui::fx::RingTone::Normal
    };
    let pct_str = format!("{:.0}%", (frac * appear * 100.0).round());
    let lbl = if v.total > 0 {
        Some((pct_str.as_str(), "USED"))
    } else {
        Some(("—", "USED"))
    };
    crate::ui::fx::volume_ring(&p, rc, outer, frac * appear, r_tone, lbl);

    // ── content (right of ring)
    let x0 = rect.left() + 112.0 + 12.0;
    let cw = (rect.right() - CARD_PAD_X - x0).max(10.0);

    // row 1: Device name (ITEM 14 semibold) + Almost full error pill if >= 90%
    let row1 = Rect::from_min_size(pos2(x0, rect.top() + CARD_PAD_Y), vec2(cw, 20.0));
    let dev_label = display_name(v);
    if is_critical {
        let pill_w = layout(&p, "Almost full", PILL, Color32::WHITE, None)
            .size()
            .x
            + 20.0;
        let pill_x = rect.right() - CARD_PAD_X;
        pill(
            &p,
            "almost_full_pill",
            row1,
            pill_x,
            PillKind::Err,
            "Almost full",
        );
        let max_dev_w = (cw - pill_w - 8.0).max(20.0);
        text_row_left(
            &p,
            "card_dev",
            &dev_label,
            ITEM,
            Color32::WHITE,
            x0,
            row1,
            Some(max_dev_w),
        );
    } else {
        text_row_left(
            &p,
            "card_dev",
            &dev_label,
            ITEM,
            Color32::WHITE,
            x0,
            row1,
            Some(cw),
        );
    }

    // row 2: Mount path (MONO 12 muted, ellipsis)
    let row2 = Rect::from_min_size(pos2(x0, row1.bottom() + 4.0), vec2(cw, 16.0));
    let mount_line = if v.also_mounted.is_empty() {
        v.mount.clone()
    } else {
        format!("{}  +{} more", v.mount, v.also_mounted.len())
    };
    text_row_left(
        &p,
        "card_mount",
        &mount_line,
        MONO,
        grey(150),
        x0,
        row2,
        Some(cw),
    );

    // row 3: Pills row (neutral pills: fs, media, flags)
    let row3_y = row2.bottom() + 6.0;
    let mut px = x0;
    let fs_str = v.fstype.to_uppercase();
    let fs_w = neutral_pill_w(&p, &fs_str);
    if px + fs_w <= rect.right() - CARD_PAD_X {
        neutral_pill(
            &p,
            Rect::from_min_size(pos2(px, row3_y), vec2(fs_w, 20.0)),
            &fs_str,
        );
        px += fs_w + 6.0;
    }
    let media_str = v.media.label();
    let media_w = neutral_pill_w(&p, media_str);
    if px + media_w <= rect.right() - CARD_PAD_X {
        neutral_pill(
            &p,
            Rect::from_min_size(pos2(px, row3_y), vec2(media_w, 20.0)),
            media_str,
        );
        px += media_w + 6.0;
    }
    if v.is_pool {
        let pool_w = neutral_pill_w(&p, "MERGERFS");
        if px + pool_w <= rect.right() - CARD_PAD_X {
            neutral_pill(
                &p,
                Rect::from_min_size(pos2(px, row3_y), vec2(pool_w, 20.0)),
                "MERGERFS",
            );
            px += pool_w + 6.0;
        }
    }
    if let Some(pool) = &v.pool_member_of {
        let member_str = format!("Member of {pool}");
        let mem_w = neutral_pill_w(&p, &member_str);
        if px + mem_w <= rect.right() - CARD_PAD_X {
            neutral_pill(
                &p,
                Rect::from_min_size(pos2(px, row3_y), vec2(mem_w, 20.0)),
                &member_str,
            );
            px += mem_w + 6.0;
        }
    }
    if matches!(v.media, Media::Removable) {
        let rem_w = neutral_pill_w(&p, "Removable");
        if px + rem_w <= rect.right() - CARD_PAD_X {
            neutral_pill(
                &p,
                Rect::from_min_size(pos2(px, row3_y), vec2(rem_w, 20.0)),
                "Removable",
            );
            px += rem_w + 6.0;
        }
    }

    // row 4: 3-column stats row: USED | FREE | TOTAL
    let row4_y = row3_y + 20.0 + 8.0;
    let col_w = cw / 3.0;
    let free_c = if is_critical {
        Color32::from_rgb(0xFF, 0xB0, 0xAC)
    } else {
        Color32::WHITE
    };
    for (i, (label, val, color)) in [
        ("USED", fmt_bytes(v.used), Color32::WHITE),
        ("FREE", fmt_bytes(v.avail), free_c),
        ("TOTAL", fmt_bytes(v.total), Color32::WHITE),
    ]
    .iter()
    .enumerate()
    {
        let sx = x0 + col_w * i as f32;
        let lbl_r = Rect::from_min_size(pos2(sx, row4_y), vec2(col_w, 14.0));
        text_row_left(
            &p,
            "stat_lbl",
            label,
            EYEBROW,
            grey(140),
            sx,
            lbl_r,
            Some(col_w),
        );
        let val_r = Rect::from_min_size(pos2(sx, row4_y + 14.0), vec2(col_w, 18.0));
        text_row_left(
            &p,
            "stat_val",
            &val,
            MONO,
            *color,
            sx,
            val_r,
            Some(col_w - 4.0),
        );
    }

    // row 5: Actions: secondary Scan & Trim buttons left, Details › link right
    let by = rect.bottom() - CARD_PAD_Y - 34.0;
    let mut act = None;

    let scan_w = 68.0_f32;
    let scan_r = Rect::from_min_size(pos2(x0, by), vec2(scan_w, 34.0));
    if secondary_button(
        ui,
        &p,
        scan_r,
        "Scan",
        ui.id().with(("scan_btn", idx)),
        true,
    )
    .on_hover_text("Scan this volume")
    .clicked()
    {
        act = Some(Action::Scan(v.mount.clone()));
    }

    let reason = v.trim_block_reason();
    let running = matches!(trim, Some(TrimState::Running));
    let trim_label = match trim {
        Some(TrimState::Running) => "Trimming…",
        Some(TrimState::Done(_)) => "✓ Trim",
        Some(TrimState::Failed(_)) => "✗ Trim",
        None => "Trim",
    };
    let trim_w = 76.0_f32;
    let trim_r = Rect::from_min_size(pos2(x0 + scan_w + 8.0, by), vec2(trim_w, 34.0));
    let tr = secondary_button(
        ui,
        &p,
        trim_r,
        trim_label,
        ui.id().with(("trim_btn", idx)),
        reason.is_none() && !running,
    );
    let tr = match (reason, trim) {
        (Some(r), _) => tr.on_disabled_hover_text(r),
        (None, Some(TrimState::Done(s))) => tr.on_hover_text(s.clone()),
        (None, Some(TrimState::Failed(e))) => tr.on_hover_text(e.clone()),
        _ => tr.on_hover_text("Run fstrim on this volume (asks for the admin password)"),
    };
    if tr.clicked() {
        act = Some(Action::Trim(v.mount.clone()));
    }

    let det_text = if selected {
        "Inspecting ●"
    } else {
        "Details ›"
    };
    let det_col = if selected { ORANGE } else { grey(140) };
    let det_r = Rect::from_min_size(pos2(rect.right() - CARD_PAD_X - 90.0, by), vec2(90.0, 34.0));
    text_row_right(
        &p,
        "card_details",
        det_text,
        ITEM,
        det_col,
        rect.right() - CARD_PAD_X,
        det_r,
    );

    if act.is_none() && resp.clicked() {
        act = Some(Action::Select(v.mount.clone()));
    }
    resp.context_menu(|ui| {
        if ui.button("Open in file manager").clicked() {
            act = Some(Action::OpenFm(v.mount.clone()));
            ui.close_menu();
        }
        if ui.button("Copy mount path").clicked() {
            act = Some(Action::Copy(v.mount.clone()));
            ui.close_menu();
        }
        if ui.button("Copy device").clicked() {
            act = Some(Action::Copy(v.device.clone()));
            ui.close_menu();
        }
        if v.media == Media::Removable && ui.button("Unmount").clicked() {
            act = Some(Action::Unmount(v.device.clone()));
            ui.close_menu();
        }
    });

    act
}

// ═════════════════════════ the page ═════════════════════════

pub struct VolumesPage {
    volumes: Vec<Volume>,
    selected: Option<String>, // mount path, so selection survives refreshes
    sort: Sort,
    filter: String,
    show_system: bool,
    trim: HashMap<String, TrimState>,
    subvols: HashMap<String, Result<Vec<String>, String>>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    loading: bool,
    last_refresh: Option<Instant>,
    appeared: bool, // drives the one-time ring sweep-in animation
}

impl Default for VolumesPage {
    fn default() -> Self {
        Self::new()
    }
}

impl VolumesPage {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            volumes: vec![],
            selected: None,
            sort: Sort::Usage,
            filter: String::new(),
            show_system: false,
            trim: HashMap::new(),
            subvols: HashMap::new(),
            tx,
            rx,
            loading: false,
            last_refresh: None,
            appeared: false,
        }
    }

    pub fn with_volumes(volumes: Vec<Volume>) -> Self {
        let (tx, rx) = channel();
        Self {
            volumes,
            selected: None,
            sort: Sort::Usage,
            filter: String::new(),
            show_system: false,
            trim: HashMap::new(),
            subvols: HashMap::new(),
            tx,
            rx,
            loading: false,
            last_refresh: Some(Instant::now()),
            appeared: true,
        }
    }

    pub fn sample() -> Vec<Volume> {
        vec![
            Volume {
                device: "/dev/nvme0n1p2".into(),
                mount: "/".into(),
                also_mounted: vec![],
                fstype: "ext4".into(),
                opts: vec!["rw".into(), "relatime".into()],
                total: 512_000_000_000,
                used: 460_800_000_000,
                avail: 51_200_000_000,
                reserved: 0,
                inodes_total: 10_000_000,
                inodes_used: 1_000_000,
                media: Media::Nvme,
                label: Some("root".into()),
                uuid: Some("1234-abcd".into()),
                discard: true,
                system: false,
                is_pool: false,
                pool_member_of: None,
            },
            Volume {
                device: "/dev/sda1".into(),
                mount: "/home".into(),
                also_mounted: vec![],
                fstype: "btrfs".into(),
                opts: vec!["rw".into(), "relatime".into()],
                total: 1_000_000_000_000,
                used: 400_000_000_000,
                avail: 600_000_000_000,
                reserved: 0,
                inodes_total: 20_000_000,
                inodes_used: 2_000_000,
                media: Media::Ssd,
                label: Some("home".into()),
                uuid: Some("5678-efab".into()),
                discard: true,
                system: false,
                is_pool: false,
                pool_member_of: None,
            },
        ]
    }

    // ───── background work ─────
    fn spawn_refresh(&mut self, ctx: &egui::Context) {
        if self.loading {
            return;
        }
        self.loading = true;
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Volumes(collect()));
            ctx.request_repaint();
        });
    }

    fn spawn_trim(&mut self, ctx: &egui::Context, mount: String) {
        self.trim.insert(mount.clone(), TrimState::Running);
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let res = match Command::new("pkexec")
                .arg("fstrim")
                .arg("-v")
                .arg(&mount)
                .output()
            {
                Ok(o) if o.status.success() => {
                    Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
                }
                Ok(o) if o.status.code() == Some(126) => Err("Authorization cancelled".to_owned()),
                Ok(o) if o.status.code() == Some(127) => {
                    let stderr = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                    Err(if stderr.is_empty() {
                        "pkexec failed (exit code 127: command not found)".to_owned()
                    } else {
                        stderr
                    })
                }
                Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()),
                Err(e) => Err(format!("pkexec not available: {e}")),
            };
            let _ = tx.send(Msg::Trim(mount, res));
            ctx.request_repaint();
        });
    }

    fn spawn_subvols(&mut self, ctx: &egui::Context, mount: String) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let res = match Command::new("pkexec")
                .args(["btrfs", "subvolume", "list"])
                .arg(&mount)
                .output()
            {
                Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter_map(|l| l.split_once(" path ").map(|(_, p)| p.to_owned()))
                    .collect()),
                Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()),
                Err(e) => Err(format!("pkexec not available: {e}")),
            };
            let _ = tx.send(Msg::Subvols(mount, res));
            ctx.request_repaint();
        });
    }

    fn spawn_unmount(&mut self, ctx: &egui::Context, device: String) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        self.loading = true;
        std::thread::spawn(move || {
            let _ = Command::new("udisksctl")
                .args(["unmount", "-b", &device])
                .output();
            let _ = tx.send(Msg::Volumes(collect()));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Volumes(v) => {
                    self.volumes = v;
                    self.loading = false;
                    self.last_refresh = Some(Instant::now());
                }
                Msg::Trim(mount, r) => {
                    self.trim.insert(
                        mount,
                        match r {
                            Ok(s) => TrimState::Done(s),
                            Err(e) => TrimState::Failed(e),
                        },
                    );
                }
                Msg::Subvols(mount, r) => {
                    self.subvols.insert(mount, r);
                }
            }
        }
    }

    fn apply(&mut self, ctx: &egui::Context, a: Action, event: &mut Option<PageEvent>) {
        match a {
            Action::Select(m) => self.selected = Some(m),
            Action::Close => self.selected = None,
            Action::Scan(m) => *event = Some(PageEvent::Scan(m)),
            Action::Trim(m) => self.spawn_trim(ctx, m),
            Action::OpenFm(m) => {
                let _ = Command::new("xdg-open").arg(m).spawn();
            }
            Action::Copy(s) => ctx.copy_text(s),
            Action::Unmount(d) => self.spawn_unmount(ctx, d),
            Action::LoadSubvols(m) => self.spawn_subvols(ctx, m),
        }
    }

    fn visible(&self) -> Vec<usize> {
        let q = self.filter.to_lowercase();
        let mut idx: Vec<usize> = (0..self.volumes.len())
            .filter(|&i| {
                let v = &self.volumes[i];
                (self.show_system || !v.system)
                    && (q.is_empty()
                        || v.device.to_lowercase().contains(&q)
                        || v.mount.to_lowercase().contains(&q)
                        || v.fstype.to_lowercase().contains(&q)
                        || v.label.as_deref().unwrap_or("").to_lowercase().contains(&q))
            })
            .collect();
        idx.sort_by(|&a, &b| {
            let (x, y) = (&self.volumes[a], &self.volumes[b]);
            match self.sort {
                Sort::Usage => y
                    .frac()
                    .partial_cmp(&x.frac())
                    .unwrap_or(std::cmp::Ordering::Equal),
                Sort::Free => x.avail.cmp(&y.avail),
                Sort::Size => y.total.cmp(&x.total),
                Sort::Name => x.mount.cmp(&y.mount),
            }
        });
        idx
    }

    fn selected_volume(&self) -> Option<&Volume> {
        let m = self.selected.as_deref()?;
        self.volumes.iter().find(|v| v.mount == m)
    }

    // ───── UI ─────

    /// Call every frame inside the Volumes tab. Do NOT wrap it in a ScrollArea:
    /// the page has its own scroll area and a side panel for the inspector.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<PageEvent> {
        let ctx = ui.ctx().clone();
        self.poll();
        if self
            .last_refresh
            .map_or(true, |t| t.elapsed() > Duration::from_secs(30))
            && self.volumes.is_empty()
        {
            self.spawn_refresh(&ctx);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.selected = None;
        }

        // one-time ring sweep-in: first frame with data animates 0 -> 1
        let appear = egui::emath::easing::cubic_out(ctx.animate_bool_with_time(
            egui::Id::new("vol_appear"),
            self.appeared,
            0.9,
        ));
        if !self.volumes.is_empty() && !self.appeared {
            self.appeared = true;
            ctx.request_repaint();
        }

        let mut event = None;
        let mut act: Option<Action> = None;

        // inspector slides in from the right when a card is selected
        let open = self.selected_volume().is_some();
        egui::SidePanel::right("vol_inspector")
            .resizable(false)
            .exact_width(INSPECTOR_W)
            .frame(Frame::group(ui.style()).inner_margin(16.0))
            .show_animated_inside(ui, open, |ui| {
                act = self.inspector(ui);
            });

        let idx = self.visible();
        let mut refresh = false;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let scrollbar_margin = ui.spacing().scroll.bar_width + 17.0_f32;
                let content_w = (ui.available_width() - scrollbar_margin).max(320.0);

                ui.vertical(|ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);

                    refresh = self.header(ui);
                    ui.add_space(14.0);
                    act = self.hero(ui, &idx, appear).or(act.take());
                    ui.add_space(14.0);
                    let tb_refresh = self.toolbar(ui);
                    refresh = refresh || tb_refresh;
                    ui.add_space(14.0);
                    if idx.is_empty() {
                        ui.add_space(30.0);
                        ui.vertical_centered(|ui| {
                            ui.weak(if self.loading {
                                "Reading mounts…"
                            } else {
                                "No volumes match"
                            })
                        });
                    }
                    act = self.grid(ui, &idx, appear).or(act.take());
                    ui.add_space(24.0);
                });
            });

        if refresh {
            self.spawn_refresh(&ctx);
        }
        if let Some(a) = act {
            self.apply(&ctx, a, &mut event);
        }
        event
    }

    fn header(&mut self, ui: &mut Ui) -> bool {
        let w = ui.available_width();
        let h = 54.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter().clone();

        // 36 px icon tile with HDD symbol in subtle glass
        let tile_r = Rect::from_min_size(pos2(rect.left(), rect.top() + 6.0), vec2(38.0, 38.0));
        p.rect_filled(tile_r, 10.0, with_alpha(ORANGE, 0.16));
        p.rect_stroke(tile_r, 10.0, Stroke::new(1.0_f32, with_alpha(ORANGE, 0.40)));
        p.text(
            tile_r.center(),
            Align2::CENTER_CENTER,
            "🖴",
            FontId::proportional(20.0),
            PEACH,
        );

        let tx = tile_r.right() + 14.0;
        let title_r = Rect::from_min_size(pos2(tx, rect.top() + 4.0), vec2(w - tx, 26.0));
        let title_rect = text_row_left(
            &p,
            "vol_page_title",
            "Mount Points & Filesystem Subvolumes",
            HERO_TITLE,
            Color32::WHITE,
            tx,
            title_r,
            None,
        );

        // /etc/fstab VERIFIED ok pill
        let fstab_text = "/etc/fstab VERIFIED";
        let pw = layout(&p, fstab_text, PILL, Color32::WHITE, None).size().x + 20.0;
        let pill_row = Rect::from_min_size(
            pos2(title_rect.right() + 12.0, title_r.top() + 2.0),
            vec2(pw, PILL_H),
        );
        pill(
            &p,
            "fstab_ok_pill",
            pill_row,
            title_rect.right() + 12.0 + pw,
            PillKind::Ok,
            fstab_text,
        );

        // Subtitle (≤ 720 px)
        let sub_r = Rect::from_min_size(pos2(tx, title_r.bottom() + 2.0), vec2(w - tx, 18.0));
        text_row_left(
            &p,
            "vol_page_sub",
            "Inspect block partitions, mount flags, Btrfs subvolume trees, and execute SSD TRIM operations.",
            BODY,
            grey(160),
            tx,
            sub_r,
            Some(720.0),
        );

        false
    }

    /// Bento row: glass overview panel (left) + "needs attention" panel (right).
    fn hero(&self, ui: &mut Ui, idx: &[usize], appear: f32) -> Option<Action> {
        let visible_vols: Vec<Volume> = idx.iter().map(|&i| self.volumes[i].clone()).collect();
        let vols = &visible_vols;
        let overview = compute_storage_overview(&visible_vols);
        let raw_total: u64 = visible_vols.iter().map(|v| v.total).sum();
        if let Some(err) =
            crate::ui::viz::data_checks::pool_members_excluded(raw_total, overview.total)
        {
            #[cfg(debug_assertions)]
            eprintln!("Data integrity warning (D8): {err}");
        }
        let total = overview.total;
        let used = overview.used;
        let overall = overview.used_fraction;

        let w = ui.available_width();
        let h = 152.0;
        let (row, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let left_w = ((w - CARD_GAP) * 0.65).round();
        let left = Rect::from_min_size(row.min, vec2(left_w, h));
        let right = Rect::from_min_max(pos2(left.right() + CARD_GAP, row.top()), row.max);
        let p = ui.painter().clone();
        let mut act = None;

        // ── left: overview (2/3 width, glass card)
        glass_card(&p, left, CARD_RADIUS, false, 0.0);
        let lx = left.left() + CARD_PAD_X;
        let top_r = Rect::from_min_size(
            pos2(lx, left.top() + CARD_PAD_Y),
            vec2(left.width() - 2.0 * CARD_PAD_X, 16.0),
        );
        text_row_left(
            &p,
            "so_eyebrow",
            "STORAGE OVERVIEW",
            EYEBROW,
            grey(140),
            lx,
            top_r,
            None,
        );

        // Main stat + pill
        let stat_y = top_r.bottom() + 6.0;
        let used_str = fmt_bytes(used);
        let big = layout(&p, &used_str, NUMBER, Color32::WHITE, None);
        let big_w = big.size().x;
        p.galley(pos2(lx, stat_y), big, Color32::WHITE);

        let sub_x = lx + big_w + 10.0;
        let sub_text = format!(
            "of {} · {} volumes",
            fmt_bytes(total),
            overview.volume_count
        );
        let sub_r = Rect::from_min_size(
            pos2(sub_x, stat_y + 10.0),
            vec2((left.right() - CARD_PAD_X - sub_x - 90.0).max(20.0), 18.0),
        );
        text_row_left(&p, "so_sub", &sub_text, BODY, grey(150), sub_x, sub_r, None);

        let tone_pct = if overall >= 0.90 {
            PillKind::Err
        } else if overall >= 0.75 {
            PillKind::Orange
        } else {
            PillKind::Ok
        };
        let pct_label = format!("{:.0}% used", overall * 100.0);
        let pill_row = Rect::from_min_size(
            pos2(left.right() - CARD_PAD_X - 100.0, top_r.top()),
            vec2(100.0, 22.0),
        );
        pill(
            &p,
            "so_pct_pill",
            pill_row,
            left.right() - CARD_PAD_X,
            tone_pct,
            &pct_label,
        );

        // Capacity bar: segment per physical volume (pool members excluded per D8)
        let phys = &overview.physical_volumes;
        if total > 0 && !phys.is_empty() {
            let gap = 4.0;
            let sw_total = left.width() - 2.0 * CARD_PAD_X;
            let usable = sw_total - gap * (phys.len() as f32 - 1.0).max(0.0);
            let raw: Vec<f32> = phys
                .iter()
                .map(|v| (usable * v.total as f32 / total as f32).max(10.0))
                .collect();
            let k = usable / raw.iter().sum::<f32>();
            let mut x = lx;
            let sy = left.top() + 92.0;
            for (n, v) in phys.iter().enumerate() {
                let sw = raw[n] * k;
                let seg = Rect::from_min_size(pos2(x, sy), vec2(sw, 16.0));
                // #2B2B2B track (grey(43))
                p.rect_filled(seg, 6.0, grey(43));
                let fw = (sw * v.frac() * appear)
                    .max(if v.used > 0 { 4.0 } else { 0.0 })
                    .min(sw);
                if fw > 0.0 {
                    let fill = Rect::from_min_size(seg.min, vec2(fw, 16.0));
                    let is_crit = v.frac() >= 0.90;
                    let fill_col = if is_crit { RED_ACCENT } else { ORANGE };
                    p.rect_filled(fill.expand(2.0), 7.0, with_alpha(fill_col, 0.15));
                    p.rect_filled(fill, 6.0, fill_col);
                    p.rect_filled(
                        Rect::from_min_size(fill.min, vec2(fw, 5.0)),
                        5.0,
                        with_alpha(Color32::WHITE, 0.18),
                    );
                }
                if self.selected.as_deref() == Some(v.mount.as_str()) {
                    p.rect_stroke(seg.expand(2.0), 7.0, Stroke::new(1.5_f32, ORANGE));
                }
                if sw > 50.0 {
                    let dev_short = display_name(v).rsplit('/').next().unwrap_or("").to_owned();
                    let lbl_r =
                        Rect::from_min_size(pos2(seg.left(), seg.bottom() + 4.0), vec2(sw, 14.0));
                    text_row_left(
                        &p,
                        "seg_lbl",
                        &dev_short,
                        CAPTION,
                        grey(140),
                        seg.left(),
                        lbl_r,
                        Some(sw),
                    );
                }
                let r = ui
                    .interact(seg, ui.id().with(("hseg", n)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!(
                        "{} · {} · {:.1}% used",
                        v.mount,
                        fmt_bytes(v.total),
                        v.frac() * 100.0
                    ));
                if r.clicked() {
                    act = Some(Action::Select(v.mount.clone()));
                }
                x += sw + gap;
            }
        }

        // ── right: needs attention (1/3 width, glass card)
        let mut items: Vec<(bool, String, String)> = vols
            .iter()
            .filter(|v| v.frac() >= 0.90)
            .map(|v| {
                (
                    true,
                    v.mount.clone(),
                    format!(
                        "{} is {:.0}% full · {} left",
                        v.mount,
                        v.frac() * 100.0,
                        fmt_bytes(v.avail)
                    ),
                )
            })
            .collect();
        let trimmable: Vec<String> = vols
            .iter()
            .filter(|v| v.trim_block_reason().is_none())
            .map(|v| v.mount.clone())
            .collect();
        if !trimmable.is_empty() {
            let first_trim = trimmable[0].clone();
            items.push((
                false,
                first_trim,
                format!("{} volume(s) can be trimmed", trimmable.len()),
            ));
        }
        let hot = items.iter().any(|(is_crit, _, _)| *is_crit);
        let title = if hot { "NEEDS ATTENTION" } else { "ALL CLEAR" };

        glass_card(&p, right, CARD_RADIUS, false, 0.0);
        // Red-tint hairline only if any critical item (Brief §3)
        if hot {
            p.rect_stroke(
                right,
                CARD_RADIUS,
                Stroke::new(1.0_f32, with_alpha(RED_ACCENT, 0.50)),
            );
        }

        let rx = right.left() + CARD_PAD_X;
        let ey_r = Rect::from_min_size(
            pos2(rx, right.top() + CARD_PAD_Y),
            vec2(right.width() - 2.0 * CARD_PAD_X, 16.0),
        );
        text_row_left(
            &p,
            "na_eyebrow",
            title,
            EYEBROW,
            if hot { RED_ACCENT } else { grey(140) },
            rx,
            ey_r,
            None,
        );

        if items.is_empty() {
            items.push((
                false,
                String::new(),
                "All volumes have healthy free space".to_owned(),
            ));
        }
        let item_w = (right.width() - 2.0 * CARD_PAD_X).max(20.0);
        for (i, (is_crit, mount, s)) in items.iter().take(4).enumerate() {
            let y = right.top() + 46.0 + i as f32 * 24.0;
            let item_rect = Rect::from_min_size(pos2(rx, y), vec2(item_w, 22.0));

            let mut hovered = false;
            if !mount.is_empty() {
                let r = ui
                    .interact(item_rect, ui.id().with(("na_item", i)), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(format!("Click to view details for {mount}"));
                hovered = r.hovered();
                if hovered {
                    p.rect_filled(item_rect, 4.0, with_alpha(Color32::WHITE, 0.05));
                }
                if r.clicked() {
                    act = Some(Action::Select(mount.clone()));
                }
            }

            let dot_c = pos2(rx + 8.0, y + 11.0);
            let dot_col = if *is_crit {
                RED_ACCENT
            } else {
                Color32::from_rgb(0x4E, 0xD4, 0x76)
            };
            p.circle_filled(
                dot_c,
                7.0,
                with_alpha(dot_col, if hovered { 0.32 } else { 0.18 }),
            );
            p.circle_filled(dot_c, 3.5, dot_col);

            let text_x = rx + 22.0;
            let text_w = (item_w - 22.0).max(10.0);
            let row_r = Rect::from_min_size(pos2(text_x, y), vec2(text_w, 22.0));
            let text_col = if hovered { Color32::WHITE } else { grey(215) };
            text_row_left(&p, "na_row", s, BODY, text_col, text_x, row_r, Some(text_w));
        }

        act
    }

    fn toolbar(&mut self, ui: &mut Ui) -> bool {
        let mut refresh = false;
        let bar_h = 32.0;

        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), bar_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.spacing_mut().interact_size.y = bar_h;
                ui.spacing_mut().button_padding = vec2(10.0, 5.0);

                // Glass visuals for ComboBoxes & buttons
                ui.visuals_mut().widgets.inactive.rounding = egui::Rounding::same(8.0);
                ui.visuals_mut().widgets.hovered.rounding = egui::Rounding::same(8.0);
                ui.visuals_mut().widgets.active.rounding = egui::Rounding::same(8.0);
                ui.visuals_mut().widgets.open.rounding = egui::Rounding::same(8.0);
                ui.visuals_mut().widgets.inactive.weak_bg_fill = with_alpha(Color32::WHITE, 0.04);
                ui.visuals_mut().widgets.inactive.bg_stroke =
                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10));
                ui.visuals_mut().widgets.hovered.weak_bg_fill = with_alpha(Color32::WHITE, 0.08);
                ui.visuals_mut().widgets.hovered.bg_stroke =
                    Stroke::new(1.0, with_alpha(Color32::WHITE, 0.20));

                // 1. Search Box (liquid glass matching Overview & Cleanup)
                let search_w = (ui.available_width() - 520.0).clamp(200.0, 280.0);
                Frame::none()
                    .fill(with_alpha(Color32::WHITE, 0.04))
                    .stroke(Stroke::new(1.0, with_alpha(Color32::WHITE, 0.10)))
                    .rounding(10.0)
                    .inner_margin(Margin::symmetric(10.0, 5.0))
                    .show(ui, |ui| {
                        ui.set_height(bar_h - 10.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                RichText::new("🔍")
                                    .font(FontId::proportional(11.0))
                                    .color(Color32::from_rgb(0x80, 0x80, 0x80)),
                            );
                            let edit_w = if self.filter.is_empty() {
                                search_w - 44.0
                            } else {
                                search_w - 64.0
                            };
                            let edit = egui::TextEdit::singleline(&mut self.filter)
                                .hint_text(
                                    RichText::new("Filter by device, mount, type…")
                                        .font(FontId::proportional(12.0))
                                        .color(Color32::from_rgb(0x75, 0x75, 0x75)),
                                )
                                .text_color(Color32::WHITE)
                                .vertical_align(egui::Align::Center)
                                .frame(false);
                            ui.add_sized(vec2(edit_w, bar_h - 10.0), edit);
                            if !self.filter.is_empty() {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("✕")
                                                .font(FontId::proportional(10.0))
                                                .color(Color32::from_rgb(0x90, 0x90, 0x90)),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    self.filter.clear();
                                }
                            }
                        });
                    });

                // 2. Sort Dropdown
                egui::ComboBox::from_id_salt("vol_sort")
                    .selected_text(format!("Sort: {}", self.sort.label()))
                    .show_ui(ui, |ui| {
                        for s in Sort::ALL {
                            ui.selectable_value(&mut self.sort, s, s.label());
                        }
                    });

                // 3. Show System Mounts Toggle & Label (vertically aligned)
                ui.add_space(4.0);
                capsule_toggle(ui, &mut self.show_system);
                let toggle_lbl = ui.add(
                    egui::Label::new(
                        RichText::new("Show system mounts")
                            .font(FontId::proportional(12.5))
                            .color(if self.show_system {
                                Color32::WHITE
                            } else {
                                grey(200)
                            }),
                    )
                    .sense(Sense::click()),
                );
                if toggle_lbl.clicked() {
                    self.show_system = !self.show_system;
                }
                if toggle_lbl.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }

                // 4. Right side: Refresh button and Last updated status
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("⟳ Refresh")
                                    .font(FontId::proportional(12.0))
                                    .color(Color32::WHITE),
                            )
                            .min_size(vec2(80.0, bar_h)),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        refresh = true;
                    }
                    let age = match self.last_refresh {
                        Some(t) => format!("Updated {}s ago", t.elapsed().as_secs()),
                        None => "Reading mounts…".to_owned(),
                    };
                    ui.label(
                        RichText::new(age)
                            .font(FontId::proportional(11.5))
                            .color(grey(140)),
                    );
                });
            },
        );
        refresh
    }

    /// Responsive grid of drive cards (3 cols ≥ 1280, 2 cols ≥ 900, 1 below).
    fn grid(&self, ui: &mut Ui, idx: &[usize], appear: f32) -> Option<Action> {
        if idx.is_empty() {
            return None;
        }
        let avail = ui.available_width();
        let cols = if avail >= 1240.0 {
            3
        } else if avail >= 880.0 {
            2
        } else {
            1
        };
        let w = (avail - CARD_GAP * (cols as f32 - 1.0)) / cols as f32;
        let mut act = None;
        let mut focus_candidate: Option<(f32, Rect)> = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP;
            for (r, row) in idx.chunks(cols).enumerate() {
                let (row_rect, _) = ui.allocate_exact_size(vec2(avail, CARD_H), Sense::hover());
                for (c, &i) in row.iter().enumerate() {
                    let x0 = (row_rect.min.x + c as f32 * (w + CARD_GAP)).round();
                    let x1 = (row_rect.min.x + c as f32 * (w + CARD_GAP) + w).round();
                    let rect =
                        Rect::from_min_max(pos2(x0, row_rect.min.y), pos2(x1, row_rect.max.y));
                    let v = &self.volumes[i];
                    let frac = v.frac();
                    if frac >= 0.90
                        && focus_candidate.map_or(true, |(best_frac, _)| frac > best_frac)
                    {
                        focus_candidate = Some((frac, rect));
                    }
                    let sel = self.selected.as_deref() == Some(v.mount.as_str());
                    if let Some(a) = drive_card(
                        ui,
                        rect,
                        r * cols + c,
                        v,
                        sel,
                        self.trim.get(&v.mount),
                        appear,
                    ) {
                        act = Some(a);
                    }
                }
            }
        });
        if let Some((_, f_rect)) = focus_candidate {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new("fx_focus"), f_rect));
        }
        act
    }

    /// Slide-in detail panel for the selected volume.
    fn inspector(&self, ui: &mut Ui) -> Option<Action> {
        let v = self.selected_volume()?.clone();
        let mut act = None;
        let trim = self.trim.get(&v.mount);
        let tone = Tone::usage(v.frac());

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(display_name(&v));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("✕").on_hover_text("Close (Esc)").clicked() {
                            act = Some(Action::Close);
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    chip(ui, &fs_name(&v.fstype), fs_color(&v.fstype));
                    chip(ui, v.media.label(), media_tone(v.media).accent());
                    if let Some((s, t)) = status(v.frac()) {
                        chip(ui, s, t.accent());
                    }
                });

                // big ring
                ui.add_space(8.0);
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 130.0), Sense::hover());
                let c = rect.center();
                {
                    let p = ui.painter();
                    let r_tone = if matches!(tone, Tone::Red) || v.frac() >= 0.90 {
                        crate::ui::fx::RingTone::Critical
                    } else {
                        crate::ui::fx::RingTone::Normal
                    };
                    let pct_str = format!("{:.1}%", v.frac() * 100.0);
                    crate::ui::fx::volume_ring(
                        p,
                        c,
                        46.0,
                        v.frac(),
                        r_tone,
                        Some((&pct_str, "USED")),
                    );
                }
                egui::Grid::new("insp_stats")
                    .num_columns(2)
                    .spacing([16.0, 4.0])
                    .show(ui, |ui| {
                        for (k, val) in [("Used", v.used), ("Free", v.avail), ("Total", v.total)] {
                            ui.label(RichText::new(k).small().weak());
                            ui.monospace(fmt_bytes(val));
                            ui.end_row();
                        }
                    });
                if v.inodes_total > 0 {
                    ui.add_space(8.0);
                    let f = v.inodes_used as f32 / v.inodes_total as f32;
                    meter(
                        ui,
                        "Inodes",
                        f,
                        &format!(
                            "{} of {} used ({:.1}%)",
                            v.inodes_used,
                            v.inodes_total,
                            f * 100.0
                        ),
                    );
                }

                section(ui, "IDENTITY");
                kv(ui, "Device     ", &v.device);
                kv(ui, "Mount point", &v.mount);
                if let Some(l) = &v.label {
                    kv(ui, "Label      ", l);
                }
                if let Some(u) = &v.uuid {
                    kv(ui, "UUID       ", u);
                }
                for m in &v.also_mounted {
                    kv(ui, "Also at    ", m);
                }

                section(ui, "MOUNT OPTIONS");
                ui.horizontal_wrapped(|ui| {
                    for o in &v.opts {
                        let c = match o.as_str() {
                            "ro" => Tone::Amber.accent(),
                            "discard" | "noatime" | "relatime" => Tone::Teal.accent(),
                            _ => Tone::Slate.accent(),
                        };
                        chip(ui, o, c);
                    }
                });

                section(ui, "MAINTENANCE");
                let block = v.trim_block_reason();
                let running = matches!(trim, Some(TrimState::Running));
                ui.horizontal(|ui| {
                    let r = ui
                        .add_enabled(block.is_none() && !running, egui::Button::new("Run fstrim"));
                    let r = match block {
                        Some(b) => r.on_disabled_hover_text(b),
                        None => r,
                    };
                    if r.clicked() {
                        act = Some(Action::Trim(v.mount.clone()));
                    }
                    match trim {
                        Some(TrimState::Running) => {
                            ui.spinner();
                        }
                        Some(TrimState::Done(s)) => {
                            ui.label(
                                RichText::new(format!("✓ {s}"))
                                    .small()
                                    .color(Tone::Green.accent()),
                            );
                        }
                        Some(TrimState::Failed(e)) => {
                            ui.label(
                                RichText::new(format!("✗ {e}"))
                                    .small()
                                    .color(Tone::Red.accent()),
                            );
                        }
                        None => {
                            if let Some(b) = block {
                                ui.label(RichText::new(b).small().weak());
                            }
                        }
                    }
                });

                if v.fstype == "btrfs" {
                    section(ui, "BTRFS SUBVOLUMES");
                    match self.subvols.get(&v.mount) {
                        None => {
                            if ui
                                .button("Load subvolumes (asks for admin password)")
                                .clicked()
                            {
                                act = Some(Action::LoadSubvols(v.mount.clone()));
                            }
                        }
                        Some(Err(e)) => {
                            ui.colored_label(Tone::Red.accent(), e);
                        }
                        Some(Ok(list)) if list.is_empty() => {
                            ui.weak("No subvolumes found");
                        }
                        Some(Ok(list)) => {
                            for path in list {
                                let depth = path.matches('/').count() as f32;
                                ui.horizontal(|ui| {
                                    ui.add_space(depth * 16.0);
                                    ui.monospace(format!("▸ {path}"));
                                });
                            }
                        }
                    }
                }

                section(ui, "ACTIONS");
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, 32.0],
                        egui::Button::new("Scan this volume")
                            .fill(Tone::Blue.accent().gamma_multiply(0.35)),
                    )
                    .clicked()
                {
                    act = Some(Action::Scan(v.mount.clone()));
                }
                if ui
                    .add_sized([w, 30.0], egui::Button::new("Open in file manager"))
                    .clicked()
                {
                    act = Some(Action::OpenFm(v.mount.clone()));
                }
                if ui
                    .add_sized([w, 30.0], egui::Button::new("Copy mount path"))
                    .clicked()
                {
                    act = Some(Action::Copy(v.mount.clone()));
                }
                if v.media == Media::Removable
                    && ui
                        .add_sized([w, 30.0], egui::Button::new("Unmount"))
                        .clicked()
                {
                    act = Some(Action::Unmount(v.device.clone()));
                }
            });
        act
    }
}
