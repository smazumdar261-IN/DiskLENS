use disk_lens::app::{ActiveTab, DiskLensApp};
use disk_lens::models::FileNode;
use disk_lens::scanner::ScanMessage;
use disk_lens::theme::AppTheme;
use egui::{Pos2, Rect, Vec2};
use std::path::PathBuf;

#[test]
fn test_scanning_modal_popup_lifecycle_and_option_b() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    assert_eq!(app.selected_tab, ActiveTab::Storage);
    assert!(!app.session.is_scanning);
    assert!(!app.scanning_modal_state.is_open);

    // 1. Initiate scan on root "/"
    let scan_target = PathBuf::from("/");
    app.start_scan(scan_target.clone());

    // Verified: User is NOT navigated away; stays on Home/Storage, modal popup opens!
    assert_eq!(app.selected_tab, ActiveTab::Storage);
    assert!(app.session.is_scanning);
    assert!(app.scanning_modal_state.is_open);

    // 2. Render UI while modal is open: verify shapes and modal overlay
    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1472.0, 795.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert!(
        output.shapes.len() > 50,
        "Modal popup should render full dashboard shapes"
    );

    // 3. User closes / minimizes modal: scan continues in background!
    app.scanning_modal_state.close();
    assert!(!app.scanning_modal_state.is_open);
    assert!(
        app.session.is_scanning,
        "Background scan must not be cancelled by closing popup"
    );
    assert_eq!(
        app.selected_tab,
        ActiveTab::Storage,
        "User remains on Home tab"
    );

    // Render with minimized modal: background view renders with notification banner
    let output_min = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });
    assert!(output_min.shapes.len() > 20);

    // 4. User reopens scan popup
    app.scanning_modal_state.open();
    assert!(app.scanning_modal_state.is_open);

    // 5. Option B Verification: Scan completes -> popup closes automatically and navigates straight to Overview!
    let mut root_node = FileNode::new_dir("root".to_string(), PathBuf::from("/"), None);
    root_node.children.push(FileNode::new_file(
        "large.iso".to_string(),
        PathBuf::from("/large.iso"),
        4_000_000_000,
        None,
    ));
    root_node.size = 4_000_000_000;

    // Simulate completion message
    let (tx, rx) = crossbeam_channel::unbounded();
    tx.send(ScanMessage::Complete(Box::new(root_node))).unwrap();
    app.scan_receiver = Some(rx);

    // Run a render frame, which polls scanner messages
    let _ = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    // Assert Option B behavior:
    assert!(
        !app.scanning_modal_state.is_open,
        "Popup must automatically close upon scan completion"
    );
    assert_eq!(
        app.selected_tab,
        ActiveTab::Overview,
        "Must navigate straight to Overview upon scan completion"
    );
}

#[test]
fn test_approach_a_background_scan_banner_design_and_interactions() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let mut app = DiskLensApp::default();
    app.session.is_scanning = true;
    app.session.path_input = "/home/user".to_string();
    app.scanning_modal_state.close(); // Closed so the banner displays on homepage!
    app.session.progress = disk_lens::models::ScanProgress {
        scanned_files: 12_450,
        scanned_dirs: 890,
        scanned_bytes: 5_200_000_000,
        elapsed_secs: 8.5,
        is_paused: false,
        ..Default::default()
    };

    let screen_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1472.0, 900.0));
    let mut raw_input = egui::RawInput::default();
    raw_input.screen_rect = Some(screen_rect);

    let output = ctx.run(raw_input.clone(), |ctx| {
        app.render_app_ui(ctx);
    });

    let mut texts = Vec::new();
    let mut rect_fills = Vec::new();

    fn collect_shapes(
        s: &egui::epaint::Shape,
        texts: &mut Vec<String>,
        rect_fills: &mut Vec<(egui::Color32, Rect)>,
    ) {
        match s {
            egui::epaint::Shape::Text(t) => {
                texts.push(t.galley.job.text.clone());
            }
            egui::epaint::Shape::Rect(r) => {
                rect_fills.push((r.fill, r.rect));
            }
            egui::epaint::Shape::Vec(v) => {
                for nested in v {
                    collect_shapes(nested, texts, rect_fills);
                }
            }
            _ => {}
        }
    }

    for s in &output.shapes {
        collect_shapes(&s.shape, &mut texts, &mut rect_fills);
    }

    // 1. Verify typography and liquid glass action labels
    assert!(
        texts.iter().any(|t| t == "Background scan"),
        "Must render 'Background scan' title"
    );
    assert!(
        texts.iter().any(|t| t.contains("12,450 files")),
        "Must render live formatted comma-separated file counter"
    );
    assert!(
        texts.iter().any(|t| t == "View live"),
        "Must render primary pill 'View live'"
    );
    assert!(
        texts.iter().any(|t| t == "Pause"),
        "Must render secondary action pill 'Pause'"
    );
    assert!(
        texts.iter().any(|t| t == "Cancel"),
        "Must render error-tinted action pill 'Cancel'"
    );

    // 2. Verify Paused state rendering and Resume button
    app.session.progress.is_paused = true;
    let output_paused = ctx.run(raw_input, |ctx| {
        app.render_app_ui(ctx);
    });

    let mut paused_texts = Vec::new();
    let mut paused_fills = Vec::new();
    for s in &output_paused.shapes {
        collect_shapes(&s.shape, &mut paused_texts, &mut paused_fills);
    }

    assert!(
        paused_texts.iter().any(|t| t == "Scan paused"),
        "Must render 'Scan paused' title when scan is paused"
    );
    assert!(
        paused_texts.iter().any(|t| t == "Resume"),
        "Must toggle action pill to 'Resume' when scan is paused"
    );
}
