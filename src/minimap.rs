//! Reduce the laid-out text to one cached texture. Accumulate ink coverage
//! before compositing so hundreds of rows in a pixel cannot turn it white.
use super::*;
use std::sync::{Arc, Weak};

#[derive(Default)]
pub struct Preview {
    source: Weak<Galley>,
    image: Option<TextureHandle>,
    size: [usize; 2],
    bg: Color32,
    grab: Option<f32>,
}
fn raster(galley: &Galley, atlas: &ColorImage, size: [usize; 2], bg: Color32) -> ColorImage {
    let [width, height] = size;
    let sx = width as f32 / galley.size().x.max(1.);
    let sy = height as f32 / galley.size().y.max(1.);
    let mut ink = vec![[0_f32; 4]; width * height];
    // When the whole glyph falls in one scanline, reuse its column sums.
    // This keeps the cost of editing a large file proportional to character
    // widths rather than the total number of pixels in all glyphs.
    let mut sums = std::collections::HashMap::new();
    for row in &galley.rows {
        let visuals = &row.visuals;
        let vertices = &visuals.mesh.vertices[visuals.glyph_vertex_range.clone()];
        for quad in vertices.as_chunks::<4>().0 {
            let (a, b) = (quad[0], quad[3]);
            let src = b.uv - a.uv;
            if src.x <= 0. || src.y <= 0. {
                continue;
            }
            let origin = row.pos + a.pos.to_vec2();
            let step = (b.pos - a.pos) / src;
            let weight = sx * sy * step.x * step.y / 255.;
            let mut accumulate = |x: usize, dest_y: usize, alpha: f32| {
                let dest_x = ((origin.x + (x as f32 + 0.5) * step.x) * sx) as usize;
                if dest_x >= width || dest_y >= height {
                    return;
                }
                let pixel = &mut ink[dest_y * width + dest_x];
                let coverage = alpha * weight;
                for channel in 0..3 {
                    pixel[channel] += coverage * a.color[channel] as f32;
                }
                pixel[3] += coverage;
            };
            let first_y = (origin.y * sy) as usize;
            if first_y == ((row.pos.y + b.pos.y) * sy) as usize {
                let key = (
                    a.uv.x as usize,
                    a.uv.y as usize,
                    src.x as usize,
                    src.y as usize,
                );
                let columns = sums.entry(key).or_insert_with(|| {
                    let mut columns = vec![0_f32; key.2];
                    for y in key.1..key.1 + key.3 {
                        let start = y * atlas.width() + key.0;
                        if let Some(strip) = atlas.pixels.get(start..start + key.2) {
                            for (col, t) in columns.iter_mut().zip(strip) {
                                *col += t.a() as f32;
                            }
                        }
                    }
                    columns
                });
                for (x, &alpha) in columns.iter().enumerate() {
                    accumulate(x, first_y, alpha);
                }
                continue;
            }
            for y in 0..src.y as usize {
                let dest_y = ((origin.y + (y as f32 + 0.5) * step.y) * sy) as usize;
                if dest_y >= height {
                    continue;
                }
                let offset = (a.uv.y as usize + y) * atlas.width() + a.uv.x as usize;
                let Some(strip) = atlas.pixels.get(offset..offset + src.x as usize) else {
                    continue;
                };
                for (x, texel) in strip.iter().enumerate() {
                    if texel.a() == 0 {
                        continue;
                    }
                    accumulate(x, dest_y, texel.a() as f32);
                }
            }
        }
    }
    let mut result = ColorImage::filled(size, bg);
    for (dest, [r, g, b, coverage]) in result.pixels.iter_mut().zip(ink) {
        if coverage > 0. {
            let color = Color32::from_rgb(
                (r / coverage) as u8,
                (g / coverage) as u8,
                (b / coverage) as u8,
            );
            *dest = bg.lerp_to_gamma(color, (coverage * 2.1).min(0.86));
        }
    }
    result
}

