use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Tab(usize),
    Window(usize),
    // eframe delivers our own Close command as another native close request.
    Approved,
}

#[derive(Clone, Copy)]
pub(super) enum Answer {
    Save,
    Discard,
    Cancel,
}

impl Editor {
    // eframe checks CancelClose even on logic-only passes where ui never runs.
    pub(super) fn guard_native_close(&mut self, c: &Context) {
        if !c.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.closing.is_none() {
            if let Some(index) = self.docs.iter().position(Doc::dirty) {
                self.prompt_close(c, Request::Window(index));
            } else {
                self.closing = Some(Request::Approved);
            }
        }
        if self.closing != Some(Request::Approved) {
            c.send_viewport_cmd(ViewportCommand::CancelClose);
            if c.input(|i| i.viewport().visible() == Some(false)) {
                c.send_viewport_cmd(ViewportCommand::Visible(true));
                c.send_viewport_cmd(ViewportCommand::Minimized(false));
                c.send_viewport_cmd(ViewportCommand::Focus);
            }
            c.request_repaint();
        }
    }

    pub(super) fn prompt_close(&mut self, c: &Context, request: Request) {
        self.completion.clear();
        self.closing = Some(request);
        c.request_repaint();
    }

    pub(super) fn exit_from(&mut self, c: &Context, start: usize) {
        if let Some(index) = (start..self.docs.len()).find(|&i| self.docs[i].dirty()) {
            self.prompt_close(c, Request::Window(index));
        } else {
            self.closing = Some(Request::Approved);
            c.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    pub(super) fn save_prompt(&self, c: &Context) -> Option<Answer> {
        let index = match self.closing? {
            Request::Tab(i) | Request::Window(i) => i,
            Request::Approved => return None,
        };
        let escape = c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        // egui normally treats any Enter or Space press as a click, even repeats.
        let enter = c.input_mut(|i| {
            i.events.retain(|event| {
                !matches!(event, Event::Key {
                key: Key::Enter | Key::Space, pressed: true, repeat, modifiers, ..
            } if *repeat || !modifiers.is_none())
            });
            i.key_pressed(Key::Enter)
        });
        let mut answer = None;
        Modal::new(Id::unique(("save-changes", self.docs[index].id)))
            .frame(
                Frame::window(&c.global_style())
                    .corner_radius(10)
                    .inner_margin(16),
            )
            .show(c, |ui| {
                ui.set_width(320.);
                let widgets = &mut ui.visuals_mut().widgets;
                for w in [
                    &mut widgets.inactive,
                    &mut widgets.active,
                    &mut widgets.hovered,
                    &mut widgets.open,
                ] {
                    w.corner_radius = 6.into();
                }
                ui.spacing_mut().item_spacing.y = 8.;
                ui.heading("Save changes before closing?");
                ui.add(
                    Label::new(format!("Tab {} · {}", index + 1, self.docs[index].name()))
                        .truncate(),
                )
                .on_hover_text(self.docs[index].title(true));
                ui.label("Choose No to discard unsaved changes.");
                let size = vec2(ui.available_width(), 34.);
                let mut choice = |label: &str, tint: Color32| {
                    // Keep native focus and keyboard activation, but paint hover
                    // independently. egui normally treats keyboard focus as a press.
                    let face = ui.painter().add(Shape::Noop);
                    let button = ui.add_sized(
                        size,
                        Button::new(
                            RichText::new(label)
                                .strong()
                                .color(ui.visuals().widgets.inactive.fg_stroke.color),
                        )
                        .frame(false),
                    );
                    let down = button.is_pointer_button_down_on();
                    let hover = button.hovered();
                    let strength = if down {
                        0.41
                    } else if hover {
                        0.31
                    } else {
                        0.14
                    };
                    let border = if button.has_focus() || hover {
                        Stroke::new(
                            if button.has_focus() { 1.5 } else { 1. },
                            tint.gamma_multiply(if hover { 0.95 } else { 0.68 }),
                        )
                    } else {
                        ui.visuals().widgets.inactive.bg_stroke
                    };
                    let fill = ui
                        .visuals()
                        .widgets
                        .inactive
                        .weak_bg_fill
                        .lerp_to_gamma(tint, strength);
                    ui.painter().set(
                        face,
                        epaint::RectShape::new(button.rect, 6, fill, border, StrokeKind::Inside),
                    );
                    button
                };
                let yes = choice("Yes", SAVE_GREEN);
                let no = choice("No", CLOSE_RED);
                let cancel = ui.add_sized(size, Button::new("Cancel"));
                if !yes.has_focus() && !no.has_focus() && !cancel.has_focus() {
                    yes.request_focus();
                }
                if clicked_inside(&yes) {
                    answer = Some(Answer::Save);
                }
                if clicked_inside(&no) {
                    answer = Some(Answer::Discard);
                }
                if clicked_inside(&cancel) {
                    answer = Some(Answer::Cancel);
                }
            });
        if escape {
            Some(Answer::Cancel)
        } else if enter && answer.is_none() {
            Some(Answer::Save)
        } else {
            answer
        }
    }

    pub(super) fn answer_close(
        &mut self,
        c: &Context,
        answer: Answer,
        save: impl FnOnce(&mut Self) -> bool,
    ) {
        let Some(request) = self.closing.take() else {
            return;
        };
        let index = match request {
            Request::Tab(i) | Request::Window(i) => i,
            Request::Approved => return,
        };
        self.focus = true;
        c.request_repaint();
        match answer {
            Answer::Cancel => return,
            Answer::Save => {
                let active = self.i;
                self.i = index;
                let saved = save(self);
                self.i = active;
                if !saved {
                    return;
                }
            }
            Answer::Discard => {}
        }
        // Defer discards until the whole window closes so Cancel keeps every tab.
        if matches!(request, Request::Window(_)) {
            self.exit_from(c, index + 1);
        } else {
            self.remove_tab(c, index);
        }
    }
}
