use super::*;
use std::{collections::BTreeSet, time::Duration};
#[derive(Default)]
pub struct Completion {
    owner: Option<(u64, usize)>,
    start: usize,
    pub(super) words: Vec<String>,
    pub(super) index: usize,
    due: f64,
    popup: Option<Rect>,
    caret: Option<Rect>,
    pub definition: bool,
}
fn identifier(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}
fn keywords(lang: &str) -> &'static str {
    match lang {
        "Rust" => {
            "as async await break const continue crate dyn else enum false fn for if impl in let loop match mod move mut pub ref return self static struct super trait true type unsafe use where while Option Result Some None String Vec"
        }
        "Python" => {
            "and as assert async await break class continue def elif else except False finally for from global if import in is lambda None not or pass raise return True try while with yield print range"
        }
        "JavaScript" | "TypeScript" | "TypeScriptReact" => {
            "async await break case class const continue default else export extends false for function if import interface let new null return switch this throw true try typeof undefined var while"
        }
        "C" | "C++" | "Java" | "Go" => {
            "bool break case char class const continue double else false float for if int long new public return static struct switch true void while"
        }
        _ => "",
    }
}
impl Completion {
    fn interacting(&self, c: &Context) -> bool {
        self.popup.is_some_and(|area| {
            c.input(|i| {
                i.pointer.interact_pos().is_some_and(|p| area.contains(p))
                    && (i.pointer.any_down() || i.pointer.any_released())
            })
        })
    }
    pub fn clear(&mut self) {
        *self = Self::default()
    }
    pub fn suggest(&mut self, c: &Context, d: &Doc, manual: bool) {
        self.clear();
        if d.a != d.b
            || !d.extra.is_empty()
            || (!manual && (d.lang() == "Plain Text" || d.text.len() >= 4194304))
        {
            return;
        }
        let start = d.text[..d.b].trim_end_matches(identifier).len();
        let prefix = &d.text[start..d.b];
        if !manual && prefix.is_empty() {
            return;
        }
        let lower = prefix.to_lowercase();
        let mut words = BTreeSet::new();
        for w in keywords(d.lang())
            .split_whitespace()
            .chain(d.text.split(|ch| !identifier(ch)))
        {
            if w.len() > prefix.len() && w.len() < 128 && w.to_lowercase().starts_with(&lower) {
                words.insert(w.to_owned());
                if words.len() >= 100 {
                    break;
                }
            }
        }
        if words.is_empty() {
            return;
        }
        self.words = words.into_iter().collect();
        self.words
            .sort_by_key(|s| (!s.starts_with(prefix), s.len()));
        self.words.truncate(8);
        self.owner = Some((d.id, d.b));
        self.start = start;
        let delay = if manual { 0 } else { 50u64.clamp(10, 1000) };
        self.due = c.input(|i| i.time) + delay as f64 / 1000.;
        c.request_repaint_after(Duration::from_millis(delay));
    }
    pub(super) fn commit(&mut self, c: &Context, d: &mut Doc) {
        if self.owner == Some((d.id, d.b))
            && self.start <= d.b
            && d.text.is_char_boundary(self.start)
        {
            d.a = self.start;
            d.insert(c, &self.words[self.index], 0);
        }
        self.clear()
    }
    pub fn keys(&mut self, c: &Context, d: &mut Doc) -> bool {
        if self.owner.is_none() {
            return false;
        }
        if self.owner != Some((d.id, d.b))
            || (!c.memory(|m| m.has_focus(Id::unique(d.id))) && !self.interacting(c))
        {
            self.clear();
            return false;
        }
        let mut commit = false;
        let handled = c.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                self.clear();
                return true;
            }
            if i.time < self.due {
                return false;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                self.index = (self.index + 1).min(self.words.len() - 1);
                return true;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                self.index = self.index.saturating_sub(1);
                return true;
            }
            commit = i.consume_key(Modifiers::NONE, Key::Tab)
                || i.consume_key(Modifiers::NONE, Key::Enter);
            commit
        });
        if commit {
            self.commit(c, d)
        }
        handled
    }
    pub fn draw(&mut self, ui: &Ui, d: &mut Doc, res: &text_edit::TextEditOutput) {
        let c = ui.ctx();
        if res.response.changed() {
            self.suggest(c, d, false)
        }
        if self.owner.is_none() {
            return;
        }
        if self.owner != Some((d.id, d.b))
            || d.a != d.b
            || (!res.response.has_focus() && !self.interacting(c))
        {
            self.clear();
            return;
        }
        if c.input(|i| i.time) < self.due {
            return;
        }
        if let Some(r) = res.cursor_range {
            self.caret = Some(
                res.galley
                    .pos_from_cursor(r.primary)
                    .translate(res.galley_pos.to_vec2()),
            );
        }
        let Some(caret) = self.caret else { return };
        if self.interacting(c) {
            res.response.request_focus();
        }
        let screen = c.content_rect();
        let height = self.words.len() as f32 * 25. + 44.;
        let pos = pos2(
            caret.left().min(screen.right() - 255.),
            if caret.bottom() + height < screen.bottom() {
                caret.bottom()
            } else {
                caret.top() - height
            },
        );
        let mut chosen = None;
        let area = Area::new(Id::unique("completions"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .movable(false)
            .show(c, |ui| {
                Frame::popup(ui.style())
                    .fill(ui.visuals().window_fill)
                    .show(ui, |ui| {
                        ui.set_width(230.);
                        for (i, word) in self.words.iter().enumerate() {
                            if ui
                                .add_sized(
                                    [230., 22.],
                                    Button::new(RichText::new(word).monospace())
                                        .truncate()
                                        .selected(i == self.index),
                                )
                                .clicked()
                            {
                                chosen = Some(i)
                            }
                        }
                        if ui
                            .button("Definition beside    F12")
                            .on_hover_text(
                                "Look up the highlighted suggestion without inserting it",
                            )
                            .clicked()
                        {
                            self.definition = true;
                        }
                    });
            });
        self.popup = Some(area.response.rect);
        if self.interacting(c) {
            res.response.request_focus();
        }
        if let Some(i) = chosen {
            self.index = i;
            self.commit(c, d);
            res.response.request_focus()
        } else if area.response.clicked_elsewhere() {
            self.clear()
        }
    }
}
