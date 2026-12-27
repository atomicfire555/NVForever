//! Pictures of the live tools' windows, for looking at them without a game or a GPU: a window
//! of `Headless` painted to a PNG over a plain ground [fork only]. Tests only.
use bevy_egui::egui;
use nvf_play::tool_kit::headless::{Headless, VIEW};

/// Draws what `ui` shows in one frame of `h` to the PNG file `to`.
pub fn write(h: &Headless, to: &std::path::Path, mut ui: impl FnMut(&egui::Context)) {
    let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, VIEW)), ..Default::default() };
    let out = h.ctx.run_ui(raw, |root| ui(root.ctx()));
    let font = h.ctx.fonts(|f| f.image());
    let (w, hgt) = (VIEW.x as usize, VIEW.y as usize);
    let mut px = vec![[70.0f32, 62.0, 50.0]; w * hgt];
    for c in h.ctx.tessellate(out.shapes, 1.0) {
        let egui::epaint::Primitive::Mesh(mesh) = c.primitive else { continue };
        for t in mesh.indices.chunks(3) {
            let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
            let cross = |a: egui::Pos2, b: egui::Pos2, p: egui::Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            let area = cross(v[0].pos, v[1].pos, v[2].pos);
            if area.abs() < 1.0e-6 {
                continue;
            }
            let clip = c.clip_rect;
            let lo = |f: fn(egui::Pos2) -> f32, l: f32| v.iter().map(|q| f(q.pos)).fold(f32::MAX, f32::min).max(l).floor().max(0.0) as usize;
            let hi = |f: fn(egui::Pos2) -> f32, l: f32| v.iter().map(|q| f(q.pos)).fold(f32::MIN, f32::max).min(l).ceil().max(0.0) as usize;
            for y in lo(|p| p.y, clip.min.y)..hi(|p| p.y, clip.max.y).min(hgt) {
                for x in lo(|p| p.x, clip.min.x)..hi(|p| p.x, clip.max.x).min(w) {
                    let at = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let b = [cross(v[1].pos, v[2].pos, at), cross(v[2].pos, v[0].pos, at), cross(v[0].pos, v[1].pos, at)].map(|q| q / area);
                    if b.iter().any(|q| *q < 0.0) || !clip.contains(at) {
                        continue;
                    }
                    let mix = |f: &dyn Fn(&egui::epaint::Vertex) -> f32| (0..3).map(|i| b[i] * f(&v[i])).sum::<f32>();
                    let uv = [mix(&|q| q.uv.x) * font.size[0] as f32 - 0.5, mix(&|q| q.uv.y) * font.size[1] as f32 - 0.5];
                    let texel = |dx: usize, dy: usize| {
                        let (tx, ty) = ((uv[0].max(0.0) as usize + dx).min(font.size[0] - 1), (uv[1].max(0.0) as usize + dy).min(font.size[1] - 1));
                        f32::from(font.pixels[ty * font.size[0] + tx].a()) / 255.0
                    };
                    let (fx, fy) = (uv[0].max(0.0).fract(), uv[1].max(0.0).fract());
                    let cover = (texel(0, 0) * (1.0 - fx) + texel(1, 0) * fx) * (1.0 - fy) + (texel(0, 1) * (1.0 - fx) + texel(1, 1) * fx) * fy;
                    let a = mix(&|q| f32::from(q.color.a())) / 255.0 * cover;
                    let col = [mix(&|q| f32::from(q.color.r())), mix(&|q| f32::from(q.color.g())), mix(&|q| f32::from(q.color.b()))];
                    let p = &mut px[y * w + x];
                    (0..3).for_each(|i| p[i] = p[i] * (1.0 - a) + col[i] * cover);
                }
            }
        }
    }
    let file = std::fs::File::create(to).unwrap();
    let mut e = png::Encoder::new(file, w as u32, hgt as u32);
    e.set_color(png::ColorType::Rgb);
    let bytes: Vec<u8> = px.iter().flatten().map(|v| v.clamp(0.0, 255.0) as u8).collect();
    e.write_header().unwrap().write_image_data(&bytes).unwrap();
}
