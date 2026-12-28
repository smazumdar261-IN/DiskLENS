use disk_lens::models::{AnalysisCache, FileCategory, FileNode};
use disk_lens::theme::AppTheme;
use disk_lens::ui::layout_kit;
use disk_lens::ui::overview_view::{
    compute_scoped_category_breakdown, compute_scoped_file_types, render_overview_view,
    OverviewListTab, OverviewViewState,
};
use eframe::egui::{self, Pos2, Rect, Vec2};
use std::path::PathBuf;

fn create_mock_node_tree() -> FileNode {
    let root_path = PathBuf::from("/home/testuser");
    let docs_path = root_path.join("Documents");
    let pics_path = root_path.join("Pictures");

    let mut root = FileNode::new_dir("testuser".to_string(), root_path.clone(), None);
    let mut docs = FileNode::new_dir("Documents".to_string(), docs_path.clone(), None);
    let mut pics = FileNode::new_dir("Pictures".to_string(), pics_path.clone(), None);

    let doc1 = FileNode::new_file(
        "report.pdf".to_string(),
        docs_path.join("report.pdf"),
        2_500_000,
        None,
    );
    let doc2 = FileNode::new_file(
        "notes.txt".to_string(),
        docs_path.join("notes.txt"),
        15_000,
        None,
    );
    docs.children.push(doc1);
    docs.children.push(doc2);
    docs.recalculate_stats();

    let pic1 = FileNode::new_file(
        "photo.jpg".to_string(),
        pics_path.join("photo.jpg"),
        4_200_000,
        None,
    );
    let pic2 = FileNode::new_file(
        "screenshot.png".to_string(),
        pics_path.join("screenshot.png"),
        1_800_000,
        None,
    );
    pics.children.push(pic1);
    pics.children.push(pic2);
    pics.recalculate_stats();

    root.children.push(docs);
    root.children.push(pics);
    root.recalculate_stats();

    root
}

fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<String> {
    let mut texts = Vec::new();
    fn recurse(s: &egui::epaint::Shape, out: &mut Vec<String>) {
        match s {
            egui::epaint::Shape::Text(t) => {
                out.push(t.galley.text().to_string());
            }
            egui::epaint::Shape::Vec(children) => {
                for c in children {
                    recurse(c, out);
                }
            }
            _ => {}
        }
    }
    for cs in shapes {
        recurse(&cs.shape, &mut texts);
    }
    texts
}

#[test]
fn test_overview_layout_audit_across_resolutions() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();

    for w in [1100.0, 1280.0, 1600.0, 1920.0] {
        let mut state = OverviewViewState::default();

        layout_kit::audit::begin();
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 1013.0)));

        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                render_overview_view(ui, &root, &cache, &mut state, true);
            });
        });

        let problems = layout_kit::audit::end();
        assert!(
            problems.is_empty(),
            "Overview layout audit failed at width {w}: {problems:#?}"
        );
    }
}

#[test]
fn test_overview_data_model_and_category_breakdown() {
    let root = create_mock_node_tree();
    let cat_sizes = compute_scoped_category_breakdown(&root);
    let file_types = compute_scoped_file_types(&root);

    assert!(root.size > 0, "Root logical size must be > 0");
    assert_eq!(root.file_count, 4, "Must have exactly 4 files");
    assert_eq!(root.dir_count, 2, "Must have exactly 2 subdirectories");

    // Check category sizes contain Documents and Images
    let doc_idx = FileCategory::ALL
        .iter()
        .position(|c| *c == FileCategory::Documents)
        .unwrap();
    let doc_cat_size = cat_sizes[doc_idx];
    assert!(doc_cat_size > 0, "Documents category size must be > 0");

    let img_idx = FileCategory::ALL
        .iter()
        .position(|c| *c == FileCategory::Images)
        .unwrap();
    let img_cat_size = cat_sizes[img_idx];
    assert!(img_cat_size > 0, "Images category size must be > 0");

    assert_eq!(
        doc_cat_size + img_cat_size,
        root.size,
        "Sum of categories must equal total logical size"
    );

    // Check file types
    assert!(file_types.iter().any(|ft| ft.extension == ".pdf"));
    assert!(file_types.iter().any(|ft| ft.extension == ".jpg"));
    assert!(file_types.iter().any(|ft| ft.extension == ".png"));
    assert!(file_types.iter().any(|ft| ft.extension == ".txt"));
}