impl Preview {
    #[cfg(test)]
    pub fn texture(&self) -> TextureId {
        self.image.as_ref().unwrap().id()
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        id: u64,
        out: &scroll_area::ScrollAreaOutput<text_edit::TextEditOutput>,
        colors: Palette,
    ) -> Option<f32> {
        let galley = &out.inner.galley;
        let bounds = area.shrink2(vec2(3., 4.));
        if !bounds.is_positive() || galley.size().y <= 0. {
            return None;
        }
        let ppp = ui.ctx().pixels_per_point();
        let scale = (bounds.width() / galley.size().x.max(1.)).min(0.42);
        let extent = (galley.size() * scale)
            .min(bounds.size())
            .max(Vec2::splat(1.));
        let size = [
            (extent.x * ppp).round().clamp(1., 1024.) as usize,
            (extent.y * ppp).round().clamp(1., 4096.) as usize,
        ];
        if self.source.as_ptr() != Arc::as_ptr(galley) || self.size != size || self.bg != colors.bg
        {
            let atlas = ui.ctx().fonts(|fonts| fonts.image());
            let pixels = raster(galley, &atlas, size, colors.bg);
            self.image = Some(ui.ctx().load_texture(
                "document overview",
                pixels,
                TextureOptions::LINEAR,
            ));
            self.size = size;
            self.bg = colors.bg;
            self.source = Arc::downgrade(galley);
        }
        let painter = ui.painter_at(area);
        let track = Rect::from_min_size(bounds.min, vec2(bounds.width(), extent.y));
        if let Some(texture) = &self.image {
            painter.image(
                texture.id(),
                Rect::from_min_size(bounds.min, extent),
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        let response = ui.interact(area, Id::unique(("map", id)), Sense::click_and_drag());
        let view = out.inner_rect.height();
        let doc = galley.size().y;
        let y = out.state.clamped_offset().y;
        let unit = track.height() / doc;
        let marker_height = (view * unit).clamp(9_f32.min(track.height()), track.height());
        let top = (track.top() + y * unit).min(track.bottom() - marker_height);
        let marker =
            Rect::from_min_size(pos2(track.left(), top), vec2(track.width(), marker_height));
        if doc > view || response.hovered() {
            let accent = colors.accent;
            painter.rect_filled(
                marker,
                2,
                accent.gamma_multiply(if response.hovered() || response.dragged() {
                    0.23
                } else {
                    0.13
                }),
            );
            painter.rect_stroke(
                marker,
                2,
                Stroke::new(1., accent.gamma_multiply(0.85)),
                StrokeKind::Inside,
            );
            painter.vline(marker.left(), marker.y_range(), Stroke::new(2., accent));
        }
        // A quick flick may end before egui emits a drag-start frame.
        let released = self.grab.is_some() && ui.input(|i| i.pointer.primary_released());
        if response.is_pointer_button_down_on()
            || response.clicked()
            || response.drag_stopped()
            || released
        {
            let pt = response
                .interact_pointer_pos()
                .or_else(|| ui.input(|i| i.pointer.interact_pos()))?;
            let pressed = ui.input(|i| i.pointer.press_origin()).unwrap_or(pt);
            let grab = *self.grab.get_or_insert_with(|| {
                if marker.contains(pressed) {
                    pressed.y - (track.top() + y * unit)
                } else {
                    view * unit / 2.
                }
            });
            let limit = (doc - view).max(0.);
            let target = if pt.y <= track.top() {
                0.
            } else if pt.y >= track.bottom() {
                limit
            } else {
                ((pt.y - track.top() - grab) / unit).clamp(0., limit)
            };
            if released || response.clicked() || response.drag_stopped() {
                self.grab = None;
            }
            ui.ctx().request_repaint();
            return Some(target);
        }
        self.grab = None;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_rows_preserve_ink_colors_and_blank_sections() {
        let ctx = Context::default();
        let mut job = LayoutJob::default();
        for (line, color) in [
            ("alpha beta\n", Color32::RED),
            ("\n", Color32::WHITE),
            ("   gamma\n", Color32::GREEN),
        ] {
            job.append(
                &line.repeat(1000),
                0.,
                TextFormat {
                    font_id: FontId::monospace(14.),
                    color,
                    ..Default::default()
                },
            );
        }
        let _ = ctx.run_ui(RawInput::default(), |ui| {
            let galley = ui.fonts_mut(|f| f.layout_job(job.clone()));
            let atlas = ui.ctx().fonts(|f| f.image());
            for bg in [Color32::BLACK, Color32::WHITE] {
                let image = raster(&galley, &atlas, [60, 90], bg);
                let line = |y: usize| &image.pixels[y * 60..(y + 1) * 60];
                assert!(line(15).iter().any(|c| c.r().saturating_sub(c.g()) > 20));
                assert!(line(45).iter().all(|c| *c == bg));
                assert!(line(75)[..12].iter().all(|c| *c == bg));
                assert!(line(75).iter().any(|c| c.g().saturating_sub(c.r()) > 20));
                assert!(line(15).iter().all(|c| c.r().abs_diff(c.g()) < 230));
            }
        });
    }
}
