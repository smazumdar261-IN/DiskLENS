use eframe::egui::{self, pos2, Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions};

pub struct Backdrop {
    tex: TextureHandle,
    aspect: f32, // width / height of source image
}

impl Backdrop {
    /// Call once at startup (e.g. in App::new or lazily on first dark frame). Decodes the JPEG a single time.
    pub fn load(ctx: &Context) -> Self {
        let bytes = include_bytes!("../../assets/disklens_bg.jpg");
        let img = image::load_from_memory(bytes)
            .expect("bg decode")
            .to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let color = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
        let tex = ctx.load_texture("disklens_bg", color, TextureOptions::LINEAR);
        Self {
            tex,
            aspect: size[0] as f32 / size[1] as f32,
        }
    }

    /// "Cover" fit: fills the window, crops instead of stretching, so the streaks never distort.
    pub fn paint(&self, ctx: &Context) {
        let screen = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::background());

        let win_aspect = screen.width() / screen.height();
        let uv = if win_aspect > self.aspect {
            // window is wider than the image: crop top and bottom
            let vis = self.aspect / win_aspect;
            let m = (1.0 - vis) * 0.5;
            Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
        } else {
            // window is taller or narrower: crop left and right
            let vis = win_aspect / self.aspect;
            let m = (1.0 - vis) * 0.5;
            Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
        };

        p.rect_filled(screen, 0.0, Color32::from_rgb(8, 13, 27)); // fallback under the image
        p.image(self.tex.id(), screen, uv, Color32::WHITE);
        // very light uniform veil as the last guard for contrast
        p.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(8, 13, 27, 40));
    }
}