#[test]
fn test_overview_components_rendered() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);
    println!("DEBUG CONTEXT MENU TEXTS: {:?}", texts);

    // Verify 4 KPI cards
    assert!(
        texts.iter().any(|t| t.contains("LOGICAL USAGE")),
        "Must render 'LOGICAL USAGE' KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("DISK FOOTPRINT")),
        "Must render 'DISK FOOTPRINT' KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("INDEXED OBJECTS")),
        "Must render 'INDEXED OBJECTS' KPI card"
    );
    assert!(
        texts.iter().any(|t| t.contains("MOUNT & BOUNDARIES")),
        "Must render 'MOUNT & BOUNDARIES' KPI card"
    );

    // Verify Sunburst card header
    assert!(
        texts.iter().any(|t| t.contains("Sunburst Distribution")),
        "Must render 'Sunburst Distribution' card header"
    );

    // Verify Toolbar tabs
    assert!(
        texts.iter().any(|t| t.contains("All Items")),
        "Must render 'All Items' tab"
    );
    assert!(
        texts.iter().any(|t| t.contains("Folders")),
        "Must render 'Folders' tab"
    );
    assert!(
        texts.iter().any(|t| t.contains("Files")),
        "Must render 'Files' tab"
    );
    assert!(
        texts.iter().any(|t| t.contains("File Types")),
        "Must render 'File Types' tab"
    );

    // Verify table items
    assert!(
        texts.iter().any(|t| t == "Documents"),
        "Must render 'Documents' directory row"
    );
    assert!(
        texts.iter().any(|t| t == "Pictures"),
        "Must render 'Pictures' directory row"
    );
}

#[test]
fn test_overview_quick_preview_modal_render() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    // Trigger quick preview on Documents folder
    state.preview_node = Some(root.children[0].path.clone());

    // Frame 1: triggers capture
    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    // Frame 2: modal visible after blur capture / timeout
    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);
    println!("DEBUG CONTEXT MENU TEXTS: {:?}", texts);

    assert!(
        texts.iter().any(|t| t.contains("Quick Preview")),
        "Must render 'Quick Preview' modal title"
    );
    assert!(
        texts.iter().any(|t| t.contains("DIRECTORY CONTENTS")),
        "Must render 'DIRECTORY CONTENTS' section in preview modal"
    );
    assert!(
        texts.iter().any(|t| t.contains("LOGICAL SIZE")),
        "Must render 'LOGICAL SIZE' in preview modal"
    );
    assert!(
        texts.iter().any(|t| t.contains("report.pdf")),
        "Must render preview child 'report.pdf'"
    );
}

#[test]
fn test_overview_file_quick_preview_bloat_context() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    // Trigger quick preview on report.pdf (a file inside Documents)
    state.preview_node = Some(root.children[0].children[0].path.clone());

    // Frame 1: triggers capture
    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    // Frame 2: modal visible after blur capture / timeout
    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);

    assert!(
        texts
            .iter()
            .any(|t| t.contains("FILE INFORMATION & BLOAT DIAGNOSTICS")),
        "Must render 'FILE INFORMATION & BLOAT DIAGNOSTICS' section header"
    );
    assert!(
        texts.iter().any(|t| t.contains("DIRECTORY DOMINANCE")),
        "Must render 'DIRECTORY DOMINANCE' metric card"
    );
    assert!(
        texts.iter().any(|t| t.contains("PEER FILE ANOMALY")),
        "Must render 'PEER FILE ANOMALY' metric card"
    );
    assert!(
        texts.iter().any(|t| t.contains("ALLOCATION EFFICIENCY")),
        "Must render 'ALLOCATION EFFICIENCY' metric card"
    );
}

