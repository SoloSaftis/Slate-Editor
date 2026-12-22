use super::*;
use std::{
    collections::HashSet,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
};
const FILE_LIMIT: u64 = 104857600;
const RESULT_LIMIT: usize = 16777216;

#[derive(Clone)]
struct Hit {
    path: Option<PathBuf>,
    id: Option<u64>,
    range: Range<usize>,
    label: String,
    context: String,
}
#[derive(Default)]
struct Results {
    hits: Vec<Hit>,
    bytes: usize,
    skipped: usize,
    limited: bool,
}
#[derive(Default)]
pub struct Project {
    results: Results,
    pending: Option<Receiver<Results>>,
    cancel: Arc<AtomicBool>,
    note: String,
}
impl Results {
    fn scan(
        &mut self,
        re: &Regex,
        path: Option<PathBuf>,
        id: Option<u64>,
        text: &str,
        cancel: &AtomicBool,
    ) {
        let mut prev = 0;
        let mut line = 1;
        let mut cached_line = 0;
        let mut cached_context = String::new();
        let mut start = 0;
        let name = path
            .as_deref()
            .unwrap_or(Path::new("untitled"))
            .to_string_lossy();
        for m in re.find_iter(text) {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let segment = &text[prev..m.start()];
            line += segment.matches('\n').count();
            if let Some(n) = segment.rfind('\n') {
                start = prev + n + 1
            }
            prev = m.start();
            let excerpt_start = text[start..prev]
                .char_indices()
                .rev()
                .nth(99)
                .map_or(start, |(i, _)| start + i);
            let preview: String = text[excerpt_start..]
                .chars()
                .take_while(|c| *c != '\n')
                .take(300)
                .collect();
            if cached_line != line {
                cached_line = line;
                let before = text[..start]
                    .rsplit_terminator('\n')
                    .take(2)
                    .map(|s| s.chars().take(300).collect::<String>())
                    .collect::<Vec<_>>();
                let mut context = before.into_iter().rev().collect::<Vec<_>>();
                context.extend(
                    text[start..]
                        .lines()
                        .take(3)
                        .map(|s| s.chars().take(300).collect::<String>()),
                );
                cached_context = context.join("\n");
            }
            let context = cached_context.clone();
            let label = format!("{name}  •  {line}     {}", preview.trim());
            self.bytes += label.len() + context.len() + std::mem::size_of::<Hit>() + name.len();
            if self.bytes > RESULT_LIMIT {
                self.limited = true;
                break;
            }
            self.hits.push(Hit {
                path: path.clone(),
                id,
                range: m.range(),
                label,
                context,
            });
        }
    }
}
impl Project {
    pub fn stop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.pending = None;
    }
    pub(super) fn run(&mut self, ctx: &Context, re: Regex, root: Option<PathBuf>, docs: &[Doc]) {
        self.stop();
        *self = Self::default();
        let (send, recv) = mpsc::channel();
        self.pending = Some(recv);
        let ctx = ctx.clone();
        let cancel = self.cancel.clone();
        let buffers = docs
            .iter()
            .map(|d| {
                (
                    d.path.clone(),
                    d.id,
                    (d.text.len() as u64 <= FILE_LIMIT).then(|| d.text.clone()),
                )
            })
            .collect::<Vec<_>>();
        std::thread::spawn(move || {
            let mut results = Results::default();
            let mut opened = HashSet::new();
            for (p, id, t) in buffers {
                if let Some(p) = &p {
                    opened.insert(p.canonicalize().unwrap_or_else(|_| p.clone()));
                }
                if let Some(t) = t {
                    results.scan(&re, p, Some(id), &t, &cancel)
                } else {
                    results.skipped += 1
                }
                if results.limited || cancel.load(Ordering::Relaxed) {
                    break;
                }
            }
            let mut dirs = root.into_iter().collect::<Vec<_>>();
            'walk: while let Some(dir) = dirs.pop() {
                let Ok(entries) = fs::read_dir(dir) else {
                    results.skipped += 1;
                    continue;
                };
                for item in entries.flatten() {
                    if results.limited || cancel.load(Ordering::Relaxed) {
                        break 'walk;
                    }
                    let path = item.path();
                    let Ok(kind) = item.file_type() else { continue };
                    if kind.is_dir() {
                        let name = item.file_name();
                        let name = name.to_string_lossy();
                        if !matches!(
                            &*name,
                            ".svn" | ".git" | ".hg" | "CVS" | ".Trash" | "target" | "node_modules"
                        ) && !name.starts_with(".Trash-")
                        {
                            dirs.push(path)
                        }
                        continue;
                    }
                    if !kind.is_file()
                        || opened.contains(&path.canonicalize().unwrap_or_else(|_| path.clone()))
                    {
                        continue;
                    }
                    if item.metadata().map_or(true, |m| m.len() > FILE_LIMIT) {
                        results.skipped += 1;
                        continue;
                    }
                    match fs::read(&path).and_then(|raw| formats::decode(&raw)) {
                        Ok((_, t)) => {
                            results.scan(&re, Some(path), None, &formats::normalize(&t).0, &cancel)
                        }
                        _ => results.skipped += 1,
                    }
                }
            }
            let _ = send.send(results);
            ctx.request_repaint();
        });
    }
    fn poll(&mut self) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(results) => {
                    self.note = format!(
                        "{} matches{} · {} skipped",
                        results.hits.len(),
                        if results.limited {
                            " (limit reached)"
                        } else {
                            ""
                        },
                        results.skipped
                    );
                    self.results = results;
                    self.pending = None
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.note = "Search interrupted".into();
                    self.pending = None
                }
                _ => {}
            }
        }
    }
}
impl Editor {
    fn visit(&mut self, c: &Context, h: Hit) {
        if let Some(i) = self.docs.iter().position(|d| Some(d.id) == h.id) {
            self.i = i
        } else if let Some(path) = h.path {
            self.open(path.clone());
            if !self.docs[self.i]
                .path
                .as_ref()
                .is_some_and(|p| storage::same_file(p, &path))
            {
                return;
            }
        } else {
            return;
        }
        let pattern = self.pattern();
        let d = &mut self.docs[self.i];
        if d.text.get(h.range.clone()).is_some()
            && pattern.is_some_and(|re| {
                re.find_at(&d.text, h.range.start)
                    .is_some_and(|m| m.range() == h.range)
            })
        {
            d.select(c, h.range.start, h.range.end);
            self.jump = true;
            self.focus = true
        } else {
            self.project.note = "File changed. Search again.".into()
        }
    }
    pub fn project_panel(&mut self, ui: &mut Ui) {
        self.project.poll();
        let mut run = false;
        ui.horizontal(|ui| {
            ui.label("Find");
            let r = ui
                .add(TextEdit::singleline(&mut self.q).desired_width(ui.available_width() * 0.48));
            if self.query_focus {
                r.request_focus();
                self.query_focus = false
            }
            let changed = ui.toggle_value(&mut self.case, "Aa").changed()
                | ui.toggle_value(&mut self.rx, ".*").changed()
                | r.changed();
            if changed {
                self.project.stop();
                self.project = Project::default()
            }
            run = ui.button("Find All").clicked()
                || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            if ui.button("×").clicked() {
                self.panel.clear();
                self.focus = true;
                self.project.stop()
            }
        });
        ui.horizontal(|ui| {
            ui.label("Where");
            if ui
                .button(
                    self.root
                        .as_ref()
                        .map_or_else(|| "Open tabs".into(), |p| p.display().to_string()),
                )
                .on_hover_text("Choose a folder")
                .clicked()
            {
                self.browse(ui.ctx(), true);
            }
            if self.project.pending.is_some() {
                ui.spinner();
                if ui.button("Stop").clicked() {
                    self.project.stop()
                }
            } else {
                ui.label(&self.project.note);
            }
        });
        if run {
            if let Some(re) = self.pattern() {
                self.project
                    .run(ui.ctx(), re, self.root.clone(), &self.docs)
            } else {
                self.project.note = "Enter a valid search".into()
            }
        }
        let mut hit = None;
        let hits = &self.project.results.hits;
        if !hits.is_empty() {
            ScrollArea::vertical().min_scrolled_height(0.).show_rows(
                ui,
                22.,
                hits.len(),
                |ui, range| {
                    for h in &hits[range] {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 22.), Sense::click());
                        let painter = ui.painter_at(rect);
                        if response.hovered() {
                            painter.rect_filled(rect, 1., self.colors.side);
                        }
                        painter.text(
                            rect.left_center() + vec2(6., 0.),
                            Align2::LEFT_CENTER,
                            &h.label,
                            FontId::monospace(13.),
                            self.colors.label,
                        );
                        if response.on_hover_text(&h.context).clicked() {
                            hit = Some(h.clone())
                        }
                    }
                },
            );
        }
        if let Some(h) = hit {
            self.visit(ui.ctx(), h)
        }
    }
}

