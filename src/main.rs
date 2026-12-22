mod commands;
mod folder;
mod help;
mod local;
mod mcp;
use eframe::egui::{
    text::{CCursor, CCursorRange, LayoutJob},
    *,
};
use regex::Regex;
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};
const BG: Color32 = Color32::from_rgb(22, 35, 48);
const FG: Color32 = Color32::from_rgb(216, 222, 233);
mod appearance;
mod closing;
mod kde;
mod syntax;
use appearance::{Appearance, Palette};
const GOLD: Color32 = Color32::from_rgb(82, 224, 198);
const MENUS: &[(&str, &[(&str, &str)])] = &[
    (
        "File",
        &[
            ("New File", "Ctrl+N"),
            ("Open File…", "Ctrl+O"),
            ("Open Folder…", ""),
            ("Save", "Ctrl+S"),
            ("Save As…", "Ctrl+Shift+S"),
            ("Set Encoding…", ""),
            ("Set Line Endings…", ""),
            ("Close File", "Ctrl+W"),
            ("Reopen Closed Tab", "Ctrl+Shift+T"),
            ("Exit", ""),
        ],
    ),
    (
        "Edit",
        &[
            ("Undo", "Ctrl+Z"),
            ("Redo", "Ctrl+Shift+Z"),
            ("Cut", "Ctrl+X"),
            ("Copy", "Ctrl+C"),
            ("Paste", "Ctrl+V"),
            ("Duplicate Line", "Ctrl+Shift+D"),
        ],
    ),
    (
        "Selection",
        &[
            ("Select All", "Ctrl+A"),
            ("Select Line", "Ctrl+L"),
            ("Add Next Occurrence", "Ctrl+D"),
            ("Skip Occurrence", "Ctrl+K, Ctrl+D"),
            ("Select All Occurrences", "Alt+F3"),
            ("Split into Lines", "Ctrl+Shift+L"),
        ],
    ),
    (
        "Find",
        &[
            ("Find…", "Ctrl+F"),
            ("Find in Files…", "Ctrl+Shift+F"),
            ("Find Next", "F3"),
            ("Replace…", "Ctrl+H"),
        ],
    ),
    (
        "View",
        &[
            ("Single Column", "Alt+Shift+1"),
            ("Two Columns", "Alt+Shift+2"),
            ("Side Bar", ""),
            ("Minimap", ""),
            ("Panel Sizes…", ""),
            ("Reset Panel Sizes", ""),
            ("Show Tabs", ""),
            ("Scroll Tabs", ""),
            ("Show Full Path", ""),
            ("Word Wrap", ""),
            ("Line Numbers", ""),
            ("Show Encoding", ""),
            ("Show Line Endings", ""),
            ("Indent Guides", ""),
            ("Solid Guides", ""),
            ("Show Selected Spaces", ""),
            ("Show Selected Tabs", ""),
            ("Underline Matching Brackets", ""),
            ("Larger Font", "Ctrl++"),
            ("Smaller Font", "Ctrl+-"),
            ("Reset Font", "Ctrl+0"),
        ],
    ),
    (
        "Goto",
        &[
            ("Goto Anything…", "Ctrl+P"),
            ("Goto Definition", "F12"),
            ("Project Symbols…", "Ctrl+Shift+R"),
            ("Definition Beside", "Ctrl+F12"),
            ("Find References", "Shift+F12"),
            ("Goto Line…", "Ctrl+G"),
            ("Next File", "Ctrl+PageDown"),
            ("Previous File", "Ctrl+PageUp"),
        ],
    ),
    (
        "Tools",
        &[
            ("Command Palette…", "Ctrl+Shift+P"),
            ("Auto Complete", "Ctrl+Space"),
            ("Sort Lines", "F9"),
        ],
    ),
    ("Project", &[("Open Folder…", ""), ("Close Folder", "")]),
    (
        "Preferences",
        &[
            ("Themes…", ""),
            ("MCP Server", ""),
            ("Indent Using Spaces", ""),
            ("Auto Indent", ""),
            ("Match Brackets", ""),
        ],
    ),
    (
        "Help",
        &[
            ("User Guide", "F1"),
            ("Keyboard Shortcuts", ""),
            ("MCP Server", ""),
            ("About Slate", ""),
        ],
    ),
];
#[derive(Default)]
struct Doc {
    extra: Vec<std::ops::Range<usize>>,
    path: Option<PathBuf>,
    text: String,
    saved: String,
    disk: Vec<u8>,
    encoding: Encoding,
    original_encoding: Encoding,
    endings: Vec<u8>,
    force_ending: Option<usize>,
    id: u64,
    a: usize,
    b: usize,
}
const CLOSE_RED: Color32 = Color32::from_rgb(218, 68, 83);
const SAVE_GREEN: Color32 = Color32::from_rgb(39, 174, 96);
const TAB_WIDTH: f32 = 180.;
const MIN_TAB_WIDTH: f32 = 48.;
const TAB_HEIGHT: f32 = 32.;
const TAB_OVERLAP: f32 = 10.;
const CONNECTOR: f32 = 2.;

// egui tracks the press target even when a short drag ends on its neighbor.
fn released_inside(response: &Response) -> bool {
    response
        .interact_pointer_pos()
        .is_none_or(|p| response.interact_rect.contains(p))
}

fn clicked_inside(response: &Response) -> bool {
    response.clicked() && released_inside(response)
}