#[test]
fn test_overview_file_type_accumulation_and_quick_preview_inspector() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    // 1. Verify file type accumulation in OverviewListTab::FileTypes
    state.active_list_tab = OverviewListTab::FileTypes;

    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        ..Default::default()
    };

    let output = ctx.run(input.clone(), |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);
    assert!(
        texts.iter().any(|t| t == ".pdf"),
        "Must accumulate and render '.pdf' row in FileTypes mode"
    );
    assert!(
        texts.iter().any(|t| t == ".jpg"),
        "Must accumulate and render '.jpg' row in FileTypes mode"
    );

    // 2. Trigger quick preview on accumulated .pdf row
    state.preview_file_type = Some((".pdf".to_string(), FileCategory::Documents));

    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output_preview = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let preview_texts = collect_texts(&output_preview.shapes);

    // Modal Title & Category Badge
    assert!(
        preview_texts
            .iter()
            .any(|t| t.contains("Quick Preview · File Type: .pdf")),
        "Must render File Type Quick Preview modal header"
    );
    assert!(
        preview_texts.iter().any(|t| t == "Documents"),
        "Must render category badge 'Documents' in modal"
    );

    // Left Column Metadata
    assert!(
        preview_texts.iter().any(|t| t.contains("FILE EXTENSION")),
        "Must render FILE EXTENSION label"
    );
    assert!(
        preview_texts.iter().any(|t| t.contains("CUMULATIVE SIZE")),
        "Must render CUMULATIVE SIZE label"
    );

    // Right Column File List: MUST show matching file name AND FULL PATH!
    assert!(
        preview_texts.iter().any(|t| t == "report.pdf"),
        "Must render matching file name 'report.pdf'"
    );
    assert!(
        preview_texts
            .iter()
            .any(|t| t.contains("/home/testuser/Documents/report.pdf")),
        "Must render full file path '/home/testuser/Documents/report.pdf' per user specification"
    );

    // Footer action buttons
    assert!(
        preview_texts.iter().any(|t| t == "Open File"),
        "Must render 'Open File' action button in modal footer"
    );
    assert!(
        preview_texts.iter().any(|t| t == "Show in Files"),
        "Must render 'Show in Files' action button in modal footer"
    );
    assert!(
        preview_texts.iter().any(|t| t == "Copy Path"),
        "Must render 'Copy Path' action button in modal footer"
    );
}

#[test]
fn test_overview_trash_confirmation_modal_render() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    // Trigger confirmation modal for an item
    state.confirm_trash = Some((
        PathBuf::from("/home/testuser/Documents/report.pdf"),
        2_500_000,
        "report.pdf".to_string(),
    ));

    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);
    println!("DEBUG CONTEXT MENU TEXTS: {:?}", texts);

    assert!(
        texts.iter().any(|t| t.contains("Move Item to Trash?")),
        "Must render 'Move Item to Trash?' title"
    );
    assert!(
        texts.iter().any(|t| t.contains("report.pdf")),
        "Must name target file 'report.pdf' in confirmation dialog"
    );
    assert!(
        texts.iter().any(|t| t.contains("Cancel")),
        "Must have 'Cancel' button"
    );
}

#[test]
fn test_overview_context_menu_popover_render() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    // Trigger context menu
    state.context_menu = Some((
        PathBuf::from("/home/testuser/Documents/report.pdf"),
        Pos2::new(500.0, 400.0),
    ));
    state.context_menu_just_opened = true;

    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);
    println!("DEBUG CONTEXT MENU TEXTS: {:?}", texts);

    assert!(
        texts.iter().any(|t| t.contains("Copy Path")),
        "Must render 'Copy Path' in context menu"
    );
    assert!(
        texts.iter().any(|t| t.contains("Open in Files")),
        "Must render 'Open in Files' in context menu"
    );
    assert!(
        texts.iter().any(|t| t.contains("Open Terminal Here")),
        "Must render 'Open Terminal Here' in context menu"
    );
    assert!(
        texts.iter().any(|t| t.contains("Move to Trash")),
        "Must render 'Move to Trash' in context menu"
    );
}

#[test]
fn test_overview_fullscreen_table_height_stretches() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();

    // Fullscreen 1920x1080
    let h = 1080.0_f32;
    let mut state = OverviewViewState::default();

    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, h))),
        ..Default::default()
    };

    let output = ctx.run(input, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    // Find the bottom-most major glass card rect (the OverviewTable card)
    let mut card_bottoms: Vec<f32> = Vec::new();
    for s in &output.shapes {
        let r = s.shape.visual_bounding_rect();
        if r.width() > 1000.0 && r.height() > 300.0 {
            card_bottoms.push(r.max.y);
        }
    }

    let max_bottom = card_bottoms.iter().copied().fold(0.0_f32, f32::max);
    assert!(
        max_bottom > 950.0,
        "Table card bottom in fullscreen 1080p must extend near the bottom (found {:.1}px)",
        max_bottom
    );
}