impl Project {
    pub(super) fn snapshot(&mut self) -> serde_json::Value {
        self.poll();
        serde_json::json!({"pending":self.pending.is_some(),"summary":self.note,"hits":self.results.hits.iter().map(|h|serde_json::json!({"path":h.path,"label":h.label,"start":h.range.start,"end":h.range.end})).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_and_modified_tabs() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_owned();
        fs::write(root.join("a.txt"), "disk only").unwrap();
        fs::write(root.join("b.txt"), "first\r\n日本語 needle\r\nlast").unwrap();
        fs::write(root.join("binary"), "needle\0binary").unwrap();
        let mut app = Editor::new(None);
        let c = Context::default();
        app.open(root.join("a.txt"));
        app.docs[0].text = "NEEDLE".into();
        app.q = "needle".into();
        app.project
            .run(&c, app.pattern().unwrap(), Some(root.clone()), &app.docs);
        let result = app
            .project
            .pending
            .take()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert_eq!(result.hits.len(), 2);
        assert_eq!(result.skipped, 1);
        assert!(result.hits[1].context.contains("last"));
        app.visit(&c, result.hits[1].clone());
        let d = &app.docs[app.i];
        assert_eq!(&d.text[d.range()], "needle");
        app.visit(&c, result.hits[0].clone());
        assert_eq!(app.i, 0);
        app.docs[0].text = "edited".into();
        app.visit(&c, result.hits[0].clone());
        assert!(app.project.note.contains("changed"));
        for name in ["a.txt", "b.txt", "binary"] {
            fs::remove_file(root.join(name)).unwrap()
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn encoded_search_offsets_match_the_editor() {
        let root = tempfile::tempdir().unwrap();
        let c = Context::default();
        for enc in [Encoding::Western, Encoding::Bom, Encoding::Be, Encoding::Le] {
            let mut app = Editor::new(None);
            let path = root.path().join("example.txt");
            fs::write(&path, enc.bytes("café\r\n€ needle").unwrap()).unwrap();
            app.q = "needle".into();
            app.project.run(
                &c,
                app.pattern().unwrap(),
                Some(root.path().to_owned()),
                &app.docs,
            );
            let result = app
                .project
                .pending
                .take()
                .unwrap()
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            assert_eq!(result.hits.len(), 1);
            app.visit(&c, result.hits[0].clone());
            let d = &app.docs[app.i];
            assert_eq!(d.encoding, enc);
            assert_eq!(&d.text[d.range()], "needle");
        }
    }

    #[test]
    fn render_project_results() {
        let mut app = Editor::new(None);
        let ctx = Context::default();
        style(&ctx);
        app.open(PathBuf::from("src/completion.rs"));
        app.root = Some("src".into());
        app.action(&ctx, "Find in Files…");
        app.q = "Completion".into();
        app.project
            .run(&ctx, app.pattern().unwrap(), app.root.clone(), &app.docs);
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("preview.png");
        offscreen::render(ctx, app, path.to_string_lossy().into_owned());
        assert!(fs::metadata(path).unwrap().len() > 10000);
    }
}

#[derive(Default)]
pub struct Lookup {
    search: Project,
    pub pattern: Option<Regex>,
    symbol: String,
    beside: bool,
    references: bool,
    symbols: bool,
    filter: String,
    focus: bool,
}
impl Editor {
    pub fn symbols(&mut self, c: &Context) {
        let re=Regex::new(r"\b(?:fn|def|class|interface|struct|trait|type|enum|function|func|const|let|var|mod|record|namespace|union|void|int|bool|string|double|float|char|long|val|fun)[ \t*&]+[\p{L}_]\w*").unwrap();
        self.lookup
            .search
            .run(c, re.clone(), self.root.clone(), &self.docs);
        self.lookup.pattern = Some(re);
        self.lookup.symbol = "Project".into();
        self.lookup.references = false;
        self.lookup.symbols = true;
        self.lookup.beside = false;
        self.lookup.filter.clear();
        self.lookup.focus = true;
        self.msg = "Finding symbols…".into();
    }
    pub fn lookup(&mut self, c: &Context, references: bool, beside: bool, word: Option<String>) {
        let d = &self.docs[self.i];
        let ident = |ch: char| ch == '_' || ch.is_alphanumeric();
        let symbol = word.unwrap_or_else(|| {
            let r = if d.a != d.b {
                d.range()
            } else {
                d.text[..d.b].trim_end_matches(ident).len()
                    ..d.text.len() - d.text[d.b..].trim_start_matches(ident).len()
            };
            d.text[r].into()
        });
        if symbol.is_empty() || symbol.len() > 256 || !symbol.chars().all(ident) {
            self.msg = "Choose an identifier first".into();
            return;
        }
        let name = regex::escape(&symbol);
        let pattern = if references {
            format!(r"\b{name}\b")
        } else {
            format!(
                r"(?m)(?:\b(?:fn|def|class|interface|struct|trait|type|enum|function|func|const|let|var|mod|record|namespace|union|void|int|bool|string|double|float|char|long|val|fun)[ \t*&]+|^[ \t]*(?:public |private |static |async )*[A-Za-z_]\w*[ \t*&]+){name}\b"
            )
        };
        let Ok(re) = Regex::new(&pattern) else { return };
        self.lookup
            .search
            .run(c, re.clone(), self.root.clone(), &self.docs);
        self.lookup.pattern = Some(re);
        self.lookup.symbols = false;
        self.lookup.symbol = symbol;
        self.lookup.references = references;
        self.lookup.beside = beside;
        self.msg = "Looking up symbol…".into();
    }
    pub fn lookup_ui(&mut self, c: &Context) {
        if self.lookup.pattern.is_none() {
            return;
        }
        self.lookup.search.poll();
        if self.lookup.search.pending.is_some() {
            if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.lookup.search.stop();
                self.lookup.pattern = None;
                self.msg.clear()
            }
            return;
        }
        self.msg.clear();
        let hits = &self.lookup.search.results.hits;
        let mut chosen = None;
        let mut beside = self.lookup.beside;
        if hits.is_empty() {
            self.msg = format!(
                "No matches for {} · Open a project folder to search more files",
                self.lookup.symbol
            );
            self.lookup.pattern = None;
            self.focus = true;
            return;
        }
        if hits.len() == 1 && !self.lookup.references && !self.lookup.symbols {
            chosen = Some(hits[0].clone())
        } else {
            let mut close = false;
            let modal = Modal::new(Id::unique("lookup")).show(c, |ui| {
                ui.set_width((c.content_rect().width() - 60.).clamp(200., 620.));
                ui.horizontal_wrapped(|ui| {
                    ui.heading(format!(
                        "{} · {}",
                        if self.lookup.references {
                            "References"
                        } else {
                            "Definitions"
                        },
                        self.lookup.symbol
                    ));
                    ui.checkbox(&mut beside, "Open beside");
                    close = ui.button("Close").clicked();
                });
                let mut enter = false;
                if self.lookup.symbols {
                    let r = ui.add(
                        TextEdit::singleline(&mut self.lookup.filter)
                            .desired_width(f32::INFINITY)
                            .hint_text("Filter symbols or paths"),
                    );
                    if std::mem::take(&mut self.lookup.focus) {
                        r.request_focus();
                    }
                    enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                }
                let q = self.lookup.filter.to_lowercase();
                let matches: Vec<_> = hits
                    .iter()
                    .filter(|h| {
                        !self.lookup.symbols || q.is_empty() || h.label.to_lowercase().contains(&q)
                    })
                    .collect();
                ScrollArea::vertical()
                    .id_salt(&q)
                    .max_height(c.content_rect().height() * 0.5)
                    .show_rows(ui, 26., matches.len(), |ui, rows| {
                        for &hit in &matches[rows] {
                            if ui
                                .add(
                                    Button::new(hit.label.as_str())
                                        .min_size(vec2(ui.available_width(), 26.))
                                        .truncate(),
                                )
                                .on_hover_text(&hit.context)
                                .clicked()
                                || enter
                            {
                                beside |= ui.input(|i| i.modifiers.command);
                                chosen = Some(hit.clone());
                                break;
                            }
                        }
                    });
            });
            self.lookup.beside = beside;
            if close || modal.should_close() {
                self.lookup.pattern = None;
                self.msg.clear();
                self.focus = true;
                return;
            }
        }
        if let Some(hit) = chosen {
            let pattern = self.lookup.pattern.take().unwrap();
            let from = self.docs[self.i].id;
            if let Some(i) = self.docs.iter().position(|d| Some(d.id) == hit.id) {
                self.i = i
            } else if let Some(p) = hit.path {
                if let Err(e) = self.try_open(p) {
                    self.msg = e.to_string();
                    return;
                }
            } else {
                self.msg = "Source tab closed".into();
                return;
            }
            let d = &mut self.docs[self.i];
            if hit.range.end <= d.text.len()
                && d.text.is_char_boundary(hit.range.start)
                && pattern
                    .find_at(&d.text, hit.range.start)
                    .is_some_and(|m| m.range() == hit.range)
            {
                let start = if self.lookup.symbols {
                    d.text[..hit.range.end]
                        .trim_end_matches(|ch: char| ch == '_' || ch.is_alphanumeric())
                        .len()
                } else {
                    hit.range.end - self.lookup.symbol.len()
                };
                d.select(c, start, hit.range.end);
                self.jump = true;
                self.focus = true;
                self.msg.clear();
                if beside {
                    self.beside(from)
                }
            } else {
                self.msg = "File changed. Look up the symbol again.".into()
            }
            c.request_repaint()
        }
    }
}
