# Verified facts and the recipe that proved them

All reproduced with `egui = "=0.30.0"` (headless `Context::run`, no windowing backend).

## Recipe: render shapes to pixels in a unit test
1. `let ctx = Context::default(); ctx.run(RawInput{ screen_rect: Some(..), ..}, |c| { let p = c.layer_painter(LayerId::background()); /* draw */ })`
2. `ctx.tessellate(out.shapes, out.pixels_per_point)` → `Primitive::Mesh` (vertices carry premultiplied `Color32`).
3. Rasterise triangles with barycentric interpolation; blend `dst = src_rgb + dst * (1 - src_a/255)` (egui blends premultiplied, in gamma space).
4. Sample pixels a hair off-centre (`x + 0.5007, y + 0.5011`) so shared edges aren't counted twice.
5. Skip text (glyph meshes are textured); sample away from labels.
Working implementations: `glass.rs` tests and `viz.rs` tests.

## Facts
- `from_rgba_unmultiplied(255,255,255,9).to_array() == [53,53,53,9]`.
- `circle_stroke(centre 100,100, r 60, width 12)` tessellates to radii 59.5 … 72.5 (solid 60.5–71.5).
- `rect_stroke` 1 px on a rect at x = 50: vertices at 48.5/49.5/50.5 → centred on the edge.
- Open `Shape::line` width 10 along x = 100: solid 95.5–104.5 → centred.
- `ctx.fonts(|f| f.definitions())` → compile error (no such method in 0.30).
- `TextFormat { extra_letter_spacing, .. }` exists (used for tracked eyebrows).
- `Painter::hline(range, y, stroke)` accepts both `Rangef` and `RangeInclusive<f32>`.
- `consume_key(Modifiers::NONE, Key::X)` works inside `ctx.input_mut`; skip when `ctx.wants_keyboard_input()`.

- `ViewportCommand::Screenshot(UserData)`, `Event::Screenshot { viewport_id, user_data, image: Arc<ColorImage> }`, `Context::load_texture`, `Painter::image` all exist and compile in 0.30.
- `Context::animate_bool_with_time` returns a smoothly changing 0..1 amount (0, .33, .67, 1 at 50 ms steps for 0.15 s).

## Not verified (don't assume)
Whether a given eframe backend (glow / wgpu) actually delivers `Event::Screenshot` at runtime: test in the app; `fx::BlurBackdrop` falls back after 350 ms.
Behaviour on other egui versions, wgpu vs glow differences in edge AA, HiDPI > 1.0 pixel snapping.
