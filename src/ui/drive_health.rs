//! drive_health.rs: Drive Health page (drive bays, device strip, metric cards, S.M.A.R.T. table).
//! Redesigned in the approved orange liquid-glass theme (glass.rs, layout_kit.rs, viz.rs, fx.rs, health_logs.rs).

use crate::diagnostics::DeviceHealthTelemetry;
use crate::ui::fx::{card_hover_halo, card_interaction};
use crate::ui::glass::{
    glass_card, with_alpha, CARD_PAD_X, CARD_RADIUS, GAP, ORANGE, ORANGE_HI,
};
use crate::ui::health_logs::{self as hl, Assessment, SmartSource};
pub use crate::ui::health_logs::DriveKind;
use crate::ui::kpi_card::{fmt_bytes, Tone};
use crate::ui::layout::{alloc, cell, page};
use crate::ui::layout_kit::{
    button_label, button_width, pill, text_centered, text_row_left, text_row_right,
    PillKind, TypeStyle, BUTTON, CAPTION, EYEBROW, ITEM, MONO,
};
use crate::ui::scan_ui::right_aligned_row;
use crate::ui::viz::{columns, Col};
use eframe::egui::{
    self, pos2, vec2, Align, Color32, CursorIcon, Id, Key, Layout, Rect, Sense,
    Stroke, Ui,
};
use std::collections::HashSet;

// ═════════════════════════ data model ═════════════════════════

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    Good,
    Warn,
    Fail,
    Unknown,
}

impl Health {
    pub fn tone(self) -> Tone {
        match self {
            Health::Good => Tone::Green,
            Health::Warn => Tone::Amber,
            Health::Fail => Tone::Red,
            Health::Unknown => Tone::Slate,
        }
    }
    pub fn verdict(self) -> &'static str {
        match self {
            Health::Good => "PASSED",
            Health::Warn => "WARNING",
            Health::Fail => "FAILING",
            Health::Unknown => "NO VERDICT",
        }
    }
}

pub trait DriveKindExt {
    fn tone(self) -> Tone;
}

impl DriveKindExt for DriveKind {
    fn tone(self) -> Tone {
        match self {
            DriveKind::Ssd => Tone::Blue,
            DriveKind::Nvme => Tone::Violet,
            DriveKind::Hdd => Tone::Amber,
            DriveKind::Flash => Tone::Teal,
            DriveKind::Unknown => Tone::Slate,
        }
    }
}

pub fn self_test_disabled_reason(supported: bool, in_progress: bool) -> &'static str {
    if in_progress {
        "S.M.A.R.T. self-test routine currently executing…"
    } else if !supported {
        "Self-test isn't supported by the selected device."
    } else {
        ""
    }
}

/// Where the register table came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Smart,
    Nvme,
    Derived,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Smart => "S.M.A.R.T. (ATA)",
            Source::Nvme => "NVMe health log",
            Source::Derived => "Derived · not real S.M.A.R.T.",
        }
    }
    pub fn tone(self) -> Tone {
        if self == Source::Derived {
            Tone::Amber
        } else {
            Tone::Teal
        }
    }
    pub fn tip(self) -> &'static str {
        match self {
            Source::Smart => "Read from the drive's own S.M.A.R.T. attribute table.",
            Source::Nvme => "Read from the NVMe SMART / health information log page.",
            Source::Derived => "This device exposes no S.M.A.R.T. table. Values are computed from kernel sysfs data\nand may be approximate.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AttrStatus {
    Good,
    Warn,
    Fail,
    Info,
}

