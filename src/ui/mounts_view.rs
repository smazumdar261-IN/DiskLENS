use crate::ui::modals::ModalManager;
use crate::ui::volumes::{PageEvent, VolumesPage};
use eframe::egui::Ui;
use std::path::PathBuf;

pub struct MountsViewState {
    pub volumes_page: VolumesPage,
}

impl Default for MountsViewState {
    fn default() -> Self {
        Self {
            volumes_page: VolumesPage::new(),
        }
    }
}

pub fn render_mounts_view(
    ui: &mut Ui,
    state: &mut MountsViewState,
    _modals: &mut ModalManager,
    _dark_mode: bool,
    on_analyze: &mut dyn FnMut(PathBuf),
) {
    if let Some(PageEvent::Scan(path)) = state.volumes_page.ui(ui) {
        on_analyze(PathBuf::from(path));
    }
}