fn tab_step(space: f32, count: usize, scroll: bool) -> f32 {
    let width = if scroll {
        TAB_WIDTH
    } else {
        ((space - TAB_OVERLAP) / count.max(1) as f32 + TAB_OVERLAP).clamp(MIN_TAB_WIDTH, TAB_WIDTH)
    };
    width - TAB_OVERLAP
}
impl Doc {
    fn title(&self, full: bool) -> String {
        if full && let Some(path) = &self.path {
            return std::path::absolute(path)
                .unwrap_or_else(|_| path.clone())
                .display()
                .to_string();
        }
        self.name()
    }
    fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or("untitled".into(), |s| s.to_string_lossy().into_owned())
    }
    fn dirty(&self) -> bool {
        self.saved != self.text
            || self.encoding != self.original_encoding
            || self
                .force_ending
                .is_some_and(|i| self.endings.iter().any(|&n| usize::from(n) != i))
    }
    fn syntax(&self) -> &'static syntect::parsing::SyntaxReference {
        syntax::detect(&self.name(), &self.text)
    }
    fn lang(&self) -> &'static str {
        match self.syntax().name.as_str() {
            "JavaScript (Babel)" => "JavaScript",
            "Bourne Again Shell (bash)" => "Shell",
            n => n,
        }
    }
    fn range(&self) -> std::ops::Range<usize> {
        self.a.min(self.b)..self.a.max(self.b)
    }
    fn line(&self) -> std::ops::Range<usize> {
        let t = &self.text;
        t[..self.b].rfind('\n').map_or(0, |i| i + 1)
            ..t[self.b..].find('\n').map_or(t.len(), |i| self.b + i + 1)
    }
    fn select(&mut self, c: &Context, a: usize, b: usize) {
        self.extra.clear();
        self.a = a;
        self.b = b;
        let id = Id::unique(self.id);
        let mut st = TextEdit::load_state(c, id).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::two(
            CCursor::new(self.text[..a].chars().count()),
            CCursor::new(self.text[..b].chars().count()),
        )));
        st.store(c, id);
    }
    fn insert(&mut self, c: &Context, s: &str, back: usize) {
        let r = self.range();
        let p = r.start + s.len() - back;
        self.text.replace_range(r, s);
        self.select(c, p, p)
    }
}
struct ClosedTab {
    doc: Doc,
    index: usize,
    at: f64,
    placeholder: Option<u64>,
}
fn remaining(at: f64, now: f64) -> f32 {
    (1.0 - ((now - at) / 0.080).clamp(0., 1.) as f32).powi(2)
}
struct Editor {
    picker: Option<folder::Picker>,
    #[cfg(test)]
    capture_menu: bool,
    #[cfg(test)]
    captured: Option<&'static str>,
    bridge: Option<mcp::Bridge>,
    clip: String,
    help: help::Help,
    closing: Option<closing::Request>,
    closed: Option<ClosedTab>,
    appearance: Appearance,
    colors: Palette,
    sizes: panes::Sizes,
    saved_sizes: panes::Sizes,
    persist_appearance: bool,
    lookup: project::Lookup,
    skip_until: f64,
    resume: Option<(u64, usize, usize, String)>,
    completion: completion::Completion,
    project: project::Project,
    panes: Option<[u64; 2]>,
    active_side: usize,
    docs: Vec<Doc>,
    i: usize,
    seq: u64,
    root: Option<PathBuf>,
    side: bool,
    map: bool,
    numbers: bool,
    show_encoding: bool,
    show_tabs: bool,
    scroll_tabs: bool,
    full_path: bool,
    show_endings: bool,
    wrap: Option<bool>,
    spaces: bool,
    indent: bool,
    pairs: bool,
    brackets: bool,
    guides: bool,
    solid_guides: bool,
    whitespace: u8,
    size: f32,
    theme_filter: String,
    panel: String,
    q: String,
    repl: String,
    case: bool,
    rx: bool,
    focus: bool,
    query_focus: bool,
    jump: bool,
    msg: String,
    shot: Option<String>,
    ticks: u32,
    maps: [minimap::Preview; 2],
    offset: Option<(u64, f32)>,
    tab: usize,
}
fn err(e: impl ToString) {
    MessageDialog::new()
        .set_title("Slate")
        .set_description(e.to_string())
        .show();
}
impl Editor {
    fn new(shot: Option<String>) -> Self {
        Self {
            #[cfg(test)]
            capture_menu: false,
            #[cfg(test)]
            captured: None,
            picker: None,
            bridge: None,
            clip: String::new(),
            help: Default::default(),
            closing: None,
            panes: None,
            appearance: Appearance::default(),
            colors: Appearance::default().resolve(true),
            sizes: panes::Sizes::default(),
            saved_sizes: panes::Sizes::default(),
            persist_appearance: false,
            lookup: Default::default(),
            skip_until: 0.,
            resume: None,
            completion: Default::default(),
            project: Default::default(),
            active_side: 0,
            docs: vec![Doc::default()],
            i: 0,
            seq: 0,
            root: None,
            side: false,
            map: true,
            numbers: true,
            show_encoding: false,
            show_tabs: true,
            scroll_tabs: true,
            full_path: true,
            show_endings: false,
            wrap: None,
            spaces: false,
            indent: true,
            pairs: true,
            brackets: true,
            guides: true,
            solid_guides: false,
            whitespace: 3,
            size: 10. * 96. / 72.,
            theme_filter: String::new(),
            panel: String::new(),
            q: String::new(),
            repl: String::new(),
            case: false,
            rx: false,
            focus: true,
            query_focus: false,
            jump: false,
            closed: None,
            msg: String::new(),
            shot,
            ticks: 0,
            maps: Default::default(),
            offset: None,
            tab: 4,
        }
    }
    fn beside(&mut self, from: u64) {
        let to = self.docs[self.i].id;
        if to != from && self.docs.iter().any(|d| d.id == from) {
            self.panes = Some([from, to]);
            self.active_side = 1;
            self.focus = true;
        }
    }
    fn push(&mut self, mut d: Doc) {
        self.seq += 1;
        d.id = self.seq;
        self.i = self.docs.len();
        self.docs.push(d);
        self.focus = true
    }
    fn open(&mut self, p: PathBuf) {
        if let Err(e) = self.try_open(p) {
            err(e);
        }
    }
    fn try_open(&mut self, p: PathBuf) -> std::io::Result<()> {
        if p.is_dir() {
            self.root = Some(p);
            self.side = true;
            return Ok(());
        }
        if let Some(i) = self.docs.iter().position(|d| {
            d.path
                .as_ref()
                .is_some_and(|existing| storage::same_file(existing, &p))
        }) {
            self.i = i;
            self.focus = true;
            return Ok(());
        }
        match storage::read_file(&p)
            .and_then(|raw| formats::decode(&raw).map(|(enc, t)| (raw, enc, t)))
        {
            Ok((raw, enc, t)) => {
                let (text, endings) = formats::normalize(&t);
                if self.docs.len() == 1
                    && self.docs[0].path.is_none()
                    && self.docs[0].text.is_empty()
                {
                    self.docs.clear()
                }
                self.push(Doc {
                    path: Some(p),
                    saved: text.clone(),
                    text,
                    disk: raw,
                    encoding: enc,
                    original_encoding: enc,
                    endings,
                    ..Default::default()
                })
            }

            Err(e) => return Err(e),
        }
        Ok(())
    }
    fn save(&mut self, as_new: bool) -> bool {
        let d = &mut self.docs[self.i];
        let Some(p) = d
            .path
            .clone()
            .filter(|_| !as_new)
            .or_else(|| FileDialog::new().set_file_name(d.name()).save_file())
        else {
            return false;
        };
        match self.write_tab(p, true, false) {
            Ok(()) => true,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::Interrupted {
                    err(e);
                }
                false
            }
        }
    }
    fn write_tab(&mut self, p: PathBuf, interactive: bool, overwrite: bool) -> std::io::Result<()> {
        if self.docs.iter().enumerate().any(|(i, other)| {
            i != self.i
                && other
                    .path
                    .as_ref()
                    .is_some_and(|path| storage::same_file(path, &p))
        }) {
            return Err(std::io::Error::other(
                "This file is already open in another tab. Choose a different name.",
            ));
        }
        let d = &mut self.docs[self.i];
        let current = match storage::read_file(&p) {
            Ok(data) => Some(data),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let same = d
            .path
            .as_ref()
            .is_some_and(|path| storage::same_file(path, &p));
        if same && current.as_deref() != Some(d.disk.as_slice()) {
            if !interactive {
                return Err(std::io::Error::other(
                    "File changed on disk. Review it or save a separate copy.",
                ));
            }
            if MessageDialog::new()
                .set_description("File changed or was removed on disk. Save your version anyway?")
                .set_buttons(MessageButtons::YesNo)
                .show()
                != MessageDialogResult::Yes
            {
                return Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
            }
        }
        if !same && current.is_some() && !interactive && !overwrite {
            return Err(std::io::Error::other(
                "Destination exists. Review it before setting overwrite=true.",
            ));
        }
        let encoded = formats::restore(&d.text, &d.endings, d.force_ending);
        let output = d.encoding.bytes(&encoded)?;
        storage::save(&p, &output, current.as_deref())?;
        d.disk = output;
        d.original_encoding = d.encoding;
        d.endings = formats::normalize(&encoded).1;
        d.path = Some(p);
        d.saved = d.text.clone();
        self.msg = "Saved".into();
        Ok(())
    }
    fn close_tab(&mut self, c: &Context, index: usize) {
        if self.docs[index].dirty() {
            self.prompt_close(c, closing::Request::Tab(index));
        } else {
            self.remove_tab(c, index);
        }
    }
    fn remove_tab(&mut self, c: &Context, index: usize) {
        let active = self.docs[self.i].id;
        let doc = self.docs.remove(index);
        let partner = self
            .panes
            .filter(|ids| ids.contains(&doc.id))
            .map(|ids| ids[usize::from(ids[0] == doc.id)]);
        if partner.is_some() {
            self.panes = None;
            self.active_side = 0
        }
        let placeholder = if self.docs.is_empty() {
            self.push(Doc::default());
            Some(self.docs[0].id)
        } else {
            None
        };
        self.i = self
            .docs
            .iter()
            .position(|d| {
                d.id == if active == doc.id {
                    partner.unwrap_or(active)
                } else {
                    active
                }
            })
            .unwrap_or_else(|| index.min(self.docs.len() - 1));
        self.msg = format!("Closed {}", doc.name().chars().take(32).collect::<String>());
        self.closed = Some(ClosedTab {
            doc,
            index,
            at: c.input(|i| i.time),
            placeholder,
        });
        self.completion.clear();
        self.focus = true;
        c.request_repaint();
    }
    fn reopen(&mut self) {
        let Some(old) = self.closed.take() else {
            return;
        };
        if let Some(path) = &old.doc.path
            && let Some(i) = self
                .docs
                .iter()
                .position(|d| d.path.as_ref().is_some_and(|p| storage::same_file(p, path)))
        {
            self.i = i;
        } else {
            self.docs.retain(|d| {
                Some(d.id) != old.placeholder || d.path.is_some() || !d.text.is_empty() || d.dirty()
            });
            self.i = old.index.min(self.docs.len());
            self.docs.insert(self.i, old.doc);
        }
        self.msg = "Tab restored".into();
        self.focus = true;
    }
    fn pattern(&self) -> Option<Regex> {
        if self.q.is_empty() {
            return None;
        }
        regex::RegexBuilder::new(&if self.rx {
            self.q.clone()
        } else {
            regex::escape(&self.q)
        })
        .case_insensitive(!self.case)
        .build()
        .ok()
    }
    fn action(&mut self, c: &Context, s: &str) {
        self.msg.clear();
        if matches!(
            s,
            "Goto Definition" | "Definition Beside" | "Find References"
        ) {
            let word = self.completion.words.get(self.completion.index).cloned();
            if let Some(w) = &word {
                let d = &self.docs[self.i];
                self.resume = Some((d.id, d.b, self.completion.index, w.clone()));
            }
            self.completion.clear();
            return self.lookup(
                c,
                s == "Find References",
                s == "Definition Beside" || word.is_some(),
                word,
            );
        }
        self.completion.clear();
        if s == "Find in Files…" {
            self.project.stop();
            self.project = Default::default();
        }
        self.focus = true;
        let re = self.pattern();
        let d = &mut self.docs[self.i];
        match s {
            "Add Next Occurrence" | "Select All Occurrences" => {
                d.occurrences(c, s == "Select All Occurrences");
                self.jump = true
            }
            "Skip Occurrence" => {
                let n = d.extra.len();
                d.occurrences(c, false);
                if d.extra.len() > n {
                    d.extra.pop();
                }
                self.jump = true;
            }
            "Project Symbols…" => self.symbols(c),
            "Split into Lines" => d.split_lines(c),
            "Single Column" => {
                self.panes = None;
                self.active_side = 0
            }
            "Two Columns" => self.split(),
            "Themes…" | "Panel Sizes…" => {
                self.theme_filter.clear();
                self.panel = s.into();
                self.focus = false
            }
            "Show Encoding" => self.show_encoding = !self.show_encoding,
            "Show Tabs" => self.show_tabs = !self.show_tabs,
            "Scroll Tabs" => self.scroll_tabs = !self.scroll_tabs,
            "Show Full Path" => self.full_path = !self.full_path,
            "Previous File" => {
                self.i = if self.i == 0 {
                    self.docs.len() - 1
                } else {
                    self.i - 1
                }
            }
            "Show Line Endings" => self.show_endings = !self.show_endings,
            "Set Encoding…" | "Set Line Endings…" => {
                self.panel = s.into();
                self.focus = false
            }
            "New File" => self.push(Doc::default()),
            "Open File…" => {
                if let Some(ps) = FileDialog::new().pick_files() {
                    for p in ps {
                        self.open(p)
                    }
                }
            }
            "Open Folder…" => self.browse(c, false),
            "Close Folder" => {
                self.root = None;
                self.side = false
            }
            "Save" | "Save As…" => {
                self.save(s != "Save");
            }
            "Close File" => self.close_tab(c, self.i),
            "Reopen Closed Tab" => self.reopen(),
            "Exit" => self.exit_from(c, 0),
            "Next File" => self.i = (self.i + 1) % self.docs.len(),
            "Minimap" => self.map = !self.map,
            "Reset Panel Sizes" => self.sizes = panes::Sizes::default(),
            "Line Numbers" => self.numbers = !self.numbers,
            "Side Bar" => self.side = !self.side,
            "Word Wrap" => self.wrap = Some(!self.wrap.unwrap_or_else(|| rules::wraps(d.lang()))),
            "Auto Indent" => self.indent = !self.indent,
            "Solid Guides" => self.solid_guides = !self.solid_guides,
            "Show Selected Spaces" => self.whitespace ^= 2,
            "Show Selected Tabs" => self.whitespace ^= 1,
            "Indent Guides" => self.guides = !self.guides,
            "Underline Matching Brackets" => self.brackets = !self.brackets,
            "Match Brackets" => self.pairs = !self.pairs,
            "Indent Using Spaces" => self.spaces = !self.spaces,
            "Larger Font" => self.size = (self.size + 1.).min(60.),
            "Smaller Font" => self.size = (self.size - 1.).max(8.),
            "Reset Font" => self.size = 10. * 96. / 72.,
            "Select All" => d.select(c, 0, d.text.len()),
            "Select Line" => {
                let r = d.line();
                d.select(c, r.start, r.end)
            }
            "Duplicate Line" => {
                let r = d.line();
                let mut t = d.text[r.clone()].to_string();
                if !t.ends_with('\n') {
                    t.insert(0, '\n')
                }
                d.text.insert_str(r.end, &t);
                d.select(c, r.end + t.len(), r.end + t.len())
            }
            "Sort Lines" => {
                let mut lines = d.text.lines().collect::<Vec<_>>();
                lines.sort();
                d.text = lines.join("\n") + if d.text.ends_with('\n') { "\n" } else { "" };
                d.select(c, 0, 0)
            }
            "Undo" | "Redo" => c.input_mut(|i| {
                i.events.push(Event::Key {
                    key: Key::Z,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers {
                        shift: s == "Redo",
                        ..Modifiers::COMMAND
                    },
                })
            }),
            "Copy" => c.input_mut(|i| i.events.push(Event::Copy)),
            "Cut" => c.input_mut(|i| i.events.push(Event::Cut)),
            "Paste" => c.send_viewport_cmd(ViewportCommand::RequestPaste),
            "Auto Complete" => self.completion.suggest(c, d, true),
            "Find in Files…" | "Find…" | "Replace…" | "Goto Line…" | "Goto Anything…"
            | "Command Palette…" => {
                if s.starts_with("Find") || s.starts_with("Replace") {
                    if d.a != d.b {
                        self.q = d.text[d.range()].into()
                    }
                } else {
                    self.q.clear()
                }
                self.panel = s.into();
                self.query_focus = true;
                self.focus = false
            }
            "Go" => {
                if let Ok(n) = self.q.parse::<usize>() {
                    let pos = if n <= 1 {
                        0
                    } else {
                        d.text
                            .match_indices('\n')
                            .nth(n - 2)
                            .map_or(d.text.len(), |(i, _)| i + 1)
                    };
                    d.select(c, pos, pos);
                    self.jump = true;
                    self.panel.clear()
                }
            }
            "Find Next" | "Previous" | "Replace" | "Replace All" => {
                if let Some(re) = re {
                    if s == "Replace All" {
                        let count = re.find_iter(&d.text).count();
                        d.text = if self.rx {
                            re.replace_all(&d.text, self.repl.as_str())
                        } else {
                            re.replace_all(&d.text, regex::NoExpand(&self.repl))
                        }
                        .into_owned();
                        d.select(c, 0, 0);
                        self.msg = format!("{count} replaced")
                    } else {
                        if s == "Replace"
                            && d.a != d.b
                            && let Some(captures) = re.captures_at(&d.text, d.range().start)
                            && captures.get(0).is_some_and(|m| m.range() == d.range())
                        {
                            let t = if self.rx {
                                let mut replacement = String::new();
                                captures.expand(&self.repl, &mut replacement);
                                replacement
                            } else {
                                self.repl.clone()
                            };
                            d.insert(c, &t, 0)
                        }
                        let m = if s == "Previous" {
                            re.find_iter(&d.text)
                                .filter(|m| m.end() <= d.range().start)
                                .last()
                                .or_else(|| re.find_iter(&d.text).last())
                        } else {
                            re.find_at(&d.text, d.range().end)
                                .or_else(|| re.find(&d.text))
                        };
                        if let Some(m) = m {
                            let r = m.range();
                            d.select(c, r.start, r.end);
                            self.jump = true
                        } else {
                            self.msg = "No matches".into()
                        }
                    }
                } else {
                    self.msg = "Enter a valid search".into()
                }
            }
            page if help::PAGES.contains(&page) => {
                self.help.open(page);
                self.focus = false;
            }
            _ => {}
        }
    }
}
fn file_row(ui: &mut Ui, selected: bool, name: &str) -> bool {
    clicked_inside(
        &ui.add(
            Button::selectable(selected, (name, Atom::grow()))
                .min_size(vec2(ui.available_width(), 28.))
                .truncate(),
        )
        .on_hover_text(name),
    )
}
fn tree(ui: &mut Ui, p: &Path, open: &mut Option<PathBuf>) {
    let mut list = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect::<Vec<_>>();
    list.sort_by_key(|p| (!p.is_dir(), p.clone()));
    for f in list {
        let label = f.file_name().unwrap().to_string_lossy();
        if f.is_dir() && !f.is_symlink() {
            ui.collapsing(label.as_ref(), |ui| tree(ui, &f, open));
        } else if file_row(ui, false, label.as_ref()) {
            *open = Some(f)
        }
    }
}
fn layout(
    ui: &Ui,
    t: &str,
    w: f32,
    size: f32,
    code: &'static syntect::parsing::SyntaxReference,
    colors: Palette,
) -> std::sync::Arc<Galley> {
    let mut job = LayoutJob::default();
    job.wrap.max_width = w;
    let mut add = |s: &str, color| {
        job.append(
            s,
            0.,
            TextFormat {
                font_id: FontId::monospace(size),
                color,
                ..Default::default()
            },
        )
    };
    syntax::paint(code, t, colors, &mut add);
    ui.ctx().fonts_mut(|f| f.layout_job(job))
}
impl Editor {
    fn keys(&mut self, c: &Context) {
        if c.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            self.skip_until = c.input(|i| i.time) + 2.;
            self.msg = "Ctrl+D to skip this occurrence".into();
            return;
        }
        if self.skip_until > 0.
            && c.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, Event::Key {key, pressed: true, .. } if !matches!(key,Key::ControlLeft|Key::ControlRight)))
            })
        {
            let until = std::mem::take(&mut self.skip_until);
            self.msg.clear();
            if c.input_mut(|i| i.time <= until && i.consume_key(Modifiers::COMMAND, Key::D)) {
                return self.action(c, "Skip Occurrence");
            }
        }
        for (mods, label) in [
            (Modifiers::SHIFT, "Find References"),
            (Modifiers::COMMAND, "Definition Beside"),
            (Modifiers::NONE, "Goto Definition"),
        ] {
            if c.input_mut(|i| i.consume_key(mods, Key::F12)) {
                return self.action(c, label);
            }
        }
        if self.completion.keys(c, &mut self.docs[self.i]) {
            return;
        }
        let mut cmd = None;
        c.input_mut(|i| {
            for (k, shift, s) in [
                (Key::P, true, "Command Palette…"),
                (Key::R, true, "Project Symbols…"),
                (Key::S, true, "Save As…"),
                (Key::D, true, "Duplicate Line"),
                (Key::D, false, "Add Next Occurrence"),
                (Key::L, true, "Split into Lines"),
                (Key::P, false, "Goto Anything…"),
                (Key::N, false, "New File"),
                (Key::O, false, "Open File…"),
                (Key::S, false, "Save"),
                (Key::W, false, "Close File"),
                (Key::T, true, "Reopen Closed Tab"),
                (Key::Space, false, "Auto Complete"),
                (Key::F, true, "Find in Files…"),
                (Key::F, false, "Find…"),
                (Key::H, false, "Replace…"),
                (Key::G, false, "Goto Line…"),
                (Key::L, false, "Select Line"),
                (Key::Tab, false, "Next File"),
                (Key::PageDown, false, "Next File"),
                (Key::PageUp, false, "Previous File"),
                (Key::Plus, false, "Larger Font"),
                (Key::Equals, false, "Larger Font"),
                (Key::Minus, false, "Smaller Font"),
                (Key::Num0, false, "Reset Font"),
            ] {
                if i.consume_key(
                    Modifiers {
                        shift,
                        ..Modifiers::COMMAND
                    },
                    k,
                ) {
                    cmd = Some(s);
                    break;
                }
            }
            if i.consume_key(Modifiers::ALT, Key::Slash) {
                cmd = Some("Auto Complete")
            }
            // egui-winit emits a Key followed immediately by its printable Text.
            // Shift can change the logical key (e.g. 1 becomes !), so prefer
            // the physical number row and consume only the paired character.
            let mut paired_text = false;
            i.events.retain(|event| {
                if std::mem::take(&mut paired_text)
                    && matches!(event, Event::Text(text) if text.chars().count() == 1)
                {
                    return false;
                }
                if let Event::Key {
                    key,
                    physical_key,
                    modifiers,
                    pressed: true,
                    ..
                } = event
                    && *modifiers == Modifiers::ALT | Modifiers::SHIFT
                {
                    let action = match physical_key.unwrap_or(*key) {
                        Key::Num1 | Key::Exclamationmark => "Single Column",
                        Key::Num2 => "Two Columns",
                        _ => return true,
                    };
                    cmd = Some(action);
                    paired_text = true;
                    return false;
                }
                true
            });
            if i.consume_key(Modifiers::ALT, Key::F3) {
                cmd = Some("Select All Occurrences")
            } else if i.consume_key(Modifiers::NONE, Key::F3) {
                cmd = Some("Find Next")
            }
            if i.consume_key(Modifiers::NONE, Key::F9) {
                cmd = Some("Sort Lines")
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                self.project.stop();
                self.docs[self.i].extra.clear();
                self.panel.clear();
                self.focus = true
            }
        });
        if let Some(s) = cmd {
            self.action(c, s);
            return;
        }
        let d = &mut self.docs[self.i];
        if !c.memory(|m| m.has_focus(Id::unique(d.id))) {
            return;
        }
        if !d.extra.is_empty()
            && d.multi_keys(
                c,
                &if self.spaces {
                    " ".repeat(self.tab)
                } else {
                    "\t".into()
                },
            )
        {
            self.jump = true;
            return;
        }
        if self.indent && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            let prefix = &d.text[d.line().start..d.b];
            let mut t = format!("\n{}", &prefix[..prefix.len() - prefix.trim_start().len()]);
            if prefix.trim_end().ends_with(['{', '[', '(', ':']) {
                t += &if self.spaces {
                    " ".repeat(self.tab.clamp(1, 1024))
                } else {
                    "\t".into()
                }
            }
            d.insert(c, &t, 0)
        }
        if self.spaces && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
            let prefix = &d.text[..d.range().start]
                .rsplit('\n')
                .next()
                .unwrap_or_default();
            let col = rules::visual_column(prefix, self.tab);
            d.insert(c, &" ".repeat(rules::tab_advance(col, self.tab)), 0)
        }
        if self.pairs
            && c.input(|i| {
                i.events
                    .iter()
                    .filter(|e| matches!(e, Event::Text(_)))
                    .count()
                    == 1
            })
        {
            let mut pair = None;
            c.input_mut(|i| {
                i.events.retain(|e| {
                    if let Event::Text(t) = e
                        && t.len() == 1
                        && "()[]{}\"'".contains(t)
                    {
                        pair = Some(t.clone());
                        return false;
                    }
                    true
                })
            });
            if let Some(t) = pair {
                if d.a == d.b && d.text[d.b..].starts_with(&t) && ")]}\"'".contains(&t) {
                    d.select(c, d.b + 1, d.b + 1)
                } else if let Some(i) = "([{\"'".find(&t) {
                    let text = format!("{}{}{}", t, &d.text[d.range()], &")]}\"'"[i..i + 1]);
                    d.insert(c, &text, 1)
                } else {
                    d.insert(c, &t, 0)
                }
            }
        }
    }
    fn search(&mut self, ui: &mut Ui) {
        if self.panel == "Panel Sizes…" {
            if self.sizes.panel(ui) {
                self.panel.clear();
                self.focus = true;
            }
            return;
        }
        if self.panel == "Themes…" {
            return self.appearance_panel(ui);
        }
        if matches!(self.panel.as_str(), "Set Encoding…" | "Set Line Endings…") {
            let d = &mut self.docs[self.i];
            let mut close = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("On save");
                if self.panel == "Set Encoding…" {
                    for enc in [
                        Encoding::Utf8,
                        Encoding::Bom,
                        Encoding::Le,
                        Encoding::Be,
                        Encoding::Western,
                    ] {
                        if ui
                            .selectable_label(enc == d.encoding, enc.label())
                            .clicked()
                        {
                            d.encoding = enc;
                            close = true
                        }
                    }
                } else {
                    if ui
                        .selectable_label(d.force_ending.is_none(), "Preserve")
                        .clicked()
                    {
                        d.force_ending = None;
                        close = true
                    }
                    for (i, label) in formats::NAMES.iter().enumerate() {
                        if ui
                            .selectable_label(d.force_ending == Some(i), *label)
                            .clicked()
                        {
                            d.force_ending = Some(i);
                            close = true
                        }
                    }
                }
                close |= ui.button("×").clicked();
            });
            if close {
                self.panel.clear();
                self.focus = true
            }
            return;
        }
        if self.panel == "Find in Files…" {
            return self.project_panel(ui);
        }
        let mut action = String::new();
        let mut file = None;
        let go = self.panel == "Goto Line…";
        let find = matches!(self.panel.as_str(), "Find…" | "Replace…");
        let beside = self.panel == "Goto Anything…"
            && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        let mut enter = beside;
        ui.horizontal(|ui| {
            ui.label(self.panel.trim_end_matches('…'));
            let r = ui
                .add(TextEdit::singleline(&mut self.q).desired_width(ui.available_width() * 0.48));
            if self.query_focus {
                r.request_focus();
                self.query_focus = false
            }
            enter |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if find {
                ui.toggle_value(&mut self.case, "Aa");
                ui.toggle_value(&mut self.rx, ".*");
                if ui.button("Previous").clicked() {
                    action = "Previous".into()
                }
                if ui.button("Find").clicked() || enter {
                    action = "Find Next".into()
                }
            }
            if go && (ui.button("Go").clicked() || enter) {
                action = "Go".into()
            }
            if ui.button("×").clicked() {
                self.panel.clear();
                self.focus = true
            }
        });
        if self.panel == "Replace…" {
            ui.horizontal(|ui| {
                ui.label("Replace");
                ui.text_edit_singleline(&mut self.repl);
                for s in ["Replace", "Replace All"] {
                    if ui.button(s).clicked() {
                        action = s.into()
                    }
                }
            });
        }
        if !find && !go && !self.panel.is_empty() {
            let q = self.q.to_lowercase();
            ScrollArea::vertical()
                .min_scrolled_height(0.)
                .show(ui, |ui| {
                    if self.panel == "Goto Anything…" {
                        let mut paths = self
                            .docs
                            .iter()
                            .filter_map(|d| d.path.clone())
                            .collect::<Vec<_>>();
                        if let Some(root) = &self.root {
                            let mut todo = vec![root.clone()];
                            let mut n = 0;
                            while let Some(p) = todo.pop() {
                                n += 1;
                                if n > 500 || paths.len() > 10000 {
                                    break;
                                }
                                for e in fs::read_dir(p).into_iter().flatten().flatten() {
                                    let f = e.path();
                                    if f.is_dir() {
                                        if !f.is_symlink()
                                            && !matches!(
                                                e.file_name().to_str(),
                                                Some("target" | ".git" | "node_modules")
                                            )
                                        {
                                            todo.push(f)
                                        }
                                    } else {
                                        paths.push(f)
                                    }
                                }
                            }
                        }
                        paths.sort();
                        paths.dedup();
                        for p in paths {
                            let name = p.to_string_lossy();
                            if name.to_lowercase().contains(&q)
                                && (ui.selectable_label(false, name.as_ref()).clicked() || enter)
                            {
                                file = Some(p);
                                break;
                            }
                        }
                    } else {
                        for (group, entries) in MENUS {
                            for &(s, key) in *entries {
                                let name = format!("{group}    /    {s}      {key}");
                                if name.to_lowercase().contains(&q)
                                    && (ui.selectable_label(false, name).clicked() || enter)
                                {
                                    action = s.into();
                                    enter = false
                                }
                            }
                        }
                    }
                });
            if file.is_some() || !action.is_empty() {
                self.panel.clear()
            }
        }
        if let Some(p) = file {
            let from = self.docs[self.i].id;
            self.open(p);
            if beside || ui.input(|i| i.modifiers.command) {
                self.beside(from)
            }
        }
        if !action.is_empty() {
            self.action(ui.ctx(), &action)
        }
    }
    fn edit(&mut self, ui: &mut Ui, index: usize) {
        let colors = self.colors;
        let active = self.i == index;
        let d = &mut self.docs[index];
        let size = self.size;
        let code = d.syntax();
        let wrap = self.wrap.unwrap_or_else(|| rules::wraps(d.lang()));
        let full = ui.available_rect_before_wrap();
        let gutter = if self.numbers {
            (d.text.lines().count().to_string().len() as f32 * size * 0.65 + 28.).max(52.)
        } else {
            8.
        };
        let map = if self.map && full.width() > 460. {
            let max = full.width() - 240.;
            let width = self.sizes.minimap.clamp(32., max);
            let handle = panes::divider(
                ui,
                Id::unique(("minimap-divider", d.id)),
                full,
                full.right() - width,
                "minimap",
            );
            if handle.double_clicked() {
                self.sizes.minimap = panes::Sizes::default().minimap;
            } else if (handle.dragged() || handle.drag_stopped())
                && let Some(pos) = handle.interact_pointer_pos()
            {
                self.sizes.minimap = (full.right() - pos.x).clamp(32., max);
            }
            width
        } else {
            0.
        };
        let rect = Rect::from_min_max(
            full.min + vec2(gutter, rules::MARGIN),
            full.max - vec2(map + rules::MARGIN + if map > 0. { 5. } else { 0. }, 0.),
        );
        let mut area = ScrollArea::new([!wrap, true])
            .id_salt(d.id)
            .auto_shrink([false, false]);
        if active
            && let Some((id, y)) = self.offset.take()
            && id == d.id
        {
            area = area.vertical_scroll_offset(y)
        }
        let out = ui
            .scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                area.show(ui, |ui| {
                    let mut lay = |u: &Ui, t: &dyn TextBuffer, w: f32| {
                        layout(
                            u,
                            t.as_str(),
                            if wrap { w } else { f32::INFINITY },
                            size,
                            code,
                            colors,
                        )
                    };
                    let id = Id::unique(d.id);
                    let focus = active && self.focus && ui.is_enabled();
                    if focus {
                        ui.memory_mut(|m| m.request_focus(id));
                        self.focus = false
                    }
                    let row = ui
                        .ctx()
                        .fonts_mut(|f| f.row_height(&FontId::monospace(size)));
                    ui.visuals_mut().selection.bg_fill = colors.selection;
                    ui.visuals_mut().text_cursor.blink = false;
                    ui.visuals_mut().text_cursor.stroke = Stroke::new(1., colors.caret);
                    let res = TextEdit::multiline(&mut d.text)
                        .code_editor()
                        .font(FontId::monospace(size))
                        .frame(Frame::NONE)
                        .id(id)
                        .desired_width(rect.width() - 12.)
                        .min_size(vec2(rect.width() - 12., rect.height().max(row)))
                        .desired_rows(1)
                        .layouter(&mut lay)
                        .cursor_at_end(false)
                        .show(ui);
                    // Registering the text field can surrender focus on a tab/sidebar click.
                    if focus && !res.response.has_focus() {
                        res.response.request_focus();
                    }
                    if let Some(r) = res.cursor_range.or_else(|| res.state.cursor.char_range()) {
                        let byte = |i: usize| {
                            d.text
                                .char_indices()
                                .nth(i)
                                .map_or(d.text.len(), |(n, _)| n)
                        };
                        if !d.extra.is_empty()
                            && (res.response.changed()
                                || res.response.clicked()
                                || d.a != byte(r.secondary.index.0)
                                || d.b != byte(r.primary.index.0))
                        {
                            d.extra.clear()
                        }
                        d.a = byte(r.secondary.index.0);
                        d.b = byte(r.primary.index.0);
                        if active && self.jump {
                            ui.scroll_to_rect(
                                res.galley
                                    .pos_from_cursor(r.primary)
                                    .translate(res.galley_pos.to_vec2()),
                                Some(Align::Center),
                            );
                            self.jump = false
                        }
                    }
                    // Count blank space already inside the clickable editor toward scroll room.
                    let padding = (res.response.rect.height() - res.galley.size().y).max(0.);
                    let space = rules::scroll_room(rect.height(), row, 1.) - padding;
                    ui.add_space((space - ui.spacing().item_spacing.y).max(0.));
                    if res.response.changed() {
                        self.msg.clear()
                    }
                    res
                })
            })
            .inner;

        let res = &out.inner;
        if active {
            if res.response.has_focus()
                && let Some(r) = res.cursor_range
            {
                let cursor = res
                    .galley
                    .pos_from_cursor(r.primary)
                    .translate(res.galley_pos.to_vec2());
                let [top, bottom, extra] = rules::caret(4, 4, 1, false);
                ui.painter_at(rect.expand2(vec2(1., rules::MARGIN)).intersect(full))
                    .vline(
                        cursor.left(),
                        cursor.top() - top..=cursor.bottom() + bottom,
                        Stroke::new(1. + extra, colors.caret),
                    );
            }
            self.completion.draw(ui, d, res)
        }
        d.paint_extra(
            &ui.painter_at(rect),
            &res.galley,
            res.galley_pos,
            colors.caret,
        );
        if active && res.response.clicked() && ui.input(|i| i.modifiers.command) {
            self.completion.clear();
            self.lookup(ui.ctx(), false, true, None)
        }
        self.indicators(ui, index, res, rect, full);
        if map > 0. {
            let mr = Rect::from_min_max(pos2(full.right() - map + 5., full.top()), full.max);
            let slot = usize::from(self.panes.is_some_and(|ids| ids[1] == self.docs[index].id));
            let id = self.docs[index].id;
            if let Some(y) = self.maps[slot].show(ui, mr, id, &out, colors) {
                self.offset = Some((id, y));
            }
        }
    }
}
impl eframe::App for Editor {
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.guard_native_close(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if let Some(job) = self.help.local.poll(ui.ctx()) {
            job.run(|tool, args| commands::dispatch(self, ui.ctx(), tool, args));
        }
        if let Some(bridge) = self.bridge.take() {
            bridge.poll(|tool, args| commands::dispatch(self, ui.ctx(), tool, args));
            self.bridge = Some(bridge);
        }
        self.draw(ui);
        self.folder_window(ui.ctx());
    }
}
impl Editor {
    fn draw(&mut self, ui: &mut Ui) {
        kde::apply(ui.ctx(), self.appearance);
        self.colors = self.appearance.palette();
        ui.reset_style();
        let c = ui.ctx().clone();
        if self.closing.is_some() {
            let answer = self.save_prompt(&c);
            // Keep rendering the document, but only the modal may receive input.
            c.input_mut(|i| i.events.clear());
            ui.disable();
            self.draw_editor(ui);
            if let Some(answer) = answer {
                self.answer_close(&c, answer, |editor| editor.save(false));
            }
            return;
        }
        if c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1)) {
            Popup::close_all(&c);
            self.help.open("User Guide");
        }
        if !self.help.page.is_empty() {
            self.help.show(&c);
            c.input_mut(|i| i.events.clear());
            ui.disable();
            self.draw_editor(ui);
            self.focus = self.help.page.is_empty();
            return;
        }
        for p in c.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_owned())
                .collect::<Vec<_>>()
        }) {
            self.open(p)
        }
        if self.lookup.pattern.is_some() {
            self.lookup_ui(&c);
            if self.lookup.pattern.is_some() {
                ui.disable();
            }
            self.draw_editor(ui);
            return;
        }
        if Popup::is_any_open(&c) && c.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            Popup::close_all(&c);
        } else {
            self.keys(&c);
        }
        if let Some((id, pos, index, word)) = &self.resume
            && *id == self.docs[self.i].id
            && self.lookup.pattern.is_none()
        {
            let d = &self.docs[self.i];
            if *pos == d.b && d.a == d.b {
                self.completion.suggest(&c, d, true);
                if self.completion.words.get(*index) == Some(word) {
                    self.completion.index = *index;
                    self.focus = true;
                }
            }
            self.resume = None;
        }
        self.draw_editor(ui);
        if std::mem::take(&mut self.completion.definition) {
            self.action(&c, "Definition Beside");
        }
        self.lookup_ui(&c);
    }
    fn draw_editor(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        let current = &self.docs[self.i];
        c.send_viewport_cmd(ViewportCommand::Title(format!(
            "Slate — {}{}",
            current.title(self.full_path),
            if current.dirty() { " •" } else { "" }
        )));
        let mut action = None;
        Panel::top("menu")
            .exact_size(32.)
            .frame(
                Frame::NONE
                    .fill(self.colors.bar)
                    .inner_margin(Margin::symmetric(0, 2)),
            )
            .show(ui, |ui| {
                containers::menu::MenuBar::new().ui(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    ui.spacing_mut().interact_size.y = 28.;
                    let font = TextStyle::Button.resolve(ui.style());
                    let labels: f32 = MENUS
                        .iter()
                        .map(|(name, _)| {
                            ui.painter()
                                .layout_no_wrap(name.to_string(), font.clone(), Color32::WHITE)
                                .size()
                                .x
                                .ceil()
                        })
                        .sum();
                    let padding =
                        ((ui.available_width() - labels) / (2. * MENUS.len() as f32)).floor();
                    ui.spacing_mut().button_padding.x = padding.clamp(4., 8.);
                    let count = if padding < 4. { 4 } else { MENUS.len() };
                    let mut menu = |ui: &mut Ui, index: usize| {
                        let (name, items) = MENUS[index];
                        ui.menu_button(name, |ui| {
                            let width = (font.size * 19.).clamp(250., 360.);
                            ui.set_width(width);
                            let max_height = (ui.ctx().content_rect().height() - 52.).max(80.);
                            ui.set_height((items.len() as f32 * 28.).min(max_height));
                            ui.spacing_mut().item_spacing.y = 0.;
                            ScrollArea::vertical()
                                .max_height(max_height)
                                .scroll_bar_visibility(
                                    scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                                )
                                .show(ui, |ui| {
                                    for &(s, key) in items {
                                        let button = Button::new(s)
                                            .shortcut_text(key)
                                            .min_size(vec2(width, 28.));
                                        if clicked_inside(&ui.add(button)) {
                                            ui.close();
                                            action = Some(s)
                                        }
                                    }
                                });
                        });
                    };
                    for i in 0..count {
                        menu(ui, i);
                    }
                    if count < MENUS.len() {
                        ui.menu_button("More", |ui| {
                            for i in count..MENUS.len() {
                                menu(ui, i);
                            }
                        });
                    }
                });
            });
        if let Some(s) = action {
            #[cfg(test)]
            if self.capture_menu {
                self.captured = Some(s);
                return;
            }
            self.action(&c, s)
        }
        let mut undo = false;
        Panel::bottom("status")
            .exact_size(30.)
            .frame(
                Frame::NONE
                    .fill(self.colors.bar)
                    .inner_margin(Margin::symmetric(11, 2)),
            )
            .show(ui, |ui| {
                let d = &self.docs[self.i];
                let left = &d.text[..d.b];
                let line = left.matches('\n').count() + 1;
                let col = rules::visual_column(left.rsplit('\n').next().unwrap(), self.tab) + 1;
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(if !d.extra.is_empty() {
                            format!("{} selections", d.extra.len() + 1)
                        } else if d.a == d.b {
                            format!("Line {line}, Column {col}")
                        } else {
                            format!("{} characters selected", d.text[d.range()].chars().count())
                        })
                        .size(12.),
                    );
                    if self.help.local.running() && ui.button("MCP on").clicked() {
                        self.help.open("MCP Server");
                    }
                    ui.colored_label(self.colors.accent, &self.msg);
                    if self.closed.is_some() && self.msg.starts_with("Closed ") {
                        undo = ui
                            .small_button("Undo")
                            .on_hover_text("Reopen closed tab  Ctrl+Shift+T")
                            .clicked();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(d.lang()).size(12.));
                        if self.show_encoding {
                            ui.label(d.encoding.label());
                        }
                        if self.show_endings {
                            let n = d
                                .force_ending
                                .or_else(|| d.endings.first().copied().map(usize::from))
                                .unwrap_or(if cfg!(windows) { 0 } else { 2 });
                            ui.label(
                                if d.force_ending.is_none()
                                    && d.endings.iter().any(|&x| usize::from(x) != n)
                                {
                                    "Mixed"
                                } else {
                                    formats::NAMES[n]
                                },
                            );
                        }
                        ui.add_space(20.);
                        ui.menu_button(
                            format!(
                                "{}: {}",
                                if self.spaces { "Spaces" } else { "Tab Size" },
                                self.tab
                            ),
                            |ui| {
                                ui.checkbox(&mut self.spaces, "Indent Using Spaces");
                                for n in [2, 4, 8] {
                                    ui.selectable_value(&mut self.tab, n, n.to_string());
                                }
                            },
                        );
                    });
                });
            });
        let mut bottom = None;
        if !self.panel.is_empty() {
            let area = ui.available_rect_before_wrap();
            let spec = match self.panel.as_str() {
                "Themes…" => Some((self.sizes.themes, 112.)),
                "Find in Files…" => Some((self.sizes.results, 110.)),
                "Command Palette…" | "Goto Anything…" => Some((self.sizes.commands, 88.)),
                _ => None,
            };
            let mut panel = Panel::bottom("search").resizable(false);
            if let Some((value, min)) = spec {
                let max = (area.height() - 130.).max(min);
                panel = panel
                    .exact_size(value.clamp(min, max))
                    .show_separator_line(false);
                bottom = Some((area, min, max));
            } else if self.panel == "Panel Sizes…" {
                panel = panel.exact_size(260_f32.min(area.height() * 0.72));
            }
            panel
                .frame(Frame::NONE.fill(self.colors.bar).inner_margin(8))
                .show(ui, |ui| self.search(ui));
        }
        if self.side {
            let mut path = None;
            let area = ui.available_rect_before_wrap();
            let max = (area.width() - if self.panes.is_some() { 270. } else { 210. }).max(100.);
            let width = self.sizes.sidebar.clamp(100., max);
            Panel::left("files")
                .resizable(false)
                .show_separator_line(false)
                .exact_size(width)
                .frame(Frame::NONE.fill(self.colors.side).inner_margin(12))
                .show(ui, |ui| {
                    ui.strong("OPEN FILES");
                    let room = ui.available_rect_before_wrap();
                    let limit = (room.height() - 70.).max(32.);
                    let height = self.sizes.open.clamp(32., limit);
                    ScrollArea::vertical()
                        .id_salt("open-files")
                        .min_scrolled_height(0.)
                        .auto_shrink([false, false])
                        .max_height(height)
                        .show(ui, |ui| {
                            for i in 0..self.docs.len() {
                                let d = &self.docs[i];
                                if file_row(ui, i == self.i, &d.name()) {
                                    let from = self.docs[self.i].id;
                                    self.i = i;
                                    if c.input(|i| i.modifiers.command) {
                                        self.beside(from)
                                    }
                                    self.focus = true
                                }
                            }
                        });
                    let handle =
                        panes::horizontal(ui, "open-divider", room, room.top() + height + 3.);
                    if handle.double_clicked() {
                        self.sizes.open = panes::Sizes::default().open;
                    } else if (handle.dragged() || handle.drag_stopped())
                        && let Some(pos) = handle.interact_pointer_pos()
                    {
                        self.sizes.open = (pos.y - room.top() - 3.).clamp(32., limit);
                    }
                    ui.add_space(9.);
                    ui.strong("FOLDERS");
                    ScrollArea::vertical()
                        .id_salt("folders")
                        .min_scrolled_height(0.)
                        .show(ui, |ui| {
                            ui.add_space(5.);
                            if let Some(p) = &self.root {
                                CollapsingHeader::new(
                                    p.file_name()
                                        .unwrap_or_else(|| p.as_os_str())
                                        .to_string_lossy()
                                        .as_ref(),
                                )
                                .default_open(true)
                                .show(ui, |ui| tree(ui, p, &mut path));
                            } else if ui.button("Open Folder…").clicked() {
                                self.browse(ui.ctx(), false)
                            }
                        });
                });
            let handle = panes::divider(
                ui,
                Id::unique("sidebar-divider"),
                area,
                area.left() + width - 5.,
                "sidebar",
            );
            if handle.double_clicked() {
                self.sizes.sidebar = panes::Sizes::default().sidebar;
            } else if (handle.dragged() || handle.drag_stopped())
                && let Some(pos) = handle.interact_pointer_pos()
            {
                self.sizes.sidebar = (pos.x - area.left() + 5.).clamp(100., max);
            }
            if let Some(p) = path {
                let from = self.docs[self.i].id;
                self.open(p);
                if c.input(|i| i.modifiers.command) {
                    self.beside(from)
                }
            }
        }
        if undo {
            self.reopen();
        }
        let mut close = None;
        if self.show_tabs {
            Panel::top("tabs")
                .exact_size(TAB_HEIGHT + CONNECTOR)
                .frame(Frame::NONE.fill(self.colors.side))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ui.horizontal(|ui| {
                        ui.add_space(6.);
                        let space = (ui.available_width() - 40.).max(1.);
                        let step = tab_step(space, self.docs.len(), self.scroll_tabs);
                        ScrollArea::horizontal()
                            .max_width(space)
                            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .show(ui, |ui| {
                                ui.add_space(TAB_OVERLAP / 2.);
                                let now = ui.input(|i| i.time);
                                let ghost = self
                                    .closed
                                    .as_ref()
                                    .map(|old| (old.index, remaining(old.at, now)));
                                let fraction = ghost.map_or(0., |(_, f)| f);
                                let step = step
                                    + (tab_step(space, self.docs.len() + 1, self.scroll_tabs)
                                        - step)
                                        * fraction;
                                for j in 0..=self.docs.len() {
                                    if fraction > 0. && ghost.is_some_and(|(index, _)| index == j) {
                                        let (r, _) = ui.allocate_exact_size(
                                            vec2(step * fraction, TAB_HEIGHT),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            r,
                                            1,
                                            self.colors.accent.gamma_multiply(0.3 * fraction),
                                        );
                                        if let Some(old) = &self.closed {
                                            ui.painter_at(r).text(
                                                r.center(),
                                                Align2::CENTER_CENTER,
                                                old.doc.name(),
                                                FontId::proportional(13.),
                                                self.colors.label.gamma_multiply(fraction),
                                            );
                                        }
                                        ui.painter().hline(
                                            r.x_range(),
                                            r.top() + 2.,
                                            Stroke::new(2., self.colors.accent),
                                        );
                                        ui.ctx().request_repaint();
                                    }
                                    let Some(d) = self.docs.get(j) else { break };
                                    let (_, slot) =
                                        ui.allocate_space(vec2(step, TAB_HEIGHT + CONNECTOR));
                                    let r = Rect::from_min_max(
                                        slot.min + vec2(0., CONNECTOR),
                                        slot.max,
                                    );
                                    let hit =
                                        Rect::from_min_max(pos2(r.right() - 28., r.top()), r.max);
                                    let body = Rect::from_min_max(r.min, hit.left_bottom());
                                    let id = Id::unique(("tab", d.id));
                                    let response = ui.interact(body, id, Sense::click());
                                    let x = ui
                                        .interact(hit, id.with("close"), Sense::click())
                                        .on_hover_text(format!("Close {}", d.name()));
                                    let over = x.hovered();
                                    let p = ui.painter_at(r);
                                    let surface = if self.i == j {
                                        self.colors.bg
                                    } else {
                                        self.colors.bar
                                    };
                                    if self.i == j
                                        || response.hovered()
                                        || over
                                        || x.is_pointer_button_down_on()
                                    {
                                        p.rect_filled(r, 1, surface);
                                    }
                                    p.with_clip_rect(
                                        Rect::from_min_max(
                                            r.min + vec2(9., 0.),
                                            r.max - vec2(27., 0.),
                                        )
                                        .intersect(ui.clip_rect()),
                                    )
                                    .text(
                                        r.center() - vec2(5., 0.),
                                        Align2::CENTER_CENTER,
                                        d.name(),
                                        FontId::proportional(13.),
                                        if j == self.i {
                                            self.colors.fg
                                        } else {
                                            self.colors.quiet
                                        },
                                    );
                                    let center = hit.center();
                                    if j == self.i {
                                        p.hline(
                                            r.x_range(),
                                            r.top() + 1.,
                                            Stroke::new(2., self.colors.caret),
                                        );
                                    }
                                    if response.is_pointer_button_down_on() {
                                        p.rect_filled(
                                            r,
                                            1,
                                            self.colors.accent.gamma_multiply(0.22),
                                        );
                                    }
                                    let active = j == self.i;
                                    let ink = if active {
                                        self.colors.muted
                                    } else {
                                        self.colors.quiet
                                    };
                                    if d.dirty() && !over && !x.is_pointer_button_down_on() {
                                        p.circle_filled(center, 4., ink);
                                    } else {
                                        let ink = if over || x.is_pointer_button_down_on() {
                                            if active {
                                                self.colors.fg
                                            } else {
                                                self.colors.label
                                            }
                                        } else {
                                            ink
                                        };
                                        paint_close(&p, center, &x, ink);
                                    }
                                    if clicked_inside(&x)
                                        || (x.clicked_by(PointerButton::Middle)
                                            && released_inside(&x))
                                        || (response.clicked_by(PointerButton::Middle)
                                            && released_inside(&response))
                                    {
                                        close = Some(j)
                                    } else if clicked_inside(&response) {
                                        let from = self.docs[self.i].id;
                                        self.i = j;
                                        if c.input(|i| i.modifiers.command) {
                                            self.beside(from)
                                        }
                                        self.focus = true
                                    }
                                    if self.focus && j == self.i {
                                        ui.scroll_to_rect(r, None)
                                    }
                                }
                            });
                        if ui
                            .add_sized([32., 32.], Button::new("+").frame(false))
                            .on_hover_text("New File")
                            .clicked()
                        {
                            self.push(Doc::default())
                        }
                    });
                });
        }
        if let Some(j) = close {
            self.close_tab(&c, j)
        }
        CentralPanel::no_frame()
            .frame(Frame::NONE.fill(self.colors.bg))
            .show(ui, |ui| self.workspace(ui));
        // Register last so the text selection layer cannot steal the divider drag.
        if let Some((area, min, max)) = bottom {
            let defaults = panes::Sizes::default();
            let (value, default) = match self.panel.as_str() {
                "Themes…" => (&mut self.sizes.themes, defaults.themes),
                "Find in Files…" => (&mut self.sizes.results, defaults.results),
                _ => (&mut self.sizes.commands, defaults.commands),
            };
            let handle = panes::horizontal(
                ui,
                "bottom-divider",
                area,
                area.bottom() - value.clamp(min, max),
            );
            if handle.double_clicked() {
                *value = default;
            } else if (handle.dragged() || handle.drag_stopped())
                && let Some(pos) = handle.interact_pointer_pos()
            {
                *value = (area.bottom() - pos.y).clamp(min, max);
            }
        }
        if self.sizes != self.saved_sizes
            && self.persist_appearance
            && !c.input(|i| i.pointer.any_down())
        {
            self.sizes.save_changes(&mut self.saved_sizes);
        }
        if self.shot.is_some() {
            self.ticks += 1;
            c.request_repaint();
            if self.ticks == 120 {
                let path = self.shot.take().unwrap();
                let ctx = c.clone();
                c.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(
                    move |im| {
                        let pixels: Vec<u8> = im.pixels.iter().flat_map(|p| p.to_array()).collect();
                        image::save_buffer(
                            path,
                            &pixels,
                            im.width() as u32,
                            im.height() as u32,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                        ctx.request_repaint();
                    },
                )));
            }
        }
    }
}
// Only the painted glyph moves. The pointer target stays fixed.
fn paint_close(p: &Painter, center: Pos2, response: &Response, ink: Color32) {
    let down = response.is_pointer_button_down_on();
    let hover = response.hovered();
    if down {
        let well = Rect::from_center_size(center, vec2(17., 17.));
        p.rect_filled(well, 4, Color32::from_black_alpha(45));
        p.hline(
            well.x_range().shrink(3.),
            well.top() + 1.,
            Stroke::new(1.5, Color32::from_black_alpha(125)),
        );
        p.hline(
            well.x_range().shrink(3.),
            well.bottom(),
            Stroke::new(1., Color32::from_white_alpha(95)),
        );
    }
    let ink = if hover || down {
        ink.lerp_to_gamma(CLOSE_RED, if down { 0.72 } else { 0.60 })
    } else {
        ink
    };
    let center = center + vec2(0., if down { 2.0 } else { 0. });
    let radius = if down { 3.5 } else { 4. };
    for sign in [-1., 1.] {
        let v = vec2(radius, radius * sign);
        p.line_segment(
            [center - v, center + v],
            Stroke::new(if hover || down { 1.8 } else { 1.5 }, ink),
        );
    }
}
fn main() -> eframe::Result {
    if std::env::args_os().nth(1).as_deref() == Some("--mcp".as_ref()) {
        mcp::serve();
        return Ok(());
    }
    let mut args = std::env::args_os().skip(1);
    let mut controlled = false;
    let mut shot = None;
    let mut split = false;
    let mut files = vec![];
    while let Some(arg) = args.next() {
        if arg == "--mcp-window" {
            controlled = true;
        } else if arg == "--split" {
            split = true
        } else if arg == "--screenshot" {
            shot = args.next().map(|p| p.to_string_lossy().into_owned())
        } else {
            files.push(PathBuf::from(arg))
        }
    }
    let mut opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("slate-editor")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                    .expect("bundled icon"),
            )
            .with_inner_size([1100., 720.])
            .with_min_inner_size([620., 360.]),
        ..Default::default()
    };
    if shot.is_some() {
        opts.viewport = opts.viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            opts.viewport = opts.viewport.with_window_level(WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            opts.event_loop_builder = Some(Box::new(|b| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                b.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    let fallback = shot.clone().map(|p| (p, files.clone()));
    let result = eframe::run_native(
        "Slate",
        opts,
        Box::new(move |cc| {
            style(&cc.egui_ctx);
            let mut app = Editor::new(shot);
            if controlled {
                app.bridge = Some(mcp::Bridge::start(&cc.egui_ctx));
            }
            app.appearance = Appearance::load();
            app.sizes = panes::Sizes::load();
            app.saved_sizes = app.sizes;
            app.persist_appearance = true;
            for p in files {
                app.open(p)
            }
            if split {
                app.i = 0;
                app.split()
            }
            Ok(Box::new(app))
        }),
    );
    if let (Err(e), Some((path, files))) = (&result, fallback) {
        eprintln!("Display unavailable ({e}), rendering offscreen");
        offscreen::save(path, files, split);
        return Ok(());
    }
    result
}
mod completion;
mod formats;
mod indicators;
mod minimap;
mod offscreen;
mod panes;
mod project;
mod rules;
mod selection;
mod storage;
use formats::Encoding;
fn style(ctx: &Context) {
    kde::apply(ctx, Appearance::default());
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(app: &mut Editor, c: &Context, events: Vec<Event>) -> FullOutput {
        let mut result = c.run_ui(
            RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 720.))),
                ..Default::default()
            },
            |ui| app.draw(ui),
        );
        result.textures_delta.clear();
        result
    }
    #[test]
    fn typing_and_pairs() {
        let c = Context::default();
        let mut a = Editor::new(None);
        frame(&mut a, &c, vec![]);
        for t in ["é", "(", "x", ")"] {
            frame(&mut a, &c, vec![Event::Text(t.into())]);
        }
        assert_eq!(a.docs[0].text, "é(x)");
        a.action(&c, "New File");
        frame(&mut a, &c, vec![]);
        frame(&mut a, &c, vec![Event::Text("new".into())]);
        assert_eq!(a.docs[1].text, "new");
        assert_eq!(a.docs[0].text, "é(x)");
    }
    #[test]
    fn search_unicode_and_wrap() {
        let mut a = Editor::new(None);
        let c = Context::default();
        a.docs[0].text = "日 café CAFÉ".into();
        a.q = "café".into();
        for start in [4, 10, 4] {
            a.action(&c, "Find Next");
            assert_eq!(a.docs[0].a, start);
        }
        a.repl = "tea".into();
        a.action(&c, "Replace All");
        assert_eq!(a.docs[0].text, "日 tea tea");
    }
    #[test]
    fn preserve_line_endings() {
        let mut a = Editor::new(None);
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("line.txt");
        fs::write(&p, "a\r\nb\r\n").unwrap();
        a.open(p.clone());
        assert_eq!(a.docs[0].text, "a\nb\n");
        a.docs[0].text.push('c');
        assert!(a.save(false));
        assert_eq!(fs::read_to_string(&p).unwrap(), "a\r\nb\r\nc");
        fs::remove_file(p).unwrap();
    }
    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            modifiers,
            physical_key: None,
            pressed: true,
            repeat: false,
        }
    }
    #[test]
    fn multiple_selections() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].text = "café + café + café".into();
        frame(&mut app, &c, vec![]);
        for _ in 0..3 {
            frame(&mut app, &c, vec![key(Key::D, Modifiers::COMMAND)]);
        }
        assert_eq!(app.docs[0].extra.len(), 2);
        for t in ["日", "a"] {
            frame(&mut app, &c, vec![Event::Text(t.into())]);
        }
        assert_eq!(app.docs[0].text, "日a + 日a + 日a");
        frame(&mut app, &c, vec![key(Key::Backspace, Modifiers::NONE)]);
        assert_eq!(app.docs[0].text, "日 + 日 + 日");
        frame(&mut app, &c, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(app.docs[0].extra.is_empty());
    }
    #[test]
    fn tab_navigation_and_geometry() {
        assert_eq!(tab_step(300., 4, true), 170.);
        assert_eq!(tab_step(300., 4, false), 72.5);
        assert_eq!(tab_step(90., 10, false), 38.);
        let c = Context::default();
        let mut app = Editor::new(None);
        app.push(Doc::default());
        app.action(&c, "Show Tabs");
        assert!(!app.show_tabs);
        frame(&mut app, &c, vec![key(Key::PageDown, Modifiers::COMMAND)]);
        assert_eq!(app.i, 0);
        frame(&mut app, &c, vec![key(Key::PageUp, Modifiers::COMMAND)]);
        assert_eq!(app.i, 1);
        app.docs[1].path = Some("src/main.rs".into());
        assert_eq!(app.docs[1].title(false), "main.rs");
        assert!(Path::new(&app.docs[1].title(true)).is_absolute());
    }
    fn pointer(app: &mut Editor, c: &Context, start: Pos2, end: Pos2) {
        for (pressed, pos) in [(true, start), (false, end)] {
            frame(
                app,
                c,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }

    fn label_point(app: &mut Editor, c: &Context, label: &str) -> Pos2 {
        frame(app, c, vec![]);
        frame(app, c, vec![])
            .shapes
            .into_iter()
            .find_map(|clipped| {
                if let Shape::Text(t) = clipped.shape
                    && t.galley.text() == label
                {
                    Some(t.visual_bounding_rect().center())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| panic!("missing {label}"))
    }

    fn native_close(app: &mut Editor, c: &Context) -> Vec<ViewportCommand> {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 720.))),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .events
            .push(ViewportEvent::Close);
        let mut out = c.run_ui(input, |ui| {
            eframe::App::logic(app, ui.ctx(), &mut eframe::Frame::_new_kittest());
            app.draw(ui);
        });
        out.textures_delta.clear();
        out.viewport_output[&ViewportId::ROOT].commands.clone()
    }

    #[test]
    fn switching_with_tab_or_sidebar_returns_focus_to_text() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].path = Some("first.txt".into());
        app.docs[0].text = "hello".into();
        app.push(Doc {
            path: Some("second.txt".into()),
            text: "once".into(),
            ..Default::default()
        });
        for (index, name) in ["first.txt", "second.txt"].into_iter().enumerate() {
            app.side = index == 1;
            let pos = label_point(&mut app, &c, name);
            if app.side {
                assert!(pos.x < 200.);
            }
            pointer(&mut app, &c, pos, pos);
            assert_eq!(app.i, index);
            frame(&mut app, &c, vec![key(Key::Home, Modifiers::COMMAND)]);
            frame(&mut app, &c, vec![Event::Text("new ".into())]);
        }
        assert_eq!(app.docs[0].text, "new hello");
        assert_eq!(app.docs[1].text, "new once");
    }

    #[test]
    fn minimized_close_needs_approval_even_without_ui() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].text = "dirty".into();
        let mut input = RawInput::default();
        let vp = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        vp.minimized = Some(true);
        vp.events.push(ViewportEvent::Close);
        let logic = |app: &mut Editor| {
            c.run_logic(&input, |ctx| {
                eframe::App::logic(app, ctx, &mut eframe::Frame::_new_kittest());
            })
        };
        for _ in 0..2 {
            let out = logic(&mut app);
            let commands = &out.viewport_commands[&ViewportId::ROOT];
            assert!(commands.contains(&ViewportCommand::CancelClose));
            assert!(commands.contains(&ViewportCommand::Visible(true)));
            assert!(commands.contains(&ViewportCommand::Minimized(false)));
            assert!(commands.contains(&ViewportCommand::Focus));
            assert_eq!(app.closing, Some(closing::Request::Window(0)));
        }
        let no = label_point(&mut app, &c, "No");
        pointer(&mut app, &c, no, no);
        assert_eq!(app.closing, Some(closing::Request::Approved));
        assert!(
            !logic(&mut app)
                .viewport_commands
                .get(&ViewportId::ROOT)
                .is_some_and(|commands| commands.contains(&ViewportCommand::CancelClose))
        );
    }

    #[test]
    fn keyboard_close_uses_focused_choice_without_repeats() {
        for tabs in [1, 2] {
            let c = Context::default();
            let mut app = Editor::new(None);
            app.docs[0].text = "first".into();
            app.push(Doc {
                text: "second".into(),
                ..Default::default()
            });
            frame(&mut app, &c, vec![]);
            frame(&mut app, &c, vec![key(Key::W, Modifiers::COMMAND)]);
            assert_eq!(app.closing, Some(closing::Request::Tab(1)));
            label_point(&mut app, &c, "Yes");
            for _ in 0..tabs {
                frame(&mut app, &c, vec![key(Key::Tab, Modifiers::NONE)]);
                frame(&mut app, &c, vec![]);
            }
            for k in [Key::Space, Key::Enter] {
                let mut repeated = key(k, Modifiers::NONE);
                if let Event::Key { repeat, .. } = &mut repeated {
                    *repeat = true;
                }
                frame(&mut app, &c, vec![key(k, Modifiers::SHIFT), repeated]);
                assert_eq!(app.closing, Some(closing::Request::Tab(1)));
                let mut release = key(k, Modifiers::NONE);
                if let Event::Key { pressed, .. } = &mut release {
                    *pressed = false;
                }
                frame(&mut app, &c, vec![release]);
            }
            frame(&mut app, &c, vec![key(Key::Enter, Modifiers::NONE)]);
            assert!(app.closing.is_none());
            assert_eq!(app.docs.len(), tabs);
            assert!(native_close(&mut app, &c).contains(&ViewportCommand::CancelClose));
            assert_eq!(app.closing, Some(closing::Request::Window(0)));
        }
    }

    #[test]
    fn save_prompt_order_and_modal_input() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].text = "keep".into();
        app.push(Doc::default());
        frame(&mut app, &c, vec![]);
        app.close_tab(&c, 0);
        let yes = label_point(&mut app, &c, "Yes");
        let no = label_point(&mut app, &c, "No");
        let cancel = label_point(&mut app, &c, "Cancel");
        assert!(yes.y < no.y && no.y < cancel.y);
        let tab = c
            .read_response(Id::unique(("tab", app.docs[0].id)))
            .unwrap()
            .rect
            .center();
        pointer(&mut app, &c, tab, tab);
        frame(
            &mut app,
            &c,
            vec![Event::Text("leak".into()), key(Key::N, Modifiers::COMMAND)],
        );
        assert_eq!(app.docs.len(), 2);
        assert_eq!(app.i, 1);
        assert!(app.docs[1].text.is_empty());
        pointer(&mut app, &c, cancel, cancel);
        assert!(app.closing.is_none());
        assert_eq!(app.docs[0].text, "keep");
        app.close_tab(&c, 0);
        let no = label_point(&mut app, &c, "No");
        pointer(&mut app, &c, no, no);
        assert_eq!(app.docs.len(), 1);
        assert_eq!(app.closed.as_ref().unwrap().doc.text, "keep");
    }

    #[test]
    fn window_close_defers_discards_and_saves_on_enter() {
        let c = Context::default();
        let mut app = Editor::new(None);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("second.txt");
        fs::write(&p, "old").unwrap();
        app.docs[0].text = "keep".into();
        app.open(p.clone());
        app.docs[1].text = "new".into();
        assert!(native_close(&mut app, &c).contains(&ViewportCommand::CancelClose));
        let no = label_point(&mut app, &c, "No");
        pointer(&mut app, &c, no, no);
        assert_eq!(app.closing, Some(closing::Request::Window(1)));
        frame(&mut app, &c, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(app.closing.is_none());
        assert!(app.docs.iter().all(Doc::dirty));
        assert_eq!(app.docs[0].text, "keep");
        app.action(&c, "Exit");
        let no = label_point(&mut app, &c, "No");
        pointer(&mut app, &c, no, no);
        let out = frame(&mut app, &c, vec![key(Key::Enter, Modifiers::NONE)]);
        assert!(
            out.viewport_output[&ViewportId::ROOT]
                .commands
                .contains(&ViewportCommand::Close)
        );
        assert_eq!(fs::read_to_string(p).unwrap(), "new");
        assert!(!native_close(&mut app, &c).contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn yes_saves_the_requested_background_tab() {
        let c = Context::default();
        let mut app = Editor::new(None);
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("first.txt");
        fs::write(&p, "old").unwrap();
        app.open(p.clone());
        app.docs[0].text = "saved".into();
        app.push(Doc::default());
        let active = app.docs[1].id;
        app.close_tab(&c, 0);
        let yes = label_point(&mut app, &c, "Yes");
        pointer(&mut app, &c, yes, yes);
        assert_eq!(fs::read_to_string(p).unwrap(), "saved");
        assert_eq!(app.docs.len(), 1);
        assert_eq!(app.docs[app.i].id, active);
    }

    #[test]
    fn failed_save_aborts_close_and_restores_active_tab() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].text = "keep".into();
        app.push(Doc::default());
        app.action(&c, "Exit");
        app.answer_close(&c, closing::Answer::Save, |editor| {
            assert_eq!(editor.i, 0);
            false
        });
        assert!(app.closing.is_none());
        assert_eq!(app.i, 1);
        assert_eq!(app.docs[0].text, "keep");
        assert!(app.docs[0].dirty());
    }

    #[test]
    fn every_menu_row_dispatches_its_named_command() {
        for &(group, items) in MENUS {
            for &(name, _) in items {
                let c = Context::default();
                let mut app = Editor::new(None);
                app.capture_menu = true;
                let menu = label_point(&mut app, &c, group);
                pointer(&mut app, &c, menu, menu);
                let pos = label_point(&mut app, &c, name);
                assert!(pos.y < 720. && pos.y > 30., "{group} {name} {pos:?}");
                pointer(&mut app, &c, pos, pos);
                assert_eq!(app.captured, Some(name), "{group} {name} {pos:?}");
            }
        }
    }
    #[test]
    fn help_is_themed_modal_and_has_version() {
        for &page in &help::PAGES {
            let c = Context::default();
            let mut app = Editor::new(None);
            app.action(&c, page);
            frame(&mut app, &c, vec![]);
            let out = frame(&mut app, &c, vec![Event::Text("x".into())]);
            assert!(app.docs[0].text.is_empty());
            if page == "About Slate" {
                assert!(out.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text().contains(env!("CARGO_PKG_VERSION")))));
            }
            frame(&mut app, &c, vec![key(Key::Escape, Modifiers::NONE)]);
            assert!(app.help.page.is_empty(), "{page}");
        }
    }
    #[test]
    fn indentation_menu_changes_width_and_mode() {
        for (label, width, spaces) in [
            ("2", 2, false),
            ("4", 4, false),
            ("8", 8, false),
            ("Indent Using Spaces", 4, true),
        ] {
            let c = Context::default();
            let mut app = Editor::new(None);
            let pos = label_point(&mut app, &c, "Tab Size: 4");
            pointer(&mut app, &c, pos, pos);
            let item = label_point(&mut app, &c, label);
            pointer(&mut app, &c, item, item);
            assert_eq!((app.tab, app.spaces), (width, spaces));
        }
    }
    #[test]
    fn menu_fits_minimum_window() {
        let c = Context::default();
        let mut app = Editor::new(None);
        let mut out = c.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(620., 360.))),
                ..Default::default()
            },
            |ui| app.draw(ui),
        );
        out.textures_delta.clear();
        for &(label, _) in MENUS {
            assert!(out.shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t)
                if t.galley.text() == label && t.visual_bounding_rect().right() <= 620. && t.pos.y < 32.)), "{label}");
        }
    }
    #[test]
    fn navigation_keeps_arrow_and_editor_keeps_text_cursor() {
        let c = Context::default();
        let mut app = Editor::new(None);
        let menu = label_point(&mut app, &c, "Preferences");
        let tab = Id::unique(("tab", app.docs[0].id));
        for pos in [
            menu,
            c.read_response(tab).unwrap().rect.center(),
            c.read_response(tab.with("close")).unwrap().rect.center(),
        ] {
            let out = frame(&mut app, &c, vec![Event::PointerMoved(pos)]);
            assert_eq!(out.platform_output.cursor_icon, CursorIcon::Default);
        }
        let out = frame(&mut app, &c, vec![Event::PointerMoved(pos2(120., 100.))]);
        assert_eq!(out.platform_output.cursor_icon, CursorIcon::Text);
        app.action(&c, "Themes…");
        let pos = label_point(&mut app, &c, "Follow KDE");
        let out = frame(&mut app, &c, vec![Event::PointerMoved(pos)]);
        assert_eq!(out.platform_output.cursor_icon, CursorIcon::Default);
    }

    #[test]
    fn kde_picker_restores_editor_and_desktop() {
        let c = Context::default();
        let mut app = Editor::new(None);
        kde::set("scheme", "");
        app.action(&c, "Themes…");
        app.theme_filter = "Porc".into();
        let custom = label_point(&mut app, &c, "Porcelain");
        pointer(&mut app, &c, custom, custom);
        app.theme_filter.clear();
        let scheme = label_point(&mut app, &c, "Follow KDE");
        pointer(&mut app, &c, scheme, scheme);
        let breeze = label_point(&mut app, &c, "Breeze Dark");
        pointer(&mut app, &c, breeze, breeze);
        frame(&mut app, &c, vec![]);
        assert_eq!(kde::get("scheme").as_deref(), Some("BreezeDark"));
        assert_eq!(app.appearance, Appearance::default());
        assert_eq!(app.colors.bg, kde::palette().view);
        assert_eq!(app.colors.bar, kde::palette().window);
        assert!(app.colors.dark);
    }

    #[test]
    fn minimap_navigates_the_whole_document_and_reuses_its_texture() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].text = "a long line of plain text\n".repeat(6000);
        app.sizes.minimap = 216.;
        let map = Id::unique(("map", 0_u64));
        frame(&mut app, &c, vec![]);
        frame(&mut app, &c, vec![]);
        let rect = c.read_response(map).unwrap().rect;
        let center = rect.center();
        let first_line = |app: &mut Editor| {
            frame(app, &c, vec![])
                .shapes
                .into_iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = s.shape
                        && t.pos.x < 52.
                        && t.pos.y >= 66.
                    {
                        t.galley.text().parse::<usize>().ok()
                    } else {
                        None
                    }
                })
                .min()
                .unwrap()
        };
        let id = app.maps[0].texture();
        pointer(&mut app, &c, center, center);
        assert!((2950..=3005).contains(&first_line(&mut app)));
        let last = pos2(center.x, rect.bottom() - 1.);
        pointer(&mut app, &c, center, last);
        let at_end = first_line(&mut app);
        assert!(at_end > 5940, "{at_end}");
        let first = pos2(center.x, rect.top() + 1.);
        pointer(&mut app, &c, first, first);
        assert!(first_line(&mut app) <= 2);
        assert_eq!(app.maps[0].texture(), id);
        app.docs[0].text.push_str("more");
        frame(&mut app, &c, vec![]);
        assert_ne!(app.maps[0].texture(), id);
    }
    #[test]
    fn drag_panel_sizes_and_reset() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.side = true;
        app.persist_appearance = true;
        let drag = |app: &mut Editor, id: Id, delta: Vec2| {
            frame(app, &c, vec![]);
            let pos = c.read_response(id).unwrap().rect.center();
            let end = pos + delta;
            let out = frame(app, &c, vec![Event::PointerMoved(pos)]);
            assert_eq!(
                out.platform_output.cursor_icon,
                if delta.x == 0. {
                    CursorIcon::ResizeVertical
                } else {
                    CursorIcon::ResizeHorizontal
                },
                "{id:?}"
            );
            let click = |pos, pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            };
            frame(app, &c, vec![click(pos, true)]);
            frame(app, &c, vec![Event::PointerMoved(pos + delta * 0.5)]);
            frame(app, &c, vec![click(end, false)]);
        };
        drag(&mut app, Id::unique("sidebar-divider"), vec2(40., 0.));
        assert_eq!(app.sizes.sidebar, 250.);
        drag(
            &mut app,
            Id::unique(("minimap-divider", 0_u64)),
            vec2(-24., 0.),
        );
        assert_eq!(app.sizes.minimap, 130.);
        app.split();
        drag(&mut app, Id::unique("split-divider"), vec2(-75., 0.));
        assert!(app.sizes.split < 0.45);
        drag(&mut app, Id::unique("open-divider"), vec2(0., 32.));
        assert_eq!(app.sizes.open, 170.);
        app.action(&c, "Themes…");
        drag(&mut app, Id::unique("bottom-divider"), vec2(0., -52.));
        assert_eq!(app.sizes.themes, 382.);
        assert_eq!(app.sizes, panes::Sizes::load());
        app.action(&c, "Reset Panel Sizes");
        frame(&mut app, &c, vec![]);
        assert_eq!(panes::Sizes::load(), panes::Sizes::default());
    }

    #[test]
    fn pointer_menu_and_palette() {
        let c = Context::default();
        let mut app = Editor::new(None);
        let pos = label_point(&mut app, &c, "Preferences");
        pointer(&mut app, &c, pos, pos);
        let pos = label_point(&mut app, &c, "Themes…") + vec2(160., 0.);
        pointer(&mut app, &c, pos, pos);
        assert_eq!(app.panel, "Themes…");
        app.theme_filter = "Porc".into();
        let mut pos = label_point(&mut app, &c, "Porcelain");
        pos.x = 32.;
        pointer(&mut app, &c, pos, pos);
        frame(&mut app, &c, vec![]);
        assert_eq!(app.colors.bg, Color32::from_rgb(252, 253, 253));
        assert_eq!(c.global_style().visuals.window_fill, app.colors.bar);
        app.theme_filter.clear();
        frame(&mut app, &c, vec![]);
        frame(
            &mut app,
            &c,
            vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -4000.),
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers: Modifiers::NONE,
            }],
        );
        for _ in 0..20 {
            frame(&mut app, &c, vec![]);
        }
        let pos = label_point(&mut app, &c, "Solarized Light");
        pointer(&mut app, &c, pos, pos);
        frame(&mut app, &c, vec![]);
        assert_eq!(app.colors.bg, Color32::from_rgb(253, 246, 227));
        assert!(!app.colors.dark);
        let mut pos = label_point(&mut app, &c, "Monokai Extended");
        pos.x = 900.;
        pointer(&mut app, &c, pos, pos);
        let pos = label_point(&mut app, &c, "Done");
        assert!(app.colors.dark);
        pointer(&mut app, &c, pos, pos);
        assert!(app.panel.is_empty());
    }

    #[test]
    fn pointer_close_and_shortcut_restore() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.push(Doc::default());
        frame(&mut app, &c, vec![]);
        frame(&mut app, &c, vec![]);
        let close = c
            .read_response(Id::unique(("tab", app.docs[0].id)).with("close"))
            .unwrap()
            .rect;
        let left = close.left_center() - vec2(1., 0.);
        let right = close.left_center() + vec2(1., 0.);
        pointer(&mut app, &c, left, right);
        pointer(&mut app, &c, right, left);
        assert_eq!(app.i, 1);
        assert_eq!(app.docs.len(), 2);
        pointer(&mut app, &c, left, left);
        assert_eq!(app.i, 0);
        pointer(&mut app, &c, right, right);
        assert_eq!(app.docs.len(), 1);
        assert!(app.msg.starts_with("Closed "));
        frame(
            &mut app,
            &c,
            vec![key(Key::T, Modifiers::COMMAND | Modifiers::SHIFT)],
        );
        assert_eq!(app.docs.len(), 2);
    }
    #[test]
    fn close_is_immediate_and_reversible() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.push(Doc::default());
        let active = app.docs[1].id;
        app.close_tab(&c, 0);
        assert_eq!(app.docs.len(), 1);
        assert_eq!(app.docs[app.i].id, active);
        assert_eq!(remaining(0., 0.), 1.);
        assert!(remaining(0., 0.04) < 0.5);
        assert_eq!(remaining(0., 0.081), 0.);
        app.reopen();
        assert_eq!(app.docs.len(), 2);
        assert_eq!(app.i, 0);
        app.close_tab(&c, 1);
        app.close_tab(&c, 0);
        app.reopen();
        assert_eq!(app.docs.len(), 1);
    }
    #[test]
    fn layout_shortcuts_consume_only_their_shifted_character() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.push(Doc::default());
        frame(&mut app, &c, vec![]);
        for (physical, logical, symbol, split) in [
            (Key::Num2, Key::Num2, "@", true),
            (Key::Num1, Key::Exclamationmark, "!", false),
            (Key::Num2, Key::Quote, "\"", true),
            (Key::Num1, Key::Num1, "1", false),
        ] {
            let press = Event::Key {
                key: logical,
                physical_key: Some(physical),
                modifiers: Modifiers::ALT | Modifiers::SHIFT,
                pressed: true,
                repeat: false,
            };
            frame(&mut app, &c, vec![press, Event::Text(symbol.into())]);
            assert_eq!(app.panes.is_some(), split);
            assert!(app.docs.iter().all(|d| !d.dirty()));
        }
        frame(
            &mut app,
            &c,
            vec![
                key(Key::Num1, Modifiers::ALT | Modifiers::SHIFT),
                key(Key::Exclamationmark, Modifiers::SHIFT),
                Event::Text("!".into()),
                key(Key::Num2, Modifiers::ALT | Modifiers::CTRL),
                Event::Text("@".into()),
            ],
        );
        assert_eq!(app.docs[app.i].text, "!@");
        assert!(app.panes.is_none());
    }

    #[test]
    fn split_panes() {
        let c = Context::default();
        let mut app = Editor::new(None);
        frame(&mut app, &c, vec![]);
        frame(
            &mut app,
            &c,
            vec![key(Key::Num2, Modifiers::ALT | Modifiers::SHIFT)],
        );
        assert!(app.panes.is_some());
        frame(&mut app, &c, vec![Event::Text("left".into())]);
        app.action(&c, "Next File");
        frame(&mut app, &c, vec![]);
        frame(&mut app, &c, vec![Event::Text("right".into())]);
        assert_eq!(app.docs[0].text, "left");
        assert_eq!(app.docs[1].text, "right");
        app.docs[1].saved = "right".into();
        app.action(&c, "Close File");
        frame(&mut app, &c, vec![]);
        assert!(app.panes.is_none());
        assert_eq!(app.docs[0].text, "left");
    }
    #[test]
    fn split_click_background_focuses_selected_pane() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.split();
        frame(&mut app, &c, vec![]);
        frame(&mut app, &c, vec![]);
        for (side, x, text) in [(1, 700., "ø"), (0, 200., "日")] {
            let pos = pos2(x, 300.);
            pointer(&mut app, &c, pos, pos);
            assert_eq!(app.i, side);
            frame(&mut app, &c, vec![Event::Text(text.into())]);
            assert_eq!(app.docs[side].text, text);
        }
    }

    #[test]
    fn replace_respects_regex_context() {
        let mut app = Editor::new(None);
        let c = Context::default();
        app.docs[0].text = "日α α".into();
        app.docs[0].select(&c, "日".len(), "日α".len());
        app.rx = true;
        app.q = r"\b(α)".into();
        app.repl = "[$1]".into();
        app.action(&c, "Replace");
        assert_eq!(app.docs[0].text, "日α α");
        app.action(&c, "Replace");
        assert_eq!(app.docs[0].text, "日α [α]");
    }

    #[test]
    fn split_lines() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].text = "abc\nxyz\n".into();
        frame(&mut app, &c, vec![]);
        app.action(&c, "Select All");
        app.action(&c, "Split into Lines");
        frame(&mut app, &c, vec![Event::Paste("word".into())]);
        assert_eq!(app.docs[0].text, "word\nword\n");
    }
    #[test]
    fn completion_shortcuts() {
        for k in [Key::Tab, Key::Enter, Key::Escape] {
            let c = Context::default();
            let mut app = Editor::new(None);
            app.docs[0].path = Some("sample.rs".into());
            frame(&mut app, &c, vec![]);
            frame(&mut app, &c, vec![Event::Text("stru".into())]);
            frame(&mut app, &c, vec![key(Key::Space, Modifiers::COMMAND)]);
            frame(&mut app, &c, vec![key(k, Modifiers::NONE)]);
            assert_eq!(
                app.docs[0].text,
                if k == Key::Escape { "stru" } else { "struct" }
            );
        }
    }
    #[test]
    fn search_panel_shortcut() {
        let c = Context::default();
        let mut app = Editor::new(None);
        frame(&mut app, &c, vec![]);
        frame(
            &mut app,
            &c,
            vec![key(Key::F, Modifiers::COMMAND | Modifiers::SHIFT)],
        );
        assert_eq!(app.panel, "Find in Files…");
        frame(&mut app, &c, vec![Event::Text("needle".into())]);
        assert_eq!(app.q, "needle");
        frame(&mut app, &c, vec![key(Key::Escape, Modifiers::NONE)]);
        assert!(app.panel.is_empty());
    }

    #[test]
    fn automatic_completion_delay() {
        let c = Context::default();
        let mut app = Editor::new(None);
        app.docs[0].path = Some("sample.rs".into());
        frame(&mut app, &c, vec![]);
        frame(&mut app, &c, vec![Event::Text("stru".into())]);
        for _ in 0..6 {
            frame(&mut app, &c, vec![]);
        }
        frame(&mut app, &c, vec![key(Key::Tab, Modifiers::NONE)]);
        assert_eq!(app.docs[0].text, "struct");
    }
    #[test]
    fn skip_only_newest_selection() {
        let c = Context::default();
        let mut e = Editor::new(None);
        e.docs[0].text = "mage mage mage".into();
        frame(&mut e, &c, vec![]);
        for k in [Key::D, Key::D, Key::K, Key::D] {
            frame(&mut e, &c, vec![key(Key::ControlLeft, Modifiers::NONE)]);
            frame(&mut e, &c, vec![key(k, Modifiers::COMMAND)]);
        }
        frame(&mut e, &c, vec![Event::Text("elf".into())]);
        assert_eq!(e.docs[0].text, "elf mage elf");
    }
    #[test]
    fn definition_beside_uses_unsaved_buffer() {
        let c = Context::default();
        let mut e = Editor::new(None);
        e.docs[0].text = "spell()".into();
        e.push(Doc {
            text: "fn spell() {}".into(),
            ..Default::default()
        });
        e.i = 0;
        frame(&mut e, &c, vec![]);
        frame(&mut e, &c, vec![key(Key::F12, Modifiers::COMMAND)]);
        for _ in 0..100 {
            if e.lookup.pattern.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
            frame(&mut e, &c, vec![]);
        }
        assert!(e.panes.is_some());
        assert_eq!(e.i, 1);
        assert_eq!(e.docs[1].range(), 3..8);
        assert_eq!(e.docs[0].text, "spell()");
    }
}
