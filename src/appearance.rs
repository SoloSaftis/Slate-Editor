use super::*;
use Color32 as C;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub(super) scheme: usize,
}
pub(super) const KDE: usize = 44;
impl Default for Appearance {
    fn default() -> Self {
        Self { scheme: KDE }
    }
}
pub(super) const SCHEMES: [&str; 45] = [
    "Fjord",
    "Automatic",
    "Porcelain",
    "Orchard",
    "C/C++ Dark",
    "PowerShell ISE",
    "GitHub Dark",
    "One Dark Pro",
    "Dracula",
    "Atom One Dark",
    "Material Ocean",
    "Ayu Mirage",
    "Monokai Pro",
    "Winter Is Coming",
    "Night Owl",
    "Tokyo Night",
    "One Monokai",
    "Palenight",
    "SynthWave '84",
    "Shades of Purple",
    "Cobalt2",
    "Andromeda",
    "Talhaouy",
    "Bearded Arc",
    "Material Lighter",
    "1337",
    "Markdown Paper",
    "10% Too Dull",
    "Ayu Light",
    "Spacegray",
    "3024 Night",
    "Neon",
    "Seti",
    "Predawn",
    "BlackBird",
    "Boxy Yesterday",
    "Agila",
    "Materialize",
    "Dracula Dusk",
    "Tomorrow Night",
    "Base16 Default",
    "Monokai Extended",
    "Dayle Rees Peacock",
    "Solarized Light",
    "KDE",
];
// Background, text, keywords, strings, functions, numbers and caret.
const COLORS: [[u32; 7]; 40] = [
    [
        0x1e1e1e, 0xd4d4d4, 0x569cd6, 0xce9178, 0xdcdcaa, 0xb5cea8, 0x4ec9b0,
    ],
    [
        0x012456, 0xf5f5f5, 0x71d5ff, 0x99f7df, 0xffe478, 0xb4d9ff, 0xffbff6,
    ],
    [
        0x0d1117, 0xe6edf3, 0xff7b72, 0xa5d6ff, 0xd2a8ff, 0x79c0ff, 0x7ee787,
    ],
    [
        0x282c34, 0xabb2bf, 0xc678dd, 0x98c379, 0x61afef, 0xd19a66, 0xe5c07b,
    ],
    [
        0x282a36, 0xf8f8f2, 0xff79c6, 0xf1fa8c, 0x50fa7b, 0xbd93f9, 0x8be9fd,
    ],
    [
        0x21252b, 0xc8ced8, 0xc792e4, 0xa6d388, 0x72bcff, 0xe4a76e, 0x62c8d6,
    ],
    [
        0x0f111a, 0xd0d9f0, 0xc792ea, 0xc3e88d, 0x82aaff, 0xf78c6c, 0x89ddff,
    ],
    [
        0x1f2430, 0xcccac2, 0xffad66, 0xd5ff80, 0xffd173, 0xdfbfff, 0x73d0ff,
    ],
    [
        0x2d2a2e, 0xfcfaf3, 0xff6188, 0xffd866, 0xa9dc76, 0xab9df2, 0x78dce8,
    ],
    [
        0x011627, 0xd6deeb, 0x80aaff, 0x9ccc65, 0x82aaff, 0xf78c6c, 0x7fdbca,
    ],
    [
        0x011627, 0xd6deeb, 0xc792ea, 0xecc48d, 0x82aaff, 0xf78c6c, 0x7fdbca,
    ],
    [
        0x1a1b26, 0xc0caf5, 0xbb9af7, 0x9ece6a, 0x7aa2f7, 0xff9e64, 0x7dcfff,
    ],
    [
        0x282c34, 0xdcdfe4, 0xe06c75, 0xe5c07b, 0x98c379, 0xc678dd, 0x56b6c2,
    ],
    [
        0x292d3e, 0xc8d3f5, 0xc792ea, 0xc3e88d, 0x82aaff, 0xf78c6c, 0x89ddff,
    ],
    [
        0x262335, 0xffffff, 0xff7edb, 0xf97eaa, 0x36f9f6, 0xfede5d, 0x72f1b8,
    ],
    [
        0x2d2b55, 0xfffeff, 0xff9d00, 0xa5ff90, 0xfad000, 0xff628c, 0x9effff,
    ],
    [
        0x193549, 0xffffff, 0xff9d00, 0xa5ff90, 0xffc600, 0xff628c, 0x80ffbb,
    ],
    [
        0x23262e, 0xe1e3e4, 0xc74ded, 0x96e072, 0x00e8c6, 0xf39c12, 0xffe66d,
    ],
    [
        0x181a21, 0xe1e8f0, 0xfe81c4, 0x9ee493, 0x82cfff, 0xfab387, 0x9df5ed,
    ],
    [
        0x1c2433, 0xd4e2f4, 0xeaa6fa, 0xa0e8af, 0x77cafd, 0xf0bb76, 0x53e9c1,
    ],
    [
        0xfafafa, 0x334457, 0x8842af, 0x42751d, 0x2958ae, 0xac451b, 0x007782,
    ],
    [
        0x191919, 0xf8f8f2, 0xff5e7a, 0xe6db74, 0x66d9ef, 0xae81ff, 0xa6e22e,
    ],
    [
        0xf6f4ef, 0x363838, 0x8651a4, 0x306940, 0x135e91, 0x9f4717, 0x006b6b,
    ],
    [
        0x252526, 0xd8d8d8, 0xf77f98, 0xb8e986, 0x7ad4ff, 0xe7adff, 0xffb870,
    ],
    [
        0xfafafa, 0x575f66, 0xb76100, 0x508000, 0x9a6400, 0x8059ae, 0x007e98,
    ],
    [
        0x2b303b, 0xc0c5ce, 0xb48ead, 0xa3be8c, 0x8fa1b3, 0xd08770, 0x96b5b4,
    ],
    [
        0x090300, 0xd6d5d4, 0xa16a94, 0x01a252, 0x01a0e4, 0xe8bbd0, 0xb5e4f4,
    ],
    [
        0x171829, 0xe0dbff, 0xff94dc, 0xc5f780, 0x62dbff, 0xffb089, 0xb297ff,
    ],
    [
        0x151718, 0xd4d7d6, 0xcc85d9, 0xa6e22e, 0x55b5db, 0xffa35c, 0xe6cd69,
    ],
    [
        0x282828, 0xf1f1f1, 0xf18260, 0xb4d273, 0x6c99bb, 0xb05279, 0xffb36b,
    ],
    [
        0x101010, 0xe8e8e8, 0xff8686, 0xa9dc76, 0x8dd8ff, 0xd1acff, 0xffd278,
    ],
    [
        0x252931, 0xcfd5df, 0xcc99cd, 0x99cc99, 0x6699cc, 0xf99157, 0x66cccc,
    ],
    [
        0x293134, 0xe0e2e4, 0xf99157, 0xa1e880, 0x71c6eb, 0xc9a2ff, 0xf9e27d,
    ],
    [
        0x263238, 0xe0e7eb, 0xc792ea, 0xc3e88d, 0x82aaff, 0xf78c6c, 0x89ddff,
    ],
    [
        0x20212c, 0xf8f8f2, 0xff92d0, 0xf1fa8c, 0x69ff94, 0xbd93f9, 0x8be9fd,
    ],
    [
        0x1d1f21, 0xc5c8c6, 0xb294bb, 0xb5bd68, 0x81a2be, 0xde935f, 0x8abeb7,
    ],
    [
        0x181818, 0xd8d8d8, 0xba8baf, 0xa1b56c, 0x7cafc2, 0xdc9656, 0x86c1b9,
    ],
    [
        0x272822, 0xf8f8f2, 0xff4686, 0xe6db74, 0xa6e22e, 0xae81ff, 0x66d9ef,
    ],
    [
        0x2b303b, 0xede0ce, 0xf92672, 0x98e024, 0x51cece, 0xffb454, 0xffd485,
    ],
    [
        0xfdf6e3, 0x586e75, 0x657800, 0x067b73, 0x176fa5, 0xb04b16, 0x6866ad,
    ],
];
fn unpack(v: u32) -> C {
    C::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bar: C,
    pub side: C,
    pub label: C,
    pub quiet: C,
    pub accent: C,
    pub bg: C,
    pub fg: C,
    pub muted: C,
    pub caret: C,
    pub selection: C,
    pub string: C,
    pub number: C,
    pub function: C,
    pub keyword: C,
    pub guide: C,
    pub dark: bool,
}
impl Appearance {
    pub fn resolve(self, system: bool) -> Palette {
        let desktop = kde::palette();
        let scheme = match self.scheme {
            1 if !system => 2,
            1 => 0,
            n => n,
        };
        let dark = scheme != 2;
        let rgb = C::from_rgb;
        let mut p = Palette {
            dark,
            bar: desktop.window,
            side: desktop.header,
            label: desktop.text,
            quiet: desktop.muted,
            accent: desktop.accent,
            bg: BG,
            fg: FG,
            muted: rgb(166, 172, 185),
            caret: GOLD,
            selection: rgb(33, 90, 105),
            string: rgb(245, 198, 131),
            number: GOLD,
            function: rgb(118, 191, 255),
            keyword: rgb(205, 164, 255),
            guide: C::from_white_alpha(48),
        };
        if scheme == KDE {
            p.dark = desktop.dark;
            p.bg = desktop.view;
            p.fg = desktop.text;
            p.selection = p.bg.lerp_to_gamma(desktop.selection, 0.35);
            p.guide = p.bg.lerp_to_gamma(p.fg, 0.20);
            // Keep KDE semantic colors distinguishable on low-contrast schemes.
            let ink = |color: C| {
                let mut ink = color;
                for _ in 0..8 {
                    let a = Rgba::from(ink).intensity();
                    let b = Rgba::from(desktop.view).intensity();
                    if (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5 {
                        break;
                    }
                    ink = ink.lerp_to_gamma(desktop.text, 0.22);
                }
                ink
            };
            p.muted = ink(desktop.muted);
            p.keyword = ink(desktop.link);
            p.string = ink(desktop.positive);
            p.function = ink(desktop.accent);
            p.number = ink(desktop.negative);
            p.caret = ink(desktop.accent);
            return p;
        }
        if scheme == 2 {
            p.bg = rgb(252, 253, 253);
            p.fg = C::from_gray(51);
            p.caret = rgb(118, 191, 255);
            p.muted = C::from_gray(138);
            p.guide = C::from_black_alpha(48);
            p.selection = rgb(214, 226, 237);
            p.keyword = rgb(152, 85, 152);
            p.number = rgb(178, 98, 15);
            p.function = rgb(30, 119, 119);
            p.string = rgb(63, 132, 57);
        } else if scheme == 3 {
            p.bg = rgb(40, 41, 35);
            p.fg = rgb(248, 248, 242);
            p.caret = rgb(248, 248, 241);
            p.muted = rgb(147, 142, 117);
            p.selection = rgb(69, 68, 58);
            p.keyword = rgb(249, 36, 114);
            p.string = rgb(230, 219, 116);
            p.number = rgb(174, 129, 255);
            p.function = rgb(166, 226, 46);
        }
        if scheme >= 4 {
            [
                p.bg, p.fg, p.keyword, p.string, p.function, p.number, p.caret,
            ] = COLORS[scheme - 4].map(unpack);
            let dim = p.bg.r() < 128;
            p.muted = p.bg.lerp_to_gamma(p.fg, 0.67);
            p.selection = p.bg.lerp_to_gamma(p.function, 0.31);
            p.guide = if dim {
                C::from_white_alpha(48)
            } else {
                C::from_black_alpha(48)
            };
            p.dark = dim;
        }
        p.bar = p.bg.lerp_to_gamma(p.fg, if p.dark { 0.075 } else { 0.06 });
        p.side = p.bg.lerp_to_gamma(p.fg, 0.035);
        p.label = p.fg;
        p.quiet = p.bg.lerp_to_gamma(p.fg, 0.72);
        p.accent = p.function;
        p
    }
    pub fn widgets(self, desktop: kde::Palette) -> kde::Palette {
        if self.scheme == KDE {
            return desktop;
        }
        let p = self.resolve(desktop.dark);
        kde::Palette {
            window: p.bar,
            view: p.bg,
            header: p.side,
            text: p.fg,
            muted: p.quiet,
            button: p.bg.lerp_to_gamma(p.fg, 0.12),
            button_text: p.fg,
            selection: p.bg.lerp_to_gamma(p.accent, 0.32),
            selected_text: p.fg,
            accent: p.accent,
            hover: p.bg.lerp_to_gamma(p.accent, 0.25),
            alternate: p.side,
            positive: p.string,
            negative: p.number,
            link: p.keyword,
            dark: p.dark,
        }
    }
    pub fn palette(self) -> Palette {
        self.resolve(kde::palette().dark)
    }
    fn path() -> Option<PathBuf> {
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|p| Path::new(p).is_absolute())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))?;
        Some(root.join("slate-editor/appearance"))
    }
    pub fn load() -> Self {
        let text = Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();
        Self::parse(&text)
    }
    fn parse(text: &str) -> Self {
        // Older files store a separate window mode first. Only the scheme matters now.
        let mut lines = text.lines();
        let first = lines.next();
        let scheme = lines
            .next()
            .or(first)
            .and_then(|n| SCHEMES.iter().position(|&s| s == n))
            .unwrap_or(KDE);
        Self { scheme }
    }
    pub(super) fn persist(self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("No settings folder"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        let previous = fs::read(&path).ok();
        storage::save(
            &path,
            format!("Automatic\n{}\n", SCHEMES[self.scheme]).as_bytes(),
            previous.as_deref(),
        )
    }
}
impl Editor {
    pub fn appearance_panel(&mut self, ui: &mut Ui) {
        let before = self.appearance;
        let close = ui
            .horizontal_wrapped(|ui| {
                ui.strong("Themes");
                ui.add(
                    TextEdit::singleline(&mut self.theme_filter)
                        .hint_text("Filter themes")
                        .desired_width(160.),
                );
                if !self.theme_filter.is_empty() && ui.button("Clear").clicked() {
                    self.theme_filter.clear();
                }
                kde::preferences(ui);
                ui.button("Done").clicked()
            })
            .inner;
        let query = self.theme_filter.trim().to_lowercase();
        let choices = kde::choices();
        let current = kde::get("scheme")
            .filter(|key| choices.iter().any(|r| &r.0 == key))
            .unwrap_or_default();
        let desktop = kde::palette();
        let rows = choices
            .into_iter()
            .map(|(key, name, p)| (KDE, key, name, "KDE", p))
            .chain((0..KDE).map(|i| {
                let group = match i {
                    0..4 => "Slate",
                    4..24 => "VS Code",
                    _ => "Classic",
                };
                (
                    i,
                    String::new(),
                    SCHEMES[i].into(),
                    group,
                    Appearance { scheme: i }.widgets(desktop),
                )
            }));
        ScrollArea::vertical()
            .id_salt(("themes", &query))
            .min_scrolled_height(0.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                let mut found = false;
                for (i, key, name, group, p) in rows {
                    if !name.to_lowercase().contains(&query)
                        && !group.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    found = true;
                    let swatch = IdSalt::new("swatch");
                    let active = self.appearance.scheme == i && (i != KDE || key == current);
                    let row =
                        Button::selectable(active, (Atom::custom(swatch, vec2(58., 20.)), name))
                            .right_text(group)
                            .min_size(vec2(ui.available_width(), 32.))
                            .atom_ui(ui);
                    if let Some(r) = row.rect(swatch) {
                        ui.painter().rect_filled(r, 3, p.view);
                        for (j, col) in [p.link, p.positive, p.accent, p.negative]
                            .into_iter()
                            .enumerate()
                        {
                            ui.painter().circle_filled(
                                r.left_center() + vec2(10. + j as f32 * 13., 0.),
                                4.,
                                col,
                            );
                        }
                    }
                    if clicked_inside(&row.response) {
                        self.appearance.scheme = i;
                        if i == KDE || i == 1 {
                            kde::set("scheme", key);
                        }
                        ui.ctx().request_repaint();
                    }
                }
                if !found {
                    ui.label("No matching themes");
                }
            });
        if before != self.appearance {
            if self.persist_appearance && self.appearance.persist().is_err() {
                self.msg = "Appearance changed for this session only".into()
            }
            ui.ctx().request_repaint();
        }
        if close {
            self.panel.clear();
            self.focus = true
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unified_themes() {
        let auto = Appearance { scheme: 1 };
        assert_eq!(auto.resolve(false), Appearance { scheme: 2 }.resolve(true));
        assert_eq!(auto.resolve(true), Appearance { scheme: 0 }.resolve(false));
        for (scheme, name) in SCHEMES.iter().enumerate() {
            let theme = Appearance { scheme };
            for mode in ["Light", "Dark", "Automatic"] {
                assert_eq!(Appearance::parse(&format!("{mode}\n{name}\n")), theme);
            }
            if scheme != 1 {
                assert_eq!(theme.resolve(false), theme.resolve(true));
            }
        }
    }
    #[test]
    fn desktop_is_default_and_preserves_editor_overrides() {
        let desktop = kde::palette();
        assert_eq!(Appearance::parse(""), Appearance::default());
        assert_eq!(
            Appearance::parse("Automatic\nKDE\n").palette().bg,
            desktop.view
        );
        let custom = Appearance::parse("Automatic\nAtom One Dark\n").palette();
        assert_eq!(custom.bar, Appearance { scheme: 9 }.widgets(desktop).window);
        assert_eq!(custom.label, custom.fg);
        assert_eq!(custom.bg, unpack(COLORS[5][0]));
    }
    #[test]
    fn compact_corners_across_themes() {
        let ctx = Context::default();
        style(&ctx);
        let style = ctx.global_style();
        let w = &style.visuals.widgets;
        for state in [
            &w.inactive,
            &w.hovered,
            &w.active,
            &w.open,
            &w.noninteractive,
        ] {
            assert_eq!(state.corner_radius, CornerRadius::same(3));
        }
        assert_eq!(style.visuals.menu_corner_radius, CornerRadius::same(4));
    }
    #[test]
    fn catalog() {
        let mut seen = std::collections::HashSet::new();
        for (scheme, name) in SCHEMES.iter().enumerate() {
            assert!(seen.insert(name));
            let p = Appearance { scheme }.resolve(true);
            assert_ne!(p.fg, p.bg);
            if scheme != KDE {
                assert_eq!(p.dark, p.bg.r() < 128);
            }
        }
    }
    #[test]
    fn preview() {
        let dir = tempfile::tempdir().unwrap();
        for (i, scheme) in [2, 3, 0].into_iter().enumerate() {
            let ctx = Context::default();
            let mut app = Editor::new(None);
            app.appearance = Appearance { scheme };
            app.open("src/appearance.rs".into());
            app.panel = "Themes…".into();
            offscreen::render(
                ctx,
                app,
                dir.path()
                    .join(format!("palette-{i}.png"))
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
}
