use disk_lens::manage::{CleanupTargetCategory, CleanupTargetItem};
use disk_lens::ui::modals::ModalManager;
use disk_lens::ui::safe_trash_view::{
    render_safe_trash_view, SafeTrashFilter, SafeTrashSort, SafeTrashViewState,
};
use eframe::egui::{self, Context, Rect, Vec2};
use std::path::PathBuf;

fn create_mock_state() -> SafeTrashViewState {
    let mut state = SafeTrashViewState::default();
    state.is_loaded = true;
    state.is_loading = false;

    let app_items = vec![
        CleanupTargetItem {
            name: "runt-nightly".to_string(),
            path: PathBuf::from("/home/user/.cache/runt-nightly"),
            size_bytes: 5_379_720_000,
            age_days: 0,
            is_removable: true,
        },
        CleanupTargetItem {
            name: "rattler".to_string(),
            path: PathBuf::from("/home/user/.cache/rattler"),
            size_bytes: 1_975_684_915,
            age_days: 0,
            is_removable: true,
        },
        CleanupTargetItem {
            name: "codex-runtimes".to_string(),
            path: PathBuf::from("/home/user/.cache/codex-runtimes"),
            size_bytes: 1_653_500_000,
            age_days: 14,
            is_removable: true,
        },
        CleanupTargetItem {
            name: "google-chrome".to_string(),
            path: PathBuf::from("/home/user/.cache/google-chrome"),
            size_bytes: 954_435_000,
            age_days: 18,
            is_removable: true,
        },
        CleanupTargetItem {
            name: "uv".to_string(),
            path: PathBuf::from("/home/user/.cache/uv"),
            size_bytes: 698_930_000,
            age_days: 0,
            is_removable: true,
        },
    ];

    let dev_items = vec![
        CleanupTargetItem {
            name: "cargo-registry".to_string(),
            path: PathBuf::from("/home/user/.cargo/registry/cache"),
            size_bytes: 150_000_000,
            age_days: 5,
            is_removable: true,
        },
        CleanupTargetItem {
            name: "npm-cache".to_string(),
            path: PathBuf::from("/home/user/.npm/_cacache"),
            size_bytes: 63_880_000,
            age_days: 12,
            is_removable: true,
        },
    ];

    let pkg_items = vec![CleanupTargetItem {
        name: "apt-archives".to_string(),
        path: PathBuf::from("/var/cache/apt/archives"),
        size_bytes: 1_460_000_000,
        age_days: 30,
        is_removable: true,
    }];

    state.categories = vec![
        CleanupTargetCategory {
            id: "user-cache".to_string(),
            title: "Application caches".to_string(),
            description: "Temporary application caches".to_string(),
            items: app_items,
            is_selected: true,
            requires_sudo: false,
        },
        CleanupTargetCategory {
            id: "dev-cache".to_string(),
            title: "Development package & toolchain caches".to_string(),
            description: "Crates, npm, and build artifacts".to_string(),
            items: dev_items,
            is_selected: true,
            requires_sudo: false,
        },
        CleanupTargetCategory {
            id: "system-package-cache".to_string(),
            title: "System package manager caches".to_string(),
            description: "Archived packages and indexes".to_string(),
            items: pkg_items,
            is_selected: true,
            requires_sudo: true,
        },
    ];

    state.expanded_categories.insert("user-cache".to_string());
    state
}

#[test]
fn test_safe_trash_state_filtering_and_totals() {
    let state = create_mock_state();

    let total_all: u64 = state
        .categories
        .iter()
        .map(|c| c.items.iter().map(|i| i.size_bytes).sum::<u64>())
        .sum();
    assert!(total_all > 11_000_000_000);

    let total_selected: u64 = state
        .categories
        .iter()
        .filter(|c| c.is_selected)
        .map(|c| c.total_reclaimable_bytes())
        .sum();
    assert_eq!(total_all, total_selected);

    // Filter verification
    assert_eq!(state.active_filter, SafeTrashFilter::All);
    assert_eq!(state.sort_option, SafeTrashSort::SizeLargest);
}

#[test]
fn test_safe_trash_view_responsive_rendering() {
    let ctx = Context::default();

    let resolutions = [
        ("Desktop 1280x820 Dark Mode", Vec2::new(1280.0, 820.0), true),
        ("Desktop 1280x820 Day Mode", Vec2::new(1280.0, 820.0), false),
        (
            "Ultrawide 1920x1080 Dark Mode",
            Vec2::new(1920.0, 1080.0),
            true,
        ),
        ("Narrow 720x600 Dark Mode", Vec2::new(720.0, 600.0), true),
        ("Narrow 720x600 Day Mode", Vec2::new(720.0, 600.0), false),
        (
            "Ultra-narrow 480x600 Dark Mode",
            Vec2::new(480.0, 600.0),
            true,
        ),
    ];

    for (label, size, dark_mode) in resolutions {
        let mut state = create_mock_state();
        let mut modals = ModalManager::new();

        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_safe_trash_view(ui, &mut state, &mut modals, dark_mode);
                });
            },
        );

        assert!(
            !output.shapes.is_empty(),
            "Safe Trash page must generate renderable shapes for: {}",
            label
        );
    }
}