#[test]
fn test_overview_grid_mode_rendering_and_interaction() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();
    state.mode = disk_lens::ui::overview_view::OverviewMode::Grid;

    let input1 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input1, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let input2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    let output = ctx.run(input2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });

    let texts = collect_texts(&output.shapes);

    // Verify grid subbar controls
    assert!(
        texts.iter().any(|t| t.to_uppercase().contains("SORT:")),
        "Grid mode must render 'SORT:' label in subbar"
    );
    assert!(
        texts.iter().any(|t| t.contains("SIZE")),
        "Grid mode must render sort pill for 'SIZE'"
    );

    // Verify grid cards render items
    assert!(
        texts.iter().any(|t| t == "Documents"),
        "Grid mode must render 'Documents' tile card"
    );
    assert!(
        texts.iter().any(|t| t == "Pictures"),
        "Grid mode must render 'Pictures' tile card"
    );
}

#[test]
fn test_overview_vim_navigation_j_k_slash_d_enter() {
    let ctx = egui::Context::default();
    AppTheme::apply_dark(&ctx);

    let root = create_mock_node_tree();
    let cache = AnalysisCache::default();
    let mut state = OverviewViewState::default();

    // 1. Initial render (no keys)
    let input0 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.0),
        ..Default::default()
    };
    let _ = ctx.run(input0, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert!(state.selected_node.is_none());
    assert!(!state.focus_search);

    // 2. Press '/' -> focus_search becomes true then requested
    let mut input_slash = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.1),
        ..Default::default()
    };
    input_slash.events.push(egui::Event::Key {
        key: egui::Key::Slash,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_slash, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert!(
        !state.focus_search,
        "focus_search is consumed and requested focus"
    );
    // Search box now has focus! Verify that typing invariant protects search input:
    assert!(
        ctx.memory(|m| m.focused().is_some()),
        "Search input must have keyboard focus after '/'"
    );

    // Clear focus to return to table navigation
    ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
    assert!(
        ctx.memory(|m| m.focused().is_none()),
        "Focus is now surrendered"
    );

    // 3. Press 'J' -> selects first item
    let mut input_j = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.2),
        ..Default::default()
    };
    input_j.events.push(egui::Event::Key {
        key: egui::Key::J,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_j, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert!(
        state.selected_node.is_some(),
        "Pressing 'j' must select first item"
    );
    let first_selected = state.selected_node.clone().unwrap();

    // 4. Press 'J' again -> moves to second item
    let mut input_j2 = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.3),
        ..Default::default()
    };
    input_j2.events.push(egui::Event::Key {
        key: egui::Key::J,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_j2, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    let second_selected = state.selected_node.clone().unwrap();
    assert_ne!(
        first_selected, second_selected,
        "Pressing 'j' moves selection to next item"
    );

    // 5. Press 'K' -> moves back to first item
    let mut input_k = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.4),
        ..Default::default()
    };
    input_k.events.push(egui::Event::Key {
        key: egui::Key::K,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_k, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert_eq!(
        state.selected_node,
        Some(first_selected.clone()),
        "Pressing 'k' moves back to previous item"
    );

    // 6. Press 'D' -> triggers confirm_trash dialog (Safety Invariant 14)
    let mut input_d = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.5),
        ..Default::default()
    };
    input_d.events.push(egui::Event::Key {
        key: egui::Key::D,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_d, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert!(
        state.confirm_trash.is_some(),
        "Pressing 'd' must open confirm_trash dialog"
    );
    let (target_p, _, _) = state.confirm_trash.as_ref().unwrap();
    assert_eq!(
        target_p, &first_selected,
        "confirm_trash target must match selected node"
    );

    // 7. Dismiss confirm_trash dialog
    state.confirm_trash = None;

    // 8. Press 'L' -> dives into folder
    let mut input_l = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.6),
        ..Default::default()
    };
    input_l.events.push(egui::Event::Key {
        key: egui::Key::L,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_l, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert_eq!(
        state.current_path, first_selected,
        "Pressing 'l' must navigate into directory"
    );

    // 9. Press 'H' -> navigates back to parent
    let mut input_h = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
        time: Some(0.7),
        ..Default::default()
    };
    input_h.events.push(egui::Event::Key {
        key: egui::Key::H,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run(input_h, |c| {
        egui::CentralPanel::default().show(c, |ui| {
            render_overview_view(ui, &root, &cache, &mut state, true);
        });
    });
    assert_eq!(
        state.current_path, root.path,
        "Pressing 'h' must navigate to parent directory"
    );
}