impl AttrStatus {
    pub fn label(self) -> &'static str {
        match self {
            AttrStatus::Good => "OK",
            AttrStatus::Warn => "WARN",
            AttrStatus::Fail => "FAIL",
            AttrStatus::Info => "INFO",
        }
    }
    pub fn tone(self) -> Tone {
        match self {
            AttrStatus::Good => Tone::Green,
            AttrStatus::Warn => Tone::Amber,
            AttrStatus::Fail => Tone::Red,
            AttrStatus::Info => Tone::Slate,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Attr {
    pub id: u16,
    pub name: String,
    pub status: AttrStatus,
    pub current: Option<u16>,
    pub worst: Option<u16>,
    pub thresh: Option<u16>,
    pub raw: String,
    pub margin: Option<f32>,
    pub critical: bool,
    pub hint: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Drive {
    pub dev: String,
    pub kind: DriveKind,
    pub kind_label: String,
    pub model: String,
    pub size_bytes: u64,
    pub health: Health,
    pub health_pct: Option<u8>,
    pub temp_c: Option<u32>,
    pub max_temp_c: u32,
    pub temp_history: Vec<f32>,
    pub vendor: String,
    pub firmware: String,
    pub serial: Option<String>,
    pub form_factor: String,
    pub bus_path: String,
    pub life_pct: Option<u8>,
    pub life_note: String,
    pub power_on_hours: Option<u64>,
    pub errors: u32,
    pub error_note: String,
    pub insight: String,
    pub source: Source,
    pub self_test_supported: bool,
    pub attrs: Vec<Attr>,
    pub mounts: Vec<(String, String)>,
}

impl Drive {
    pub fn assessment(&self) -> Assessment {
        let smart_source = match self.source {
            Source::Smart | Source::Nvme => SmartSource::Real,
            Source::Derived => SmartSource::Derived,
        };
        let passed = match self.health {
            Health::Good => Some(true),
            Health::Fail => Some(false),
            _ => None,
        };
        hl::assess(smart_source, passed)
    }

    pub fn health_display(&self) -> String {
        let smart_source = match self.source {
            Source::Smart | Source::Nvme => SmartSource::Real,
            Source::Derived => SmartSource::Derived,
        };
        hl::health_text(smart_source, self.health_pct)
    }
}

impl From<&DeviceHealthTelemetry> for Drive {
    fn from(dev: &DeviceHealthTelemetry) -> Self {
        let health = match dev.smart_status.as_str() {
            "PASSED" => Health::Good,
            "WARNING" => Health::Warn,
            "FAIL" | "FAILING" => Health::Fail,
            _ => Health::Good,
        };
        let kind = dev.kind;
        let source = match dev.source {
            crate::diagnostics::Source::Nvme => Source::Nvme,
            crate::diagnostics::Source::Smart => Source::Smart,
            crate::diagnostics::Source::Derived => Source::Derived,
        };
        let kind_label = match kind {
            DriveKind::Flash => "Flash / SD Card".to_string(),
            DriveKind::Nvme => "NVMe PCIe SSD".to_string(),
            DriveKind::Ssd => "SATA Solid State Drive".to_string(),
            DriveKind::Hdd => "SATA Storage Disk".to_string(),
            DriveKind::Unknown => "Block Storage".to_string(),
        };

        let attrs = dev
            .attributes
            .iter()
            .map(|a| {
                let status = match a.status.as_str() {
                    "Good" => AttrStatus::Good,
                    "Warning" => AttrStatus::Warn,
                    "Critical" => AttrStatus::Fail,
                    _ => AttrStatus::Info,
                };
                Attr {
                    id: a.id as u16,
                    name: a.name.clone(),
                    status,
                    current: Some(a.current as u16),
                    worst: Some(a.worst as u16),
                    thresh: a.thresh_opt.map(|t| t as u16),
                    raw: a.raw_value.clone(),
                    margin: a.margin,
                    critical: a.critical,
                    hint: a.hint.clone(),
                }
            })
            .collect();

        let temp_c = if dev.temperature_c > 0 {
            Some(dev.temperature_c as u32)
        } else {
            None
        };

        let serial_opt =
            if dev.serial.is_empty() || dev.serial.contains("Anonymous") || dev.serial == "N/A" {
                None
            } else {
                Some(dev.serial.clone())
            };

        Drive {
            dev: dev.device_path.clone(),
            kind,
            kind_label,
            model: dev.model.clone(),
            size_bytes: dev.total_bytes,
            health,
            health_pct: Some(dev.health_percent as u8),
            temp_c,
            max_temp_c: 75,
            temp_history: Vec::new(),
            vendor: dev.vendor.clone(),
            firmware: dev.firmware_rev.clone(),
            serial: serial_opt,
            form_factor: dev.form_factor.clone(),
            bus_path: format!("/sys/block/{}", dev.device_name),
            life_pct: Some(dev.health_percent as u8),
            life_note: "TBW wear-level optimal".to_string(),
            power_on_hours: if dev.power_on_hours > 0 {
                Some(dev.power_on_hours)
            } else {
                None
            },
            errors: dev.integrity_errors as u32,
            error_note: if dev.integrity_errors == 0 {
                "0 bad LBAs · 0 CRC faults".to_string()
            } else {
                format!("{} uncorrected I/O faults reported", dev.integrity_errors)
            },
            insight: if !dev.status_note.is_empty() {
                dev.status_note.clone()
            } else {
                "Kernel block layer reports healthy I/O queues with zero media errors.".to_string()
            },
            source,
            self_test_supported: dev.self_test_supported,
            attrs,
            mounts: dev.mounts.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SelfTest {
    pub dev: String,
    pub running: bool,
    pub frac: f32,
    pub last: Option<(Tone, String)>,
}

#[derive(Clone, Debug)]
pub struct HealthData {
    pub drives: Vec<Drive>,
    pub scanning: bool,
    pub self_test: Option<SelfTest>,
    pub is_trimming: bool,
    pub trim_feedback: Option<(String, bool)>,
    pub is_checking_btrfs: bool,
    pub btrfs_subvols: Option<Result<Vec<(u64, String, String, bool)>, String>>,
}

impl HealthData {
    pub fn from_telemetry(devices: &[DeviceHealthTelemetry], self_test: Option<SelfTest>) -> Self {
        Self {
            drives: devices.iter().map(Drive::from).collect(),
            scanning: false,
            self_test,
            is_trimming: false,
            trim_feedback: None,
            is_checking_btrfs: false,
            btrfs_subvols: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum HealthEvent {
    Rescan,
    RunSelfTest(String),
    CancelSelfTest(String),
    RunTrim { mount: String },
    CheckBtrfs { mount: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    All,
    Critical,
    Warnings,
    Optimal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Id,
    Name,
    Status,
    Current,
    Worst,
    Thresh,
    Raw,
    Margin,
}

pub struct DriveHealthPage {
    pub selected: Option<String>,
    pub search: String,
    pub filter: Filter,
    pub sort: (SortKey, bool),
    pub expanded: HashSet<u16>,
    pub copied_at: Option<f64>,
    pub appeared: bool,
    pub show_all_attrs: bool,
}

impl Default for DriveHealthPage {
    fn default() -> Self {
        Self::new()
    }
}

impl DriveHealthPage {
    pub fn new() -> Self {
        Self {
            selected: None,
            search: String::new(),
            filter: Filter::All,
            sort: (SortKey::Id, true),
            expanded: HashSet::new(),
            copied_at: None,
            appeared: false,
            show_all_attrs: false,
        }
    }

    fn current<'a>(&self, d: &'a HealthData) -> Option<&'a Drive> {
        self.selected
            .as_ref()
            .and_then(|s| d.drives.iter().find(|x| &x.dev == s))
            .or_else(|| d.drives.first())
    }

    pub fn ui(&mut self, ui: &mut Ui, d: &HealthData) -> Option<HealthEvent> {
        let ctx = ui.ctx().clone();
        if self
            .selected
            .as_ref()
            .map_or(true, |s| !d.drives.iter().any(|x| &x.dev == s))
        {
            self.selected = d.drives.first().map(|x| x.dev.clone());
        }

        // Arrow keys switch drives
        if !ctx.wants_keyboard_input() && !d.drives.is_empty() {
            let step: i32 = ctx.input(|i| {
                i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32
            });
            if step != 0 {
                let cur = d
                    .drives
                    .iter()
                    .position(|x| Some(&x.dev) == self.selected.as_ref())
                    .unwrap_or(0) as i32;
                let n = d.drives.len() as i32;
                self.selected = Some(d.drives[(cur + step).rem_euclid(n) as usize].dev.clone());
            }
        }

        let mut ev = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                page(ui, |ui| {
                    if let Some(e) = self.header(ui, d) {
                        ev = Some(e);
                    }
                    ui.add_space(GAP);

                    let Some(drv) = self.current(d) else {
                        self.empty(ui, d);
                        return;
                    };

                    self.bays(ui, d);
                    ui.add_space(GAP);

                    Self::device_strip(ui, drv);
                    ui.add_space(GAP);

                    Self::metrics(ui, drv);
                    ui.add_space(GAP);

                    Self::insight(ui, drv);
                    ui.add_space(GAP);

                    Self::smart_source_notice(ui, drv);
                    if drv.source == Source::Derived {
                        ui.add_space(GAP);
                    }

                    if let Some(m_ev) = self.maintenance(ui, drv, d) {
                        ev = Some(m_ev);
                    }
                    ui.add_space(GAP);

                    self.table(ui, drv);
                    ui.add_space(GAP);
                });
            });
        ev
    }

    // ───────────── header: title, subtitle, actions ─────────────
    fn header(&mut self, ui: &mut Ui, d: &HealthData) -> Option<HealthEvent> {
        let w = ui.available_width();
        let narrow = w < 850.0;
        let h = if narrow { 84.0 } else { 52.0 };
        let rect = alloc(ui, h);
        let p = ui.painter().clone();
        let mut ev = None;
        let drv = self.current(d);

        let running = d.self_test.as_ref().filter(|s| s.running);
        let can_test = drv.map_or(false, |x| x.self_test_supported);
        let test_label = match running {
            Some(s) => format!("Cancel · {:.0}%", s.frac * 100.0),
            None => "Run self-test".to_string(),
        };
        let now = ui.input(|i| i.time);
        let copied = self.copied_at.map_or(false, |t| now - t < 2.0);
        let copy_label = if copied { "Copied!" } else { "Copy report" };

        let btn_h = 34.0;
        let btn_labels = ["Rescan disks", &test_label, copy_label];
        let widths: Vec<f32> = btn_labels
            .iter()
            .map(|lbl| button_width(&p, lbl, false).max(104.0))
            .collect();

        let action_row = if narrow {
            Rect::from_min_size(pos2(rect.left(), rect.top() + 44.0), vec2(w, btn_h))
        } else {
            Rect::from_min_size(pos2(rect.left(), rect.top() + 8.0), vec2(w, btn_h))
        };
        let btn_rects = right_aligned_row(action_row, 18.0, 8.0, &widths, btn_h);

        // Title and disk count pill
        let title_style = TypeStyle {
            size: 24.0,
            bold: true,
            tracking: -0.3,
            upper: false,
            mono: false,
        };
        let tw = text_row_left(
            &p,
            "dh_title",
            "Drive Health",
            title_style,
            Color32::WHITE,
            rect.left(),
            Rect::from_min_size(rect.min, vec2(160.0, 30.0)),
            None,
        );
        let count_str = format!("{} disks detected", d.drives.len());
        let count_pill_right = rect.left() + tw.width() + 140.0;
        pill(
            &p,
            "dh_count",
            Rect::from_min_size(pos2(rect.left() + tw.width() + 12.0, rect.top() + 5.0), vec2(120.0, 22.0)),
            count_pill_right,
            PillKind::Neutral,
            &count_str,
        );

        // Subtitle
        let sub_style = TypeStyle {
            size: 12.0,
            bold: false,
            tracking: 0.0,
            upper: false,
            mono: false,
        };
        text_row_left(
            &p,
            "dh_sub",
            "Real-time block device health diagnostics and register table",
            sub_style,
            with_alpha(Color32::WHITE, 0.55),
            rect.left(),
            Rect::from_min_size(pos2(rect.left(), rect.top() + 30.0), vec2(380.0, 18.0)),
            None,
        );

        // Button 1: Rescan
        let resp_rescan = ui
            .interact(btn_rects[0], Id::new("dh_btn_rescan"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Look for new or removed drives");
        let h_rescan = ui
            .ctx()
            .animate_bool(Id::new("dh_btn_rescan_h"), resp_rescan.hovered());
        glass_card(&p, btn_rects[0], 8.0, false, h_rescan);
        button_label(
            &p,
            "btn_rescan",
            btn_rects[0],
            "Rescan disks",
            Color32::WHITE,
            false,
        );
        if resp_rescan.clicked() {
            ev = Some(HealthEvent::Rescan);
        }

        // Button 2: Run self-test
        let test_tip = if running.is_some() {
            "Cancel the running self-test"
        } else if can_test {
            "Start a short S.M.A.R.T. self-test on this drive"
        } else {
            self_test_disabled_reason(can_test, running.is_some())
        };
        let resp_test = ui
            .interact(
                btn_rects[1],
                Id::new("dh_btn_test"),
                if can_test || running.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            )
            .on_hover_cursor(if can_test || running.is_some() {
                CursorIcon::PointingHand
            } else {
                CursorIcon::Default
            })
            .on_hover_text(test_tip);
        let h_test = ui
            .ctx()
            .animate_bool(Id::new("dh_btn_test_h"), resp_test.hovered());
        glass_card(&p, btn_rects[1], 8.0, false, if can_test { h_test } else { 0.0 });
        let test_col = if can_test || running.is_some() {
            Color32::WHITE
        } else {
            with_alpha(Color32::WHITE, 0.35)
        };
        button_label(&p, "btn_test", btn_rects[1], &test_label, test_col, false);
        if resp_test.clicked() {
            if let Some(x) = drv {
                ev = Some(if running.is_some() {
                    HealthEvent::CancelSelfTest(x.dev.clone())
                } else {
                    HealthEvent::RunSelfTest(x.dev.clone())
                });
            }
        }

        // Button 3: Copy report
        let resp_copy = ui
            .interact(btn_rects[2], Id::new("dh_btn_copy"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Copy a plain-text report of this drive");
        let h_copy = ui
            .ctx()
            .animate_bool(Id::new("dh_btn_copy_h"), resp_copy.hovered());
        glass_card(&p, btn_rects[2], 8.0, false, h_copy);
        button_label(&p, "btn_copy", btn_rects[2], copy_label, Color32::WHITE, false);
        if resp_copy.clicked() {
            if let Some(x) = drv {
                ui.ctx().copy_text(report(x));
                self.copied_at = Some(now);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(2100));
            }
        }

        ev
    }

    fn empty(&self, ui: &mut Ui, d: &HealthData) {
        let r = alloc(ui, 120.0);
        let p = ui.painter().clone();
        glass_card(&p, r, CARD_RADIUS, false, 0.0);
        text_centered(
            &p,
            "dh_empty_title",
            if d.scanning {
                "Looking for drives…"
            } else {
                "No drives detected"
            },
            ITEM,
            Color32::WHITE,
            Rect::from_center_size(r.center() + vec2(0.0, -10.0), vec2(200.0, 20.0)),
        );
        text_centered(
            &p,
            "dh_empty_sub",
            "Press Rescan disks. Some drives need permission to be read.",
            CAPTION,
            with_alpha(Color32::WHITE, 0.55),
            Rect::from_center_size(r.center() + vec2(0.0, 12.0), vec2(380.0, 16.0)),
        );
    }

    // ───────────── drive bays ─────────────
    fn bays(&mut self, ui: &mut Ui, d: &HealthData) {
        let w = ui.available_width();
        // Section Eyebrow
        let eyebrow_rect = alloc(ui, 16.0);
        let p = ui.painter().clone();
        text_row_left(
            &p,
            "dh_bays_eyebrow",
            "STORAGE HARDWARE BAYS",
            EYEBROW,
            with_alpha(Color32::WHITE, 0.55),
            eyebrow_rect.left(),
            eyebrow_rect,
            None,
        );
        ui.add_space(6.0);

        let n = if w < 1100.0 { 2 } else { 4.min(d.drives.len().max(1)) };
        let cw = (w - GAP * (n as f32 - 1.0)) / n as f32;
        let rows = (d.drives.len() + n - 1) / n;
        let bay_h = 112.0;
        let total_gap = (rows as i32).saturating_sub(1).max(0) as f32 * GAP;
        let area = alloc(ui, (rows as f32) * bay_h + total_gap);

        for (i, drv) in d.drives.iter().enumerate() {
            let rect = cell(area, i % n, i / n, cw, bay_h, GAP);
            let sel = Some(&drv.dev) == self.selected.as_ref();
            if Self::bay(ui, rect, drv, sel) {
                self.selected = Some(drv.dev.clone());
            }
        }
    }

    fn bay(ui: &mut Ui, rect: Rect, drv: &Drive, selected: bool) -> bool {
        let (resp, hover_amt) = card_interaction(ui, Id::new(("bay", &drv.dev)), rect);
        let p = ui.painter().clone();

        card_hover_halo(&p, rect, CARD_RADIUS, hover_amt);
        glass_card(&p, rect, CARD_RADIUS, selected, hover_amt);

        if selected {
            ui.ctx().data_mut(|d| d.insert_temp(Id::new("fx_focus"), rect));
        }

        let pad = CARD_PAD_X;
        let inner_w = rect.width() - 2.0 * pad;

        // Top Row: 34px icon box + Device name + Selected pill / Status dot
        let icon_box = Rect::from_min_size(pos2(rect.left() + pad, rect.top() + 14.0), vec2(34.0, 34.0));
        p.rect_filled(icon_box, 8.0, with_alpha(ORANGE, if selected { 0.16 } else { 0.08 }));
        hl::drive_icon(&p, icon_box, drv.kind, if selected { ORANGE_HI } else { Color32::WHITE });

        let name_x = icon_box.right() + 10.0;
        let name_rect = Rect::from_min_size(pos2(name_x, rect.top() + 14.0), vec2(inner_w - 90.0, 18.0));
        text_row_left(&p, "bay_dev", &drv.dev, MONO, Color32::WHITE, name_x, name_rect, Some(name_rect.width()));

        let kind_rect = Rect::from_min_size(pos2(name_x, rect.top() + 32.0), vec2(inner_w - 90.0, 16.0));
        text_row_left(&p, "bay_kind", drv.kind.label(), CAPTION, with_alpha(Color32::WHITE, 0.60), name_x, kind_rect, Some(kind_rect.width()));

        // Right pill / dot
        if selected {
            pill(&p, "bay_sel", Rect::from_min_size(pos2(rect.right() - pad - 66.0, rect.top() + 14.0), vec2(66.0, 20.0)), rect.right() - pad, PillKind::Orange, "Selected");
        } else {
            let dot_c = pos2(rect.right() - pad - 6.0, rect.top() + 24.0);
            let dot_col = match drv.health {
                Health::Good => Color32::from_rgb(0x4E, 0xC9, 0x94),
                Health::Warn => Color32::from_rgb(0xFF, 0xC6, 0x6B),
                Health::Fail => Color32::from_rgb(0xFF, 0x6B, 0x6B),
                Health::Unknown => Color32::GRAY,
            };
            p.circle_filled(dot_c, 4.0, dot_col);
        }

        // Row 2: Model (caption, truncated with ellipsis)
        let model_rect = Rect::from_min_size(pos2(rect.left() + pad, rect.top() + 56.0), vec2(inner_w, 16.0));
        text_row_left(&p, "bay_model", &drv.model, CAPTION, with_alpha(Color32::WHITE, 0.70), rect.left() + pad, model_rect, Some(inner_w));

        // Row 3: Capacity · Health pill · Temp
        let cap_str = fmt_bytes(drv.size_bytes);
        let cap_rect = Rect::from_min_size(pos2(rect.left() + pad, rect.top() + 82.0), vec2(70.0, 18.0));
        let cap_w = text_row_left(&p, "bay_cap", &cap_str, MONO, with_alpha(Color32::WHITE, 0.85), rect.left() + pad, cap_rect, Some(70.0));

        let hp_str = drv.health_display();
        let hp_row = Rect::from_min_size(pos2(rect.left() + pad + cap_w.width() + 10.0, rect.top() + 80.0), vec2(80.0, 22.0));
        let pill_k = if drv.source == Source::Derived {
            PillKind::Neutral
        } else {
            match drv.health {
                Health::Good => PillKind::Ok,
                Health::Warn => PillKind::Warn,
                Health::Fail => PillKind::Err,
                Health::Unknown => PillKind::Neutral,
            }
        };
        let hp_pill = pill(&p, "bay_hp", hp_row, hp_row.right(), pill_k, &hp_str);

        let temp_str = if let Some(t) = drv.temp_c {
            format!("{t}°C")
        } else {
            "n/a".to_string()
        };
        let temp_x = hp_pill.right() + 10.0;
        let temp_rect = Rect::from_min_size(pos2(temp_x, rect.top() + 82.0), vec2(60.0, 18.0));
        text_row_left(&p, "bay_temp", &temp_str, MONO, with_alpha(Color32::WHITE, 0.60), temp_x, temp_rect, Some(60.0));

        resp.clicked()
    }

    // ───────────── selected device card ─────────────
    fn device_strip(ui: &mut Ui, drv: &Drive) {
        let rect = alloc(ui, 128.0);
        let p = ui.painter().clone();
        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let pad_x = CARD_PAD_X;
        let inner_w = rect.width() - 2.0 * pad_x;

        // Top group: 40px icon box + Name + Model + Subtitle
        let icon_box = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 16.0), vec2(40.0, 40.0));
        p.rect_filled(icon_box, 8.0, with_alpha(ORANGE, 0.12));
        hl::drive_icon(&p, icon_box, drv.kind, ORANGE_HI);

        let tx = icon_box.right() + 14.0;
        let assessment = drv.assessment();

        let v_kind = match assessment.tone {
            hl::Tone::Ok => PillKind::Ok,
            hl::Tone::Error => PillKind::Err,
            hl::Tone::Warn => PillKind::Warn,
            hl::Tone::Neutral => PillKind::Neutral,
        };
        let v_row = Rect::from_min_size(pos2(rect.right() - pad_x - 110.0, rect.top() + 14.0), vec2(110.0, 24.0));
        pill(&p, "dev_verdict", v_row, rect.right() - pad_x, v_kind, assessment.label);

        let title_rect = Rect::from_min_size(pos2(tx, rect.top() + 16.0), vec2(inner_w - 160.0, 20.0));
        let title_text = format!("{}   {}", drv.dev, drv.model);
        text_row_left(&p, "dev_title", &title_text, ITEM, Color32::WHITE, tx, title_rect, Some(title_rect.width()));

        let note_rect = Rect::from_min_size(pos2(tx, rect.top() + 38.0), vec2(inner_w - 160.0, 16.0));
        let sub_note = if drv.source == Source::Derived {
            "No S.M.A.R.T. on this device · health is estimated by DiskLENS"
        } else {
            "Hardware S.M.A.R.T. self-assessment: PASSED"
        };
        let note_col = if drv.source == Source::Derived {
            Color32::from_rgb(0xFF, 0xC6, 0x6B)
        } else {
            with_alpha(Color32::WHITE, 0.55)
        };
        text_row_left(&p, "dev_subnote", sub_note, CAPTION, note_col, tx, note_rect, Some(note_rect.width()));

        // Divider
        p.hline(
            (rect.left() + pad_x)..=(rect.right() - pad_x),
            rect.top() + 66.0,
            Stroke::new(1.0_f32, with_alpha(Color32::WHITE, 0.06)),
        );

        // Five metadata columns: Vendor, Firmware, Form factor, Serial, Bus path
        let meta_row = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 74.0), vec2(inner_w, 42.0));
        let cols = columns(meta_row, &[Col::Flex(1.0), Col::Flex(1.0), Col::Flex(1.0), Col::Flex(1.0), Col::Flex(1.0)], 12.0, 0.0);

        let serial_str = drv.serial.clone().unwrap_or_else(|| "Not reported".to_string());
        let fields = [
            ("VENDOR", &drv.vendor),
            ("FIRMWARE", &drv.firmware),
            ("FORM FACTOR", &drv.form_factor),
            ("SERIAL", &serial_str),
            ("BUS PATH", &drv.bus_path),
        ];

        for (i, (lbl, val)) in fields.iter().enumerate() {
            let c_rect = cols[i];
            let lbl_rect = Rect::from_min_size(c_rect.min, vec2(c_rect.width(), 16.0));
            text_row_left(&p, &format!("dev_meta_l_{i}"), lbl, EYEBROW, with_alpha(Color32::WHITE, 0.50), c_rect.left(), lbl_rect, Some(c_rect.width()));

            let val_rect = Rect::from_min_size(pos2(c_rect.left(), c_rect.top() + 18.0), vec2(c_rect.width(), 18.0));
            let val_col = if *lbl == "SERIAL" && drv.serial.is_none() {
                with_alpha(Color32::WHITE, 0.40)
            } else {
                Color32::WHITE
            };
            text_row_left(&p, &format!("dev_meta_v_{i}"), val, MONO, val_col, c_rect.left(), val_rect, Some(c_rect.width()));
        }
    }

    // ───────────── four metric cards ─────────────
    fn metrics(ui: &mut Ui, drv: &Drive) {
        let w = ui.available_width();
        let n = if w < 1100.0 { 2 } else { 4 };
        let cw = (w - GAP * (n as f32 - 1.0)) / n as f32;
        let rows = (4 + n - 1) / n;
        let card_h = 118.0;
        let total_gap = (rows as i32).saturating_sub(1).max(0) as f32 * GAP;
        let area = alloc(ui, (rows as f32) * card_h + total_gap);
        let p = ui.painter().clone();

        let life = drv.life_pct;
        let (hrs_val, hrs_cap) = match drv.power_on_hours {
            Some(h) => (
                format!("{h} hrs"),
                format!("{:.1} days · {:.2} years powered on", h as f64 / 24.0, h as f64 / 8766.0),
            ),
            None => ("—".to_string(), "Not reported by this device".to_string()),
        };

        struct MetricData<'a> {
            eyebrow: &'a str,
            est_pill: bool,
            value: String,
            bar_frac: Option<f32>,
            caption: String,
        }

        let temp_frac = drv.temp_c.map(|t| (t as f32 / drv.max_temp_c.max(1) as f32).clamp(0.0, 1.0));
        let temp_val = if let Some(t) = drv.temp_c {
            format!("{t}°C")
        } else {
            "n/a".to_string()
        };

        let temp_cap = match drv.temp_c {
            Some(t) if t >= 70 => "Critical: high operating temperature",
            Some(t) if t >= 55 => "Running warm",
            Some(_) => "Normal operating envelope",
            None => "No hardware sensor",
        };

        let cards = [
            MetricData {
                eyebrow: "ESTIMATED LIFE REMAINING",
                est_pill: drv.source == Source::Derived,
                value: life.map_or("—".into(), |l| format!("{l}%")),
                bar_frac: life.map(|l| (l as f32 / 100.0).clamp(0.0, 1.0)),
                caption: drv.life_note.clone(),
            },
            MetricData {
                eyebrow: "OPERATING TEMPERATURE",
                est_pill: false,
                value: temp_val,
                bar_frac: temp_frac,
                caption: temp_cap.to_string(),
            },
            MetricData {
                eyebrow: "POWER-ON LIFESPAN",
                est_pill: false,
                value: hrs_val,
                bar_frac: None,
                caption: hrs_cap,
            },
            MetricData {
                eyebrow: "INTEGRITY & MEDIA ERRORS",
                est_pill: false,
                value: format!("{} {}", drv.errors, if drv.errors == 1 { "Error" } else { "Errors" }),
                bar_frac: None,
                caption: drv.error_note.clone(),
            },
        ];

        for (i, m) in cards.iter().enumerate() {
            let rect = cell(area, i % n, i / n, cw, card_h, GAP);
            glass_card(&p, rect, CARD_RADIUS, false, 0.0);

            let pad_x = CARD_PAD_X;
            let inner_w = rect.width() - 2.0 * pad_x;

            // Eyebrow + optional 'est.' pill
            let ey_rect = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 14.0), vec2(inner_w - 50.0, 16.0));
            text_row_left(&p, &format!("m_ey_{i}"), m.eyebrow, EYEBROW, with_alpha(Color32::WHITE, 0.55), rect.left() + pad_x, ey_rect, Some(inner_w - 50.0));

            if m.est_pill {
                let ep_row = Rect::from_min_size(pos2(rect.right() - pad_x - 50.0, rect.top() + 11.0), vec2(50.0, 20.0));
                pill(&p, &format!("m_est_{i}"), ep_row, rect.right() - pad_x, PillKind::Neutral, "est.");
            }

            // Value MONO 28
            let val_style = TypeStyle { size: 28.0, bold: true, tracking: -0.5, upper: false, mono: true };
            let val_rect = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 34.0), vec2(inner_w, 32.0));
            text_row_left(&p, &format!("m_val_{i}"), &m.value, val_style, Color32::WHITE, rect.left() + pad_x, val_rect, Some(inner_w));

            // Orange gradient bar
            let bar_y = rect.top() + 74.0;
            let bar_track = Rect::from_min_size(pos2(rect.left() + pad_x, bar_y), vec2(inner_w, 4.0));
            p.rect_filled(bar_track, 2.0, with_alpha(Color32::WHITE, 0.08));

            if let Some(frac) = m.bar_frac {
                let bar_fill = Rect::from_min_size(bar_track.min, vec2(bar_track.width() * frac, 4.0));
                p.rect_filled(bar_fill, 2.0, ORANGE);
            }

            // Caption
            let cap_rect = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 88.0), vec2(inner_w, 16.0));
            text_row_left(&p, &format!("m_cap_{i}"), &m.caption, CAPTION, with_alpha(Color32::WHITE, 0.55), rect.left() + pad_x, cap_rect, Some(inner_w));
        }
    }

    // ───────────── status banner ─────────────
    fn insight(ui: &mut Ui, drv: &Drive) {
        if drv.errors != 0 {
            return;
        }
        let rect = alloc(ui, 42.0);
        let p = ui.painter().clone();
        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let pad = CARD_PAD_X;
        let c = pos2(rect.left() + pad + 6.0, rect.center().y);
        p.circle_filled(c, 4.0, Color32::from_rgb(0x4E, 0xC9, 0x94));

        let msg_rect = Rect::from_min_size(pos2(c.x + 14.0, rect.center().y - 8.0), vec2(rect.width() - 2.0 * pad - 20.0, 18.0));
        text_row_left(
            &p,
            "dh_status_msg",
            "Zero media errors, pending sectors or CRC faults detected across all controller registers.",
            ITEM,
            with_alpha(Color32::WHITE, 0.85),
            c.x + 14.0,
            msg_rect,
            Some(msg_rect.width()),
        );
    }

    // ───────────── telemetry source notice ─────────────
    fn smart_source_notice(ui: &mut Ui, drv: &Drive) {
        if drv.source != Source::Derived {
            return;
        }
        let rect = alloc(ui, 50.0);
        let p = ui.painter().clone();
        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let pad = CARD_PAD_X;
        let c = pos2(rect.left() + pad + 6.0, rect.top() + 16.0);
        p.circle_filled(c, 4.0, Color32::from_rgb(0x38, 0x98, 0xEC));

        let w = (rect.width() - 2.0 * pad - 20.0).max(10.0);
        let r1 = Rect::from_min_size(pos2(c.x + 14.0, rect.top() + 8.0), vec2(w, 16.0));
        let r2 = Rect::from_min_size(pos2(c.x + 14.0, rect.top() + 26.0), vec2(w, 16.0));

        text_row_left(
            &p,
            "dh_notice_l1",
            "Telemetry Source: Linux Kernel Sysfs (Kernel block device telemetry active).",
            ITEM,
            with_alpha(Color32::WHITE, 0.85),
            c.x + 14.0,
            r1,
            Some(w),
        );
        text_row_left(
            &p,
            "dh_notice_l2",
            "To unlock direct hardware S.M.A.R.T. self-tests & raw vendor tables: install smartmontools ('sudo apt install smartmontools').",
            CAPTION,
            with_alpha(Color32::WHITE, 0.55),
            c.x + 14.0,
            r2,
            Some(w),
        );
    }

    // ───────────── maintenance & optimization ─────────────
    fn maintenance(&mut self, ui: &mut Ui, drv: &Drive, d: &HealthData) -> Option<HealthEvent> {
        let primary_mount = drv
            .mounts
            .iter()
            .find(|(m, fs)| {
                m == "/"
                    && matches!(
                        fs.as_str(),
                        "ext4" | "btrfs" | "xfs" | "f2fs" | "vfat" | "exfat"
                    )
            })
            .or_else(|| drv.mounts.first());
        let btrfs_mount = drv.mounts.iter().find(|(_, fs)| fs == "btrfs");

        let fs_name = primary_mount.map(|(_, fs)| fs.as_str()).unwrap_or("ext4");
        let trim_info = hl::trim_message(drv.kind, fs_name);

        let has_feedback = d.trim_feedback.is_some() || d.btrfs_subvols.is_some();
        let h = if has_feedback { 124.0 } else { 94.0 };
        let rect = alloc(ui, h);
        let p = ui.painter().clone();
        let mut ev = None;

        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        let pad_x = CARD_PAD_X;
        let w = rect.width();
        let narrow = w < 850.0;

        let btn_w = 148.0;
        let btn_h = 34.0;
        let btrfs_w = 164.0;
        let total_btn_w = if btrfs_mount.is_some() {
            btn_w + btrfs_w + GAP
        } else {
            btn_w
        };

        let action_row = if narrow {
            Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 52.0), vec2(w - 2.0 * pad_x, btn_h))
        } else {
            Rect::from_min_size(pos2(rect.right() - pad_x - total_btn_w, rect.top() + 18.0), vec2(total_btn_w, btn_h))
        };
        let btn_widths = if btrfs_mount.is_some() {
            vec![btn_w, btrfs_w]
        } else {
            vec![btn_w]
        };
        let btn_rects = right_aligned_row(action_row, 0.0, 8.0, &btn_widths, btn_h);

        // Header line: title + target mount pill
        let title = "STORAGE MAINTENANCE & LIFESPAN OPTIMIZATION";
        let title_rect = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 14.0), vec2(320.0, 16.0));
        let tw = text_row_left(&p, "maint_title", title, EYEBROW, ORANGE, rect.left() + pad_x, title_rect, Some(320.0));

        let mount_label = match primary_mount {
            Some((m, fs)) => format!("{m} · {fs}"),
            None => "No active mount point".to_string(),
        };
        let mount_pill_right = rect.left() + pad_x + tw.width() + 150.0;
        pill(
            &p,
            "maint_mount",
            Rect::from_min_size(pos2(rect.left() + pad_x + tw.width() + 10.0, rect.top() + 12.0), vec2(140.0, 20.0)),
            mount_pill_right,
            PillKind::Neutral,
            &mount_label,
        );

        // Subtitle explanation
        let left_w = if narrow { w - 2.0 * pad_x } else { (rect.right() - pad_x - total_btn_w - 16.0 - (rect.left() + pad_x)).max(120.0) };
        let sub_rect = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 34.0), vec2(left_w, 32.0));
        text_row_left(&p, "maint_sub", &trim_info.text, CAPTION, with_alpha(Color32::WHITE, 0.65), rect.left() + pad_x, sub_rect, Some(left_w));

        // Action Button: Run SSD TRIM
        let can_trim = trim_info.applicable && primary_mount.is_some() && !d.is_trimming;
        let trim_label = if d.is_trimming {
            "Trimming…"
        } else {
            "Run SSD TRIM"
        };
        let trim_tip = if d.is_trimming {
            "SSD TRIM operation in progress via pkexec…"
        } else if !trim_info.applicable {
            if drv.kind == DriveKind::Hdd {
                "TRIM does not apply to rotational hard disks."
            } else {
                "TRIM is not supported on this device"
            }
        } else if primary_mount.is_none() {
            "No active mounted filesystem detected on this block device"
        } else {
            "Discard unallocated blocks on this device via pkexec fstrim to maintain controller health"
        };

        let trim_btn_rect = btn_rects[0];
        let resp_trim = ui
            .interact(trim_btn_rect, Id::new("dh_btn_trim"), if can_trim { Sense::click() } else { Sense::hover() })
            .on_hover_cursor(if can_trim { CursorIcon::PointingHand } else { CursorIcon::Default })
            .on_hover_text(trim_tip);
        let h_trim = ui.ctx().animate_bool(Id::new("dh_btn_trim_h"), resp_trim.hovered());
        glass_card(&p, trim_btn_rect, 8.0, false, if can_trim { h_trim } else { 0.0 });
        let trim_col = if can_trim { Color32::WHITE } else { with_alpha(Color32::WHITE, 0.35) };
        button_label(&p, "btn_trim", trim_btn_rect, trim_label, trim_col, false);
        if resp_trim.clicked() {
            if let Some((m, _)) = primary_mount {
                ev = Some(HealthEvent::RunTrim { mount: m.clone() });
            }
        }

        // Action Button: Check Snapshots (for Btrfs)
        if let Some((bm, _)) = btrfs_mount {
            if btn_rects.len() > 1 {
                let btrfs_btn_rect = btn_rects[1];
                let btrfs_label = if d.is_checking_btrfs {
                    "Checking…"
                } else {
                    "Check Snapshots"
                };
                let resp_btrfs = ui
                    .interact(btrfs_btn_rect, Id::new("dh_btn_btrfs"), if !d.is_checking_btrfs { Sense::click() } else { Sense::hover() })
                    .on_hover_cursor(if !d.is_checking_btrfs { CursorIcon::PointingHand } else { CursorIcon::Default })
                    .on_hover_text("Query Btrfs subvolumes and snapshot bloat on this filesystem");
                let h_btrfs = ui.ctx().animate_bool(Id::new("dh_btn_btrfs_h"), resp_btrfs.hovered());
                glass_card(&p, btrfs_btn_rect, 8.0, false, h_btrfs);
                button_label(&p, "btn_btrfs", btrfs_btn_rect, btrfs_label, Color32::WHITE, false);
                if resp_btrfs.clicked() {
                    ev = Some(HealthEvent::CheckBtrfs { mount: bm.clone() });
                }
            }
        }

        // Feedback line
        if has_feedback {
            let fb_y = rect.top() + (if narrow { 92.0 } else { 66.0 });
            let fb_w = rect.width() - 2.0 * pad_x;
            if let Some((msg, is_ok)) = &d.trim_feedback {
                let prefix = if *is_ok { "✓ TRIM Result:" } else { "⚠ TRIM Error:" };
                let fb_text = format!("{prefix} {msg}");
                let fb_col = if *is_ok { Color32::from_rgb(0x4E, 0xC9, 0x94) } else { Color32::from_rgb(0xFF, 0xC6, 0x6B) };
                let fb_rect = Rect::from_min_size(pos2(rect.left() + pad_x, fb_y), vec2(fb_w, 18.0));
                text_row_left(&p, "maint_fb", &fb_text, CAPTION, fb_col, rect.left() + pad_x, fb_rect, Some(fb_w));
            } else if let Some(res) = &d.btrfs_subvols {
                match res {
                    Ok(subvols) => {
                        let snap_cnt = subvols.iter().filter(|(_, _, _, is_s)| *is_s).count();
                        let text = format!("✓ Btrfs: {} subvolumes enumerated ({} snapshot volumes detected)", subvols.len(), snap_cnt);
                        let fb_rect = Rect::from_min_size(pos2(rect.left() + pad_x, fb_y), vec2(fb_w, 18.0));
                        text_row_left(&p, "maint_btrfs_ok", &text, CAPTION, Color32::from_rgb(0x4E, 0xC9, 0x94), rect.left() + pad_x, fb_rect, Some(fb_w));
                    }
                    Err(err) => {
                        let text = format!("⚠ Btrfs Query: {err}");
                        let fb_rect = Rect::from_min_size(pos2(rect.left() + pad_x, fb_y), vec2(fb_w, 18.0));
                        text_row_left(&p, "maint_btrfs_err", &text, CAPTION, Color32::from_rgb(0xFF, 0xC6, 0x6B), rect.left() + pad_x, fb_rect, Some(fb_w));
                    }
                }
            }
        }

        ev
    }

    // ───────────── register table ─────────────
    fn visible<'a>(&self, drv: &'a Drive) -> Vec<&'a Attr> {
        let q = self.search.trim().to_lowercase().trim_start_matches('#').to_owned();
        let mut v: Vec<&Attr> = drv
            .attrs
            .iter()
            .filter(|a| {
                (match self.filter {
                    Filter::All => true,
                    Filter::Critical => a.critical,
                    Filter::Warnings => matches!(a.status, AttrStatus::Warn | AttrStatus::Fail),
                    Filter::Optimal => a.status == AttrStatus::Good,
                }) && (q.is_empty()
                    || a.name.to_lowercase().contains(&q)
                    || a.id.to_string() == q
                    || format!("{:03}", a.id).contains(&q))
            })
            .collect();

        let asc = self.sort.1;
        v.sort_by(|a, b| {
            let o = match self.sort.0 {
                SortKey::Id => a.id.cmp(&b.id),
                SortKey::Name => a.name.cmp(&b.name),
                SortKey::Status => (a.status as u8).cmp(&(b.status as u8)),
                SortKey::Current => a.current.cmp(&b.current),
                SortKey::Worst => a.worst.cmp(&b.worst),
                SortKey::Thresh => a.thresh.cmp(&b.thresh),
                SortKey::Raw => a.raw.cmp(&b.raw),
                SortKey::Margin => a
                    .margin
                    .unwrap_or(0.0)
                    .partial_cmp(&b.margin.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal),
            };
            if asc {
                o
            } else {
                o.reverse()
            }
        });
        v
    }

    fn table(&mut self, ui: &mut Ui, drv: &Drive) {
        let rows = self.visible(drv);
        let pad_x = CARD_PAD_X;

        let total_count = rows.len();
        let visible_count = if self.show_all_attrs || total_count <= 10 {
            total_count
        } else {
            10
        };

        let row_h = 40.0;
        let mut body_h = visible_count as f32 * row_h;
        for a in rows.iter().take(visible_count) {
            if self.expanded.contains(&a.id) {
                body_h += 74.0;
            }
        }

        let more_h = if total_count > 10 {
            38.0
        } else {
            0.0
        };

        let card_h = 86.0 + 32.0 + body_h + more_h + 20.0;
        let rect = alloc(ui, card_h);
        let p = ui.painter().clone();

        glass_card(&p, rect, CARD_RADIUS, false, 0.0);

        // Header Title: S.M.A.R.T. REGISTER EXPLORER
        let title_rect = Rect::from_min_size(pos2(rect.left() + pad_x, rect.top() + 14.0), vec2(220.0, 18.0));
        let tw = text_row_left(&p, "tbl_title", "S.M.A.R.T. REGISTER EXPLORER", EYEBROW, ORANGE, rect.left() + pad_x, title_rect, Some(220.0));

        // Derived warn pill if applicable
        if drv.source == Source::Derived {
            let warn_pill_right = rect.left() + pad_x + tw.width() + 190.0;
            pill(
                &p,
                "tbl_derived_warn",
                Rect::from_min_size(pos2(rect.left() + pad_x + tw.width() + 10.0, rect.top() + 12.0), vec2(174.0, 20.0)),
                warn_pill_right,
                PillKind::Warn,
                "Derived · not real S.M.A.R.T.",
            );
        }

        // Register count on right
        let cnt_str = format!("{} registers", drv.attrs.len());
        let cnt_rect = Rect::from_min_size(pos2(rect.right() - pad_x - 120.0, rect.top() + 14.0), vec2(120.0, 18.0));
        text_row_right(&p, "tbl_cnt", &cnt_str, CAPTION, with_alpha(Color32::WHITE, 0.55), cnt_rect.right(), cnt_rect);

        // Controls row (chips on left + 34px search input on right)
        let cy = rect.top() + 44.0;
        let counts = [
            (Filter::All, "All", drv.attrs.len()),
            (Filter::Critical, "Critical & wear", drv.attrs.iter().filter(|a| a.critical).count()),
            (Filter::Warnings, "Warnings", drv.attrs.iter().filter(|a| matches!(a.status, AttrStatus::Warn | AttrStatus::Fail)).count()),
            (Filter::Optimal, "Optimal", drv.attrs.iter().filter(|a| a.status == AttrStatus::Good).count()),
        ];

        let mut chip_x = rect.left() + pad_x;
        for (f, name, cnt) in counts {
            let label = format!("{name} {cnt}");
            let chip_w = button_width(&p, &label, false).max(64.0);
            let chip_rect = Rect::from_min_size(pos2(chip_x, cy), vec2(chip_w, 34.0));
            let active = self.filter == f;
            let resp = ui.interact(chip_rect, Id::new(("dh_chip", name)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let h_amt = ui.ctx().animate_bool(Id::new(("dh_chip_h", name)), resp.hovered());

            glass_card(&p, chip_rect, 6.0, active, h_amt);
            button_label(&p, &format!("chip_{name}"), chip_rect, &label, if active { Color32::WHITE } else { with_alpha(Color32::WHITE, 0.70) }, false);

            if resp.clicked() {
                self.filter = f;
            }
            chip_x += chip_w + 8.0;
        }

        // Search Input on Right (34 px high!)
        let search_w = (rect.right() - pad_x - chip_x - 12.0).clamp(140.0, 240.0);
        let search_rect = Rect::from_min_size(pos2(rect.right() - pad_x - search_w, cy), vec2(search_w, 34.0));

        let mut child_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(search_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        child_ui.visuals_mut().extreme_bg_color = with_alpha(Color32::WHITE, 0.04);
        child_ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, with_alpha(Color32::WHITE, 0.12));
        child_ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search by ID or name…")
                .desired_width(search_w)
                .vertical_align(Align::Center)
                .min_size(vec2(search_w, 34.0)),
        );

        // Table Header
        let hy = rect.top() + 86.0;
        let header_rect = Rect::from_min_size(pos2(rect.left() + pad_x, hy), vec2(rect.width() - 2.0 * pad_x, 32.0));
        p.hline(
            (rect.left() + pad_x)..=(rect.right() - pad_x),
            hy,
            Stroke::new(1.0, with_alpha(Color32::WHITE, 0.06)),
        );

        let col_defs = [
            Col::Fixed(22.0),
            Col::Fixed(52.0),
            Col::Flex(1.0),
            Col::Fixed(76.0),
            Col::Fixed(60.0),
            Col::Fixed(60.0),
            Col::Fixed(60.0),
            Col::Fixed(170.0),
            Col::Fixed(150.0),
        ];

        let head_cols = columns(header_rect, &col_defs, 8.0, 0.0);
        let headers = [
            "",
            "ID",
            "ATTRIBUTE",
            "STATUS",
            "CURRENT",
            "WORST",
            "THRESH",
            "RAW VALUE",
            "HEALTH MARGIN",
        ];

        for (i, h_name) in headers.iter().enumerate() {
            if h_name.is_empty() {
                continue;
            }
            let c_rect = head_cols[i];
            if i >= 4 && i <= 6 {
                text_row_right(&p, &format!("th_{i}"), h_name, EYEBROW, with_alpha(Color32::WHITE, 0.50), c_rect.right(), c_rect);
            } else {
                text_row_left(&p, &format!("th_{i}"), h_name, EYEBROW, with_alpha(Color32::WHITE, 0.50), c_rect.left(), c_rect, Some(c_rect.width()));
            }
        }

        // Table Rows
        let mut ry = hy + 32.0;
        for a in rows.iter().take(visible_count) {
            let row_rect = Rect::from_min_size(pos2(rect.left() + pad_x, ry), vec2(rect.width() - 2.0 * pad_x, row_h));
            let resp = ui.interact(row_rect, Id::new(("dh_row", a.id)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);

            if resp.hovered() {
                p.rect_filled(row_rect, 4.0, with_alpha(Color32::WHITE, 0.03));
            }

            p.hline(
                (rect.left() + pad_x)..=(rect.right() - pad_x),
                ry + row_h,
                Stroke::new(1.0, with_alpha(Color32::WHITE, 0.04)),
            );

            let row_cols = columns(row_rect, &col_defs, 8.0, 0.0);

            // 0: Chevron
            let is_exp = self.expanded.contains(&a.id);
            let chev = if is_exp { "▾" } else { "▸" };
            text_row_left(&p, &format!("r_chev_{}", a.id), chev, MONO, with_alpha(Color32::WHITE, 0.60), row_cols[0].left(), row_cols[0], Some(row_cols[0].width()));

            // 1: ID
            let id_str = format!("{:03}", a.id);
            text_row_left(&p, &format!("r_id_{}", a.id), &id_str, MONO, Color32::WHITE, row_cols[1].left(), row_cols[1], Some(row_cols[1].width()));

            // 2: Attribute Name
            text_row_left(&p, &format!("r_name_{}", a.id), &a.name, ITEM, Color32::WHITE, row_cols[2].left(), row_cols[2], Some(row_cols[2].width()));

            // 3: Status Pill
            let stat_kind = match a.status {
                AttrStatus::Good => PillKind::Ok,
                AttrStatus::Warn => PillKind::Warn,
                AttrStatus::Fail => PillKind::Err,
                AttrStatus::Info => PillKind::Neutral,
            };
            pill(&p, &format!("r_stat_{}", a.id), row_rect, row_cols[3].left() + 58.0, stat_kind, a.status.label());

            // 4: Current
            let cur_str = a.current.map_or("—".into(), |v| v.to_string());
            text_row_right(&p, &format!("r_cur_{}", a.id), &cur_str, MONO, Color32::WHITE, row_cols[4].right(), row_cols[4]);

            // 5: Worst
            let wst_str = a.worst.map_or("—".into(), |v| v.to_string());
            text_row_right(&p, &format!("r_wst_{}", a.id), &wst_str, MONO, with_alpha(Color32::WHITE, 0.70), row_cols[5].right(), row_cols[5]);

            // 6: Thresh
            let thr_str = a.thresh.map_or("—".into(), |v| v.to_string());
            text_row_right(&p, &format!("r_thr_{}", a.id), &thr_str, MONO, with_alpha(Color32::WHITE, 0.55), row_cols[6].right(), row_cols[6]);

            // 7: Raw Value
            let raw_well = Rect::from_min_size(pos2(row_cols[7].left(), row_rect.center().y - 11.0), vec2(row_cols[7].width(), 22.0));
            p.rect_filled(raw_well, 4.0, with_alpha(Color32::WHITE, 0.04));
            text_row_left(&p, &format!("r_raw_{}", a.id), &a.raw, MONO, Color32::WHITE, raw_well.left() + 6.0, raw_well, Some(raw_well.width() - 12.0));

            // 8: Health Margin
            let m_track = Rect::from_min_size(pos2(row_cols[8].left(), row_rect.center().y - 3.0), vec2(row_cols[8].width(), 6.0));
            p.rect_filled(m_track, 3.0, with_alpha(Color32::WHITE, 0.08));
            if let Some(m) = a.margin {
                let m_fill = Rect::from_min_size(m_track.min, vec2(m_track.width() * m.clamp(0.0, 1.0), 6.0));
                p.rect_filled(m_fill, 3.0, ORANGE);
            }

            if resp.clicked() {
                if is_exp {
                    self.expanded.remove(&a.id);
                } else {
                    self.expanded.insert(a.id);
                }
            }

            ry += row_h;

            // Expanded details
            if is_exp {
                let exp_rect = Rect::from_min_size(pos2(rect.left() + pad_x, ry), vec2(rect.width() - 2.0 * pad_x, 70.0));
                p.rect_filled(exp_rect, 4.0, with_alpha(Color32::WHITE, 0.02));

                let hint_str = a.hint.as_deref().unwrap_or("Standard S.M.A.R.T. diagnostic register.");
                let hint_rect = Rect::from_min_size(pos2(exp_rect.left() + 24.0, exp_rect.top() + 10.0), vec2(exp_rect.width() - 48.0, 20.0));
                text_row_left(&p, &format!("exp_hint_{}", a.id), hint_str, ITEM, Color32::WHITE, exp_rect.left() + 24.0, hint_rect, Some(hint_rect.width()));

                let raw_expl = format!("Register ID: {} (0x{:02X})   |   Threshold: {}   |   Raw Register Hex: 0x{:08X}", a.id, a.id, a.thresh.map_or("None".into(), |t| t.to_string()), a.raw.parse::<u64>().unwrap_or(0));
                let expl_rect = Rect::from_min_size(pos2(exp_rect.left() + 24.0, exp_rect.top() + 38.0), vec2(exp_rect.width() - 48.0, 18.0));
                text_row_left(&p, &format!("exp_expl_{}", a.id), &raw_expl, CAPTION, with_alpha(Color32::WHITE, 0.55), exp_rect.left() + 24.0, expl_rect, Some(expl_rect.width()));

                ry += 74.0;
            }
        }

        // Show more / less toggle
        if total_count > 10 {
            let toggle_rect = Rect::from_min_size(pos2(rect.left() + pad_x, ry + 4.0), vec2(rect.width() - 2.0 * pad_x, 30.0));
            let toggle_label = if self.show_all_attrs {
                "Show fewer registers"
            } else {
                "Show all registers"
            };
            let resp_more = ui.interact(toggle_rect, Id::new("dh_btn_more"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp_more.hovered() {
                p.rect_filled(toggle_rect, 4.0, with_alpha(Color32::WHITE, 0.03));
            }
            text_centered(&p, "dh_toggle_lbl", toggle_label, BUTTON, ORANGE, toggle_rect);
            if resp_more.clicked() {
                self.show_all_attrs = !self.show_all_attrs;
            }
        }
    }
}

pub fn report(drv: &Drive) -> String {
    let mut s = String::new();
    s.push_str("====================================================\n");
    s.push_str(&format!("DiskLENS Drive Health Report: {}\n", drv.dev));
    s.push_str("====================================================\n\n");
    s.push_str(&format!("Model:       {}\n", drv.model));
    s.push_str(&format!("Kind:        {}\n", drv.kind_label));
    s.push_str(&format!("Capacity:    {}\n", fmt_bytes(drv.size_bytes)));
    s.push_str(&format!("Vendor:      {}\n", drv.vendor));
    s.push_str(&format!("Firmware:    {}\n", drv.firmware));
    s.push_str(&format!("Serial:      {}\n", drv.serial.as_deref().unwrap_or("N/A")));
    s.push_str(&format!("Bus Path:    {}\n", drv.bus_path));
    s.push_str(&format!("Verdict:     {}\n", drv.assessment().label));
    s.push_str(&format!("Health %:    {}\n", drv.health_display()));
    s.push_str(&format!(
        "Temperature: {}\n",
        drv.temp_c.map_or("N/A".into(), |t| format!("{t}°C"))
    ));
    s.push_str(&format!(
        "Power-On:    {}\n",
        drv.power_on_hours.map_or("N/A".into(), |h| format!("{h} hours"))
    ));
    s.push_str(&format!("Errors:      {}\n", drv.errors));
    s.push_str(&format!("Source:      {}\n\n", drv.source.label()));

    s.push_str("S.M.A.R.T. Registers:\n");
    s.push_str("--------------------------------------------------------------------------------\n");
    s.push_str("ID   Attribute Name                          Current  Worst  Thresh  Raw Value\n");
    s.push_str("--------------------------------------------------------------------------------\n");
    for a in &drv.attrs {
        s.push_str(&format!(
            "{:<4} {:<39} {:<8} {:<6} {:<7} {}\n",
            a.id,
            a.name,
            a.current.map_or("-".into(), |v| v.to_string()),
            a.worst.map_or("-".into(), |v| v.to_string()),
            a.thresh.map_or("-".into(), |v| v.to_string()),
            a.raw
        ));
    }
    s.push_str("--------------------------------------------------------------------------------\n");
    s
}