#[test]
fn test_safe_purge_by_age_and_stale_junk() {
    use disk_lens::ui::kpi_card::Tone;
    use disk_lens::ui::trash::{CacheItem, Group, PurgeAgeThreshold, TrashData, TrashPage};
    let data = TrashData {
        items: vec![
            CacheItem {
                path: "/home/test/.cache/fresh-app".to_string(),
                name: "fresh-app".to_string(),
                label: "App cache".to_string(),
                group: Group::App,
                bytes: 100_000_000,
                age_days: 2, // Fresh (< 7 days)
                glyph: "▤",
                tone: Tone::Blue,
                needs_root: false,
                in_use: false,
                slow_rebuild: false,
                rebuild_cmd: None,
            },
            CacheItem {
                path: "/home/test/.cache/old-browser".to_string(),
                name: "old-browser".to_string(),
                label: "Browser cache".to_string(),
                group: Group::App,
                bytes: 500_000_000,
                age_days: 15, // > 7 days, > 14 days
                glyph: "▤",
                tone: Tone::Blue,
                needs_root: false,
                in_use: false,
                slow_rebuild: false,
                rebuild_cmd: None,
            },
            CacheItem {
                path: "/home/test/.cargo/registry".to_string(),
                name: "cargo-registry".to_string(),
                label: "Crates cache".to_string(),
                group: Group::Dev,
                bytes: 800_000_000,
                age_days: 45, // > 30 days, stale dev
                glyph: "‹›",
                tone: Tone::Violet,
                needs_root: false,
                in_use: false,
                slow_rebuild: true,
                rebuild_cmd: None,
            },
            CacheItem {
                path: "/home/test/.cache/active-ide".to_string(),
                name: "active-ide".to_string(),
                label: "IDE cache".to_string(),
                group: Group::Dev,
                bytes: 300_000_000,
                age_days: 60, // Older than 30 days, but actively IN USE!
                glyph: "‹›",
                tone: Tone::Violet,
                needs_root: false,
                in_use: true, // In-use lock
                slow_rebuild: false,
                rebuild_cmd: None,
            },
            CacheItem {
                path: "/var/cache/apt".to_string(),
                name: "apt-archives".to_string(),
                label: "System apt".to_string(),
                group: Group::System,
                bytes: 1_200_000_000,
                age_days: 95,
                glyph: "◈",
                tone: Tone::Amber,
                needs_root: true, // Needs root
                in_use: false,
                slow_rebuild: false,
                rebuild_cmd: None,
            },
        ],
        details: std::collections::HashMap::new(),
        scanning: false,
        root_granted: false,
        deleting: None,
        result: None,
    };

    let mut page = TrashPage::new();
    page.sync(&data);

    // 1. Purge age threshold: > 30 days
    page.select_by_age(PurgeAgeThreshold::OlderThan30Days, &data);
    let (c30, b30) = page.age_threshold_stats(PurgeAgeThreshold::OlderThan30Days, &data);
    // Selectable items with age >= 30: cargo-registry (45 days) and active-ide (60 days).
    // /var/cache/apt requires root, which is not granted, so it's not selectable.
    assert_eq!(c30, 2);
    assert_eq!(b30, 800_000_000 + 300_000_000);

    // 2. Purge age threshold: > 7 days
    page.select_by_age(PurgeAgeThreshold::OlderThan7Days, &data);
    let (c7, b7) = page.age_threshold_stats(PurgeAgeThreshold::OlderThan7Days, &data);
    // Selectable items >= 7 days: old-browser (15), cargo-registry (45), active-ide (60)
    assert_eq!(c7, 3);
    assert_eq!(b7, 500_000_000 + 800_000_000 + 300_000_000);

    // 3. Stale Dev Junk (age >= 14, in_use == false, dev/app)
    // Note: active-ide has in_use == true, so it MUST be safely skipped!
    page.select_stale_junk(&data);
    let totals = page.totals(&data);
    assert_eq!(totals.sel_count, 2); // old-browser and cargo-registry
    assert_eq!(totals.selected, 500_000_000 + 800_000_000);
}

#[test]
fn test_modal_manager_move_multiple_to_trash_renders_above_blur() {
    use disk_lens::theme::AppTheme;
    use disk_lens::ui::modals::{ConfirmAction, ModalManager};
    use std::path::PathBuf;

    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut modals = ModalManager::new();
    let paths = vec![
        PathBuf::from("/home/user/Downloads/dup1.iso"),
        PathBuf::from("/home/user/Backups/dup2.iso"),
    ];
    modals.pending_confirm = Some(ConfirmAction::MoveMultipleToTrash(paths, 4_900_000_000));

    // Run multiple frames so BlurBackdrop completes its transition (frame 0: request, frame 1+: render)
    let mut rendered_texts = Vec::new();
    for f in 0..6 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            time: Some(f as f64 * 0.2),
            ..Default::default()
        };
        let out = ctx.run(input, |c| {
            modals.show(c, true, &mut |_| {}, &mut |_, _, _| {}, &mut |_| {});
        });

        if f >= 2 {
            for clipped in &out.shapes {
                if let egui::Shape::Text(text_shape) = &clipped.shape {
                    rendered_texts.push(text_shape.galley.text().to_string());
                }
            }
        }
    }

    assert!(
        rendered_texts
            .iter()
            .any(|t| t.contains("Confirm Destructive Action")),
        "Modal title 'Confirm Destructive Action' must be rendered"
    );
    assert!(
        rendered_texts
            .iter()
            .any(|t| t.contains("2 selected duplicate files")),
        "Target details must show '2 selected duplicate files'"
    );
    assert!(
        rendered_texts.iter().any(|t| t.contains("Move 2 to Trash")),
        "Action button 'Move 2 to Trash' must be rendered"
    );
    assert!(
        rendered_texts.iter().any(|t| t.contains("Cancel")),
        "Cancel button must be rendered"
    );

    // 4. Test dismiss via Escape key
    let mut esc_input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 800.0),
        )),
        time: Some(1.2),
        ..Default::default()
    };
    esc_input.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(esc_input, |c| {
        modals.show(c, true, &mut |_| {}, &mut |_, _, _| {}, &mut |_| {});
    });
    assert!(
        modals.pending_confirm.is_none(),
        "Escape key must dismiss pending_confirm modal"
    );
}
