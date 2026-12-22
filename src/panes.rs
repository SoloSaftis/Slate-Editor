use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub split: f32,
    pub sidebar: f32,
    pub minimap: f32,
    pub open: f32,
    pub themes: f32,
    pub results: f32,
    pub commands: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            split: 0.5,
            sidebar: 210.,
            minimap: 106.,
            open: 138.,
            themes: 330.,
            results: 225.,
            commands: 240.,
        }
    }
}

impl Sizes {
    pub fn panel(&mut self, ui: &mut Ui) -> bool {
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Panel sizes");
            if ui.button("Reset").clicked() {
                *self = Self::default();
            }
            close = ui.button("Done").clicked();
            ui.label("Drag a value or click to type. Panels shrink to fit.");
        });
        ScrollArea::vertical().show(ui, |ui| {
            Grid::new("panel-sizes").show(ui, |ui| {
                for (label, value, min) in [
                    ("Sidebar width", &mut self.sidebar, 100.),
                    ("Open files height", &mut self.open, 32.),
                    ("Minimap width", &mut self.minimap, 32.),
                    ("Themes height", &mut self.themes, 112.),
                    ("Search results height", &mut self.results, 110.),
                    ("Command list height", &mut self.commands, 88.),
                ] {
                    ui.label(label);
                    ui.add(DragValue::new(value).range(min..=8192.).suffix(" px"));
                    ui.end_row();
                }
                let mut percent = self.split * 100.;
                ui.label("Left column");
                if ui
                    .add(DragValue::new(&mut percent).range(10.0..=90.0).suffix("%"))
                    .changed()
                {
                    self.split = percent / 100.;
                }
                ui.end_row();
            });
        });
        close
    }
    pub fn load() -> Self {
        let mut sizes = Self::default();
        for (key, value) in sizes.fields() {
            if let Some(v) = kde::get(key).and_then(|s| s.parse::<f32>().ok())
                && v.is_finite()
                && v > 0.
            {
                *value = v;
            }
        }
        sizes.split = sizes.split.clamp(0.1, 0.9);
        sizes
    }

    pub(super) fn fields(&mut self) -> [(&'static str, &mut f32); 7] {
        [
            ("split_ratio", &mut self.split),
            ("sidebar_width", &mut self.sidebar),
            ("minimap_width", &mut self.minimap),
            ("open_height", &mut self.open),
            ("themes_height", &mut self.themes),
            ("results_height", &mut self.results),
            ("commands_height", &mut self.commands),
        ]
    }

    pub fn save_changes(mut self, previous: &mut Self) {
        for ((key, value), (_, old)) in self.fields().into_iter().zip(previous.fields()) {
            if *value != *old {
                kde::set(key, *value);
                *old = *value;
            }
        }
    }
}

// Leave a wide hit area on both sides of each thin painted divider.
pub fn divider(ui: &mut Ui, id: Id, area: Rect, x: f32, label: &str) -> Response {
    let hit = Rect::from_center_size(pos2(x, area.center().y), vec2(10., area.height()));
    let response = ui
        .interact(hit, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeHorizontal)
        .on_hover_text(format!("Drag to resize {label} · Double-click to reset"));
    let active = response.hovered() || response.dragged();
    let ink = if active {
        ui.visuals().widgets.hovered.bg_stroke.color
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.45)
    };
    ui.painter().vline(
        x,
        area.y_range(),
        Stroke::new(if active { 2. } else { 1. }, ink),
    );
    ui.painter().vline(
        x,
        area.center().y - 14. ..=area.center().y + 14.,
        Stroke::new(3., ink),
    );
    response
}

pub fn horizontal(ui: &mut Ui, name: &'static str, area: Rect, y: f32) -> Response {
    let hit = Rect::from_center_size(pos2(area.center().x, y), vec2(area.width(), 12.));
    let response = ui
        .interact(hit, Id::unique(name), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::ResizeVertical)
        .on_hover_text("Drag to resize · Double-click to reset");
    let active = response.hovered() || response.dragged();
    let ink = if active {
        ui.visuals().widgets.hovered.bg_stroke.color
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.5)
    };
    ui.painter().hline(
        area.x_range(),
        y,
        Stroke::new(if active { 2. } else { 1. }, ink),
    );
    ui.painter().hline(
        area.center().x - 16. ..=area.center().x + 16.,
        y,
        Stroke::new(3., ink),
    );
    response
}

impl Editor {
    pub fn split(&mut self) {
        if self.panes.is_some() {
            return;
        }
        let first = self.i;
        if self.docs.len() == 1 {
            self.push(Doc::default());
            self.i = first;
        }
        self.panes = Some([
            self.docs[first].id,
            self.docs[(first + 1) % self.docs.len()].id,
        ]);
        self.focus = true;
    }
    pub fn workspace(&mut self, ui: &mut Ui) {
        let Some(mut ids) = self.panes else {
            return self.edit(ui, self.i);
        };
        if self.docs.len() < 2 {
            self.panes = None;
            return self.edit(ui, self.i);
        }
        let current = self.docs[self.i].id;
        if !ids.contains(&current) {
            ids[self.active_side] = current
        }
        self.active_side = usize::from(ids[1] == current);
        let other = 1 - self.active_side;
        if !self.docs.iter().any(|d| d.id == ids[other]) {
            ids[other] = self.docs[(self.i + 1) % self.docs.len()].id
        }
        self.panes = Some(ids);
        let rect = ui.available_rect_before_wrap();
        let min = (120. / rect.width()).min(0.5);
        let ratio = self.sizes.split.clamp(min, 1. - min);
        let x = rect.left() + rect.width() * ratio;
        let handle = divider(ui, Id::unique("split-divider"), rect, x, "columns");
        if handle.double_clicked() {
            self.sizes.split = Sizes::default().split;
        } else if (handle.dragged() || handle.drag_stopped())
            && let Some(pos) = handle.interact_pointer_pos()
        {
            self.sizes.split = ((pos.x - rect.left()) / rect.width()).clamp(min, 1. - min);
        }
        for (side, id) in ids.into_iter().enumerate() {
            let index = self.docs.iter().position(|d| d.id == id).unwrap();
            let mut r = rect;
            if side == 0 {
                r.max.x = x - 5.
            } else {
                r.min.x = x + 5.
            }
            if ui.is_enabled()
                && ui.input(|i| {
                    i.pointer.any_pressed()
                        && i.pointer.interact_pos().is_some_and(|p| r.contains(p))
                })
                && ui.rect_contains_pointer(r)
            {
                self.i = index;
                self.active_side = side;
                self.focus = true;
            }
            let header = Rect::from_min_size(r.min, vec2(r.width(), 24.));
            let painter = ui.painter_at(header);
            painter.rect_filled(header, 0., self.colors.bar);
            painter.text(
                header.left_center() + vec2(12., 0.),
                Align2::LEFT_CENTER,
                self.docs[index].name(),
                FontId::proportional(12.),
                if index == self.i {
                    self.colors.accent
                } else {
                    self.colors.quiet
                },
            );
            r.min.y += 24.;
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                ui.set_clip_rect(r);
                self.edit(ui, index)
            });
        }
    }
}
