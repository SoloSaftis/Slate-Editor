//! An independently repainted top-level window in Slate's existing event loop.
use super::*;
use std::sync::{Arc, Mutex, mpsc};

type Listing = std::io::Result<Vec<PathBuf>>;

fn list(dir: &Path) -> Listing {
    let mut folders = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() || (kind.is_symlink() && entry.path().is_dir()) {
            folders.push(entry.path());
        }
    }
    folders.sort_by_cached_key(|p| {
        p.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    Ok(folders)
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn resolve(base: &Path, text: &str) -> PathBuf {
    if text == "~" {
        home()
    } else if let Some(rest) = text.strip_prefix("~/") {
        home().join(rest)
    } else {
        base.join(text)
    }
}

#[derive(Default)]
struct Browser {
    dir: PathBuf,
    location: String,
    filter: String,
    hidden: bool,
    selected: Option<PathBuf>,
    rows: Vec<PathBuf>,
    back: Vec<PathBuf>,
    error: String,
    pending: Option<mpsc::Receiver<Listing>>,
    accept: bool,
    result: Option<Option<PathBuf>>,
}

impl Browser {
    fn navigate(&mut self, c: &Context, path: PathBuf, remember: bool, accept: bool) {
        if remember && path != self.dir && !self.dir.as_os_str().is_empty() {
            self.back.push(self.dir.clone());
        }
        self.dir = std::path::absolute(&path).unwrap_or(path);
        self.location = self.dir.to_string_lossy().into_owned();
        self.filter.clear();
        self.rows.clear();
        self.error.clear();
        self.selected = None;
        self.accept = accept;
        let (send, recv) = mpsc::channel();
        self.pending = Some(recv);
        let path = self.dir.clone();
        let ctx = c.clone();
        // Dropping the previous receiver makes late results harmless.
        std::thread::spawn(move || {
            if send.send(list(&path)).is_ok() {
                ctx.request_repaint_of(window_id());
            }
        });
    }
    fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => self.error = "Folder scan interrupted".into(),
            Ok(Err(e)) => self.error = e.to_string(),
            Ok(Ok(rows)) => {
                self.rows = rows;
                if self.accept {
                    self.result = Some(Some(self.dir.clone()));
                }
            }
        }
        self.pending = None;
    }
    fn target(&self) -> PathBuf {
        if self.location != self.dir.to_string_lossy() {
            resolve(&self.dir, &self.location)
        } else {
            self.selected.clone().unwrap_or_else(|| self.dir.clone())
        }
    }
    fn ui(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        if c.input_mut(|i| {
            i.viewport().close_requested() || i.consume_key(Modifiers::NONE, Key::Escape)
        }) {
            self.result = Some(None);
            return;
        }
        self.poll();
        if self.result.is_some() {
            return;
        }
        let mut go = None;
        let mut accept = false;
        let mut back = false;
        let mut up = c.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowUp));
        let mut enter = c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let focus = c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::L));
        CentralPanel::default()
            .frame(Frame::new().fill(ui.visuals().window_fill).inner_margin(14))
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 29.;
                ui.horizontal(|ui| {
                    back = ui
                        .add_enabled(!self.back.is_empty(), Button::new("Back"))
                        .clicked();
                    up |= ui
                        .add_enabled(self.dir.parent().is_some(), Button::new("Up"))
                        .on_hover_text("Parent folder  Alt+Up")
                        .clicked();
                    if ui.button("Home").clicked() {
                        go = Some(home());
                    }
                    let field = ui.add(
                        TextEdit::singleline(&mut self.location)
                            .desired_width((ui.available_width() - 50.).max(65.))
                            .hint_text("Folder path"),
                    );
                    if focus {
                        field.request_focus();
                        let mut state = TextEdit::load_state(&c, field.id).unwrap_or_default();
                        state.cursor.set_char_range(Some(CCursorRange::two(
                            CCursor::new(0),
                            CCursor::new(self.location.chars().count()),
                        )));
                        state.store(&c, field.id);
                    }
                    if field.changed() {
                        self.selected = None;
                    }
                    if ui.button("Go").clicked() || (enter && field.has_focus()) {
                        go = Some(resolve(&self.dir, &self.location));
                        enter = false;
                    }
                });
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    let field = ui.add(
                        TextEdit::singleline(&mut self.filter)
                            .desired_width((ui.available_width() - 150.).max(90.))
                            .hint_text("Filter folders"),
                    );
                    let visibility = ui.checkbox(&mut self.hidden, "Show hidden");
                    if field.changed() || visibility.changed() {
                        self.selected = None;
                    }
                });
                ui.add_space(6.);
                let query = self.filter.to_lowercase();
                let visible: Vec<_> = self
                    .rows
                    .iter()
                    .filter(|p| {
                        let n = p.file_name().unwrap_or_default().to_string_lossy();
                        (self.hidden || !n.starts_with('.'))
                            && (query.is_empty() || n.to_lowercase().contains(&query))
                    })
                    .collect();
                if enter && !query.is_empty() && self.selected.is_none() {
                    go = visible.first().map(|p| (*p).clone());
                    enter = false;
                }
                let room = (ui.available_height() - 78.).max(48.);
                Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .corner_radius(5)
                    .inner_margin(5)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_height(room);
                        if self.pending.is_some() {
                            ui.spinner();
                        } else if !self.error.is_empty() {
                            ui.colored_label(ui.visuals().error_fg_color, &self.error);
                        } else if visible.is_empty() {
                            ui.label(if query.is_empty() {
                                "No visible subfolders"
                            } else {
                                "No matching folders"
                            });
                        } else {
                            ui.spacing_mut().item_spacing.y = 1.;
                            ScrollArea::vertical()
                                .id_salt(("folder-list", &self.dir, &query, self.hidden))
                                .auto_shrink([false, false])
                                .max_height(room)
                                .min_scrolled_height(0.)
                                .show_rows(ui, 30., visible.len(), |ui, range| {
                                    for row in range {
                                        let path = visible[row];
                                        ui.horizontal(|ui| {
                                            let label = path
                                                .file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy();
                                            let button = Button::selectable(
                                                self.selected.as_ref() == Some(path),
                                                (label.as_ref(), Atom::grow()),
                                            )
                                            .truncate()
                                            .min_size(vec2(
                                                (ui.available_width() - 44.).max(1.),
                                                30.,
                                            ));
                                            let r = ui
                                                .add(button)
                                                .on_hover_text(path.display().to_string());
                                            if r.clicked() {
                                                self.location =
                                                    self.dir.to_string_lossy().into_owned();
                                                self.selected = Some(path.clone());
                                            }
                                            if ui
                                                .add_sized(
                                                    [33., 30.],
                                                    Button::new("›").frame_when_inactive(false),
                                                )
                                                .on_hover_text("Browse this folder")
                                                .clicked()
                                                || r.double_clicked()
                                            {
                                                go = Some(path.clone());
                                            }
                                        });
                                    }
                                });
                        }
                    });
                ui.add_space(5.);
                ui.add(Label::new(self.target().display().to_string()).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let valid = !self.location.is_empty()
                        && self.pending.is_none()
                        && (self.error.is_empty() || self.location != self.dir.to_string_lossy());
                    accept = ui
                        .add_enabled(
                            valid,
                            Button::new("Open Folder")
                                .selected(true)
                                .min_size(vec2(116., 31.)),
                        )
                        .clicked()
                        || (enter && valid);
                    if ui.button("Cancel").clicked() {
                        self.result = Some(None);
                    }
                    if ui.button("Refresh").clicked() {
                        go = Some(self.dir.clone());
                    }
                });
            });
        if self.result.is_some() {
            return;
        }
        if back {
            if let Some(prev) = self.back.pop() {
                self.navigate(&c, prev, false, false);
            }
        } else if up {
            if let Some(parent) = self.dir.parent() {
                self.navigate(&c, parent.to_owned(), true, false);
            }
        } else if let Some(path) = go {
            self.navigate(&c, path, true, false);
        } else if accept {
            self.navigate(&c, self.target(), true, true);
        }
    }
}
fn window_id() -> ViewportId {
    ViewportId::from_hash_of("slate-open-folder")
}
pub struct Picker {
    browser: Arc<Mutex<Browser>>,
    search: bool,
}
impl Editor {
    pub fn browse(&mut self, c: &Context, search: bool) {
        if let Some(p) = &mut self.picker {
            p.search = search;
            c.send_viewport_cmd_to(window_id(), ViewportCommand::Focus);
            return;
        }
        let start = self
            .root
            .clone()
            .or_else(|| {
                self.docs[self.i]
                    .path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .map(Path::to_owned)
            })
            .unwrap_or_else(home);
        let mut b = Browser::default();
        b.navigate(c, start, false, false);
        self.picker = Some(Picker {
            browser: Arc::new(Mutex::new(b)),
            search,
        });
        c.request_repaint();
    }
    pub fn folder_window(&mut self, c: &Context) {
        let Some(p) = &self.picker else { return };
        let result = p.browser.lock().unwrap().result.take();
        if let Some(choice) = result {
            let search = p.search;
            self.picker = None;
            if let Some(dir) = choice {
                self.root = Some(dir);
                self.side = true;
                self.project.stop();
                self.project = Default::default();
                if search
                    && self.panel == "Find in Files…"
                    && let Some(re) = self.pattern()
                {
                    self.project.run(c, re, self.root.clone(), &self.docs);
                }
            }
            c.send_viewport_cmd(ViewportCommand::Focus);
            self.focus = self.panel.is_empty();
            c.request_repaint();
            return;
        }
        let browser = p.browser.clone();
        c.show_viewport_deferred(
            window_id(),
            ViewportBuilder::default()
                .with_title("Open Folder — Slate")
                .with_app_id("slate-editor")
                .with_inner_size([680., 480.])
                .with_min_inner_size([440., 290.])
                .with_resizable(true),
            move |ui, _| {
                let mut b = browser.lock().unwrap();
                b.ui(ui);
                if b.result.is_some() {
                    ui.ctx().request_repaint_of(ViewportId::ROOT);
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_only_and_path_entry() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        fs::create_dir(dir.join("Zürich")).unwrap();
        fs::create_dir(dir.join("a space")).unwrap();
        fs::create_dir(dir.join(".hidden")).unwrap();
        fs::write(dir.join("note.txt"), "hi").unwrap();
        assert_eq!(
            list(dir).unwrap(),
            vec![dir.join(".hidden"), dir.join("a space"), dir.join("Zürich")]
        );
        assert!(list(&dir.join("note.txt")).is_err());
        assert_eq!(resolve(dir, "a space"), dir.join("a space"));
        assert_eq!(resolve(dir, "~/Projects"), home().join("Projects"));
    }

    #[test]
    fn selecting_or_cancelling_keeps_the_live_document() {
        let c = Context::default();
        let temp = tempfile::tempdir().unwrap();
        let first = temp.path().to_owned();
        let second = first.join("second");
        fs::create_dir(&second).unwrap();
        let mut app = Editor::new(None);
        app.docs[0].text = "unsaved".into();
        app.open(first.clone());
        for choice in [None, Some(second.clone())] {
            app.action(&c, "Open Folder…");
            let browser = app.picker.as_ref().unwrap().browser.clone();
            app.browse(&c, false);
            assert!(Arc::ptr_eq(&browser, &app.picker.as_ref().unwrap().browser));
            browser.lock().unwrap().result = Some(choice.clone());
            app.folder_window(&c);
            assert_eq!(app.root, Some(choice.unwrap_or_else(|| first.clone())));
            assert!(app.picker.is_none());
            assert_eq!(app.docs[0].text, "unsaved");
            assert!(app.docs[0].dirty());
        }
    }
}
