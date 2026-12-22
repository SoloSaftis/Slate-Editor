use super::*;
use crate::mcp::{Reply, catalog, confirm, index, need, tool};
use serde_json::{Value as V, json};
pub fn session() -> Editor {
    let mut e = Editor::new(None);
    e.appearance = Appearance::load();
    e.sizes = panes::Sizes::load();
    e.saved_sizes = e.sizes;
    e.persist_appearance = true;
    e
}
pub fn tools() -> Vec<V> {
    let s = json!({"type":"string"});
    let n = json!({"type":"integer","minimum":0});
    let b = json!({"type":"boolean"});
    vec![
        tool(
            "app_command",
            "Run a Slate menu command by exact name. Supply path for open/save as (omit for interactive Open Folder… in --mcp-window), value for Paste, line number, encoding or line endings. Close File with unsaved edits and Exit require confirm. Use search for Find and Replace.",
            json!({"command":{"type":"string","enum":catalog()},"path":s,"beside":b,"value":s,"confirm":b,"overwrite":b}),
            &["command"],
        ),
        tool(
            "open",
            "Open a text file or project directory. Existing tabs keep unsaved edits.",
            json!({"path":s,"beside":b}),
            &["path"],
        ),
        tool(
            "list_files",
            "List one directory in the project tree. Defaults to the open folder.",
            json!({"path":s}),
            &[],
        ),
        tool(
            "switch_tab",
            "Activate a zero-based tab index from get_state.",
            json!({"index":n}),
            &["index"],
        ),
        tool(
            "read_text",
            "Read active text and selection. Optional offsets are zero-based UTF-8 bytes, end exclusive.",
            json!({"start":n,"end":n}),
            &[],
        ),
        tool(
            "select",
            "Select a UTF-8 byte range or place the caret at start.",
            json!({"start":n,"end":n}),
            &["start"],
        ),
        tool(
            "edit",
            "Replace an explicit UTF-8 byte range, or type at all current selections. Omit end to insert at start.",
            json!({"start":n,"end":n,"text":s}),
            &["text"],
        ),
        tool(
            "save",
            "Save the active tab or save as path. An existing different destination requires overwrite=true. Changed files are protected.",
            json!({"path":s,"overwrite":b}),
            &[],
        ),
        tool(
            "search",
            "Find next, previous, replace one selected match, replace all or start a project search. Poll project_results for matches.",
            json!({"query":s,"regex":b,"case":b,"replacement":s,"action":{"type":"string","enum":["Find Next","Previous","Replace","Replace All","Find in Files…"]}}),
            &["query"],
        ),
        tool(
            "project_results",
            "Read project matches, or stop the active search.",
            json!({"stop":b}),
            &[],
        ),
        tool(
            "complete",
            "List completion suggestions or insert a zero-based suggestion at the current caret.",
            json!({"index":n}),
            &[],
        ),
        tool(
            "dismiss",
            "Close the current help page or panel, or cancel the pending save prompt.",
            json!({}),
            &[],
        ),
    ]
}
fn bounds(text: &str, a: &V, read: bool) -> Result<(usize, usize), String> {
    let start = if a.get("start").is_some() {
        index(a, "start")?
    } else {
        0
    };
    let end = if a.get("end").is_some() {
        index(a, "end")?
    } else if read {
        text.len()
    } else {
        start
    };
    if start > end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return Err("Invalid UTF-8 byte range".into());
    }
    Ok((start, end))
}
fn settings(e: &mut Editor) -> V {
    let mut sizes = json!({});
    for (k, v) in e.sizes.fields() {
        sizes[k] = json!(*v);
    }
    let mut themes = kde::choices().into_iter().map(|r| r.1).collect::<Vec<_>>();
    themes.extend(
        appearance::SCHEMES[..appearance::KDE]
            .iter()
            .map(|s| s.to_string()),
    );
    let theme = if e.appearance.scheme == appearance::KDE {
        kde::get("scheme")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Follow KDE".into())
    } else {
        appearance::SCHEMES[e.appearance.scheme].into()
    };
    json!({"theme":theme,"choices":themes,"scale":kde::scale(),"tab":e.tab,"panels":sizes,"toggles":{"Side Bar":e.side,"Minimap":e.map,"Show Tabs":e.show_tabs,"Scroll Tabs":e.scroll_tabs,"Show Full Path":e.full_path,"Word Wrap":e.wrap.unwrap_or_else(||rules::wraps(e.docs[e.i].lang())),"Line Numbers":e.numbers,"Show Encoding":e.show_encoding,"Show Line Endings":e.show_endings,"Indent Guides":e.guides,"Solid Guides":e.solid_guides,"Show Selected Spaces":e.whitespace&2!=0,"Show Selected Tabs":e.whitespace&1!=0,"Underline Matching Brackets":e.brackets,"Indent Using Spaces":e.spaces,"Auto Indent":e.indent,"Match Brackets":e.pairs},"font_size":e.size})
}
fn setting(e: &mut Editor, c: &Context, a: &V) -> Reply {
    let key = need(a, "key")?;
    let value = need(a, "value")?;
    match key {
        "theme" => {
            if let Some((key, _, _)) = kde::choices()
                .into_iter()
                .find(|(k, n, _)| n == value || k == value)
            {
                kde::set("scheme", key);
                e.appearance = Appearance::default();
            } else {
                e.appearance.scheme = appearance::SCHEMES
                    .iter()
                    .position(|n| *n == value)
                    .ok_or("Unknown theme")?;
                if value == "Automatic" {
                    kde::set("scheme", "");
                }
            }
            e.appearance.persist().map_err(|e| e.to_string())?;
        }
        "scale" => {
            let n = value
                .parse::<u16>()
                .ok()
                .filter(|v| (85..=140).contains(v))
                .ok_or("Scale must be 85–140")?;
            kde::set("scale", n);
            c.set_zoom_factor(n as f32 / 100.);
        }
        "tab" => {
            e.tab = value
                .parse()
                .ok()
                .filter(|n| matches!(n, 2 | 4 | 8))
                .ok_or("Tab size must be 2, 4 or 8")?
        }
        "font_size" => {
            e.size = value
                .parse()
                .ok()
                .filter(|v| (8.0..=60.).contains(v))
                .ok_or("Font size must be 8–60")?
        }
        _ if settings(e)["toggles"][key].is_boolean() => {
            let requested = value
                .parse::<bool>()
                .map_err(|_| "Expected true or false")?;
            if settings(e)["toggles"][key] != requested {
                e.action(c, key);
            }
        }
        _ => {
            let (_, slot) = e
                .sizes
                .fields()
                .into_iter()
                .find(|(k, _)| *k == key)
                .ok_or("Unknown setting")?;
            let range = if key == "split_ratio" {
                0.1..=0.9
            } else {
                1.0..=8192.
            };
            *slot = value
                .parse()
                .ok()
                .filter(|n| range.contains(n))
                .ok_or("Invalid panel dimension")?;
            e.sizes.save_changes(&mut e.saved_sizes);
        }
    }
    Ok(settings(e))
}
fn state(e: &Editor) -> V {
    let d = &e.docs[e.i];
    json!({"version":env!("CARGO_PKG_VERSION"),"project":e.root,"folder_picker":e.picker.is_some(),"tabs":e.docs.iter().map(|d|json!({"path":d.path,"name":d.name(),"dirty":d.dirty()})).collect::<Vec<_>>(),"index":e.i,"language":d.lang(),"encoding":d.encoding.label(),"lineEnding":d.force_ending.map(|i|formats::NAMES[i]),"start":d.range().start,"end":d.range().end,"bytes":d.text.len(),"extra":d.extra.iter().map(|r|[r.start,r.end]).collect::<Vec<_>>(),"panel":e.panel,"help":e.help.page,"status":e.msg,"split":e.panes.is_some(),"closing":e.closing.is_some()})
}
pub fn dispatch(e: &mut Editor, c: &Context, name: &str, a: &V) -> Reply {
    let cmd = if name == "app_command" {
        need(a, "command")?
    } else {
        name
    };
    let path = || need(a, "path").map(PathBuf::from);
    if cmd == "get_state" {
        return Ok(state(e));
    }
    if cmd == "dismiss" {
        e.lookup.pattern = None;
        e.picker = None;
        e.closing = None;
        e.help.page.clear();
        e.panel.clear();
        e.project.stop();
        e.completion.clear();
        e.focus = true;
        return Ok(state(e));
    }
    if e.closing.is_some() {
        return Err("Finish the close prompt or call dismiss".into());
    }
    let d = &mut e.docs[e.i];
    // Machine edits arrive faster than the normal typing debounce.
    if matches!(
        cmd,
        "edit" | "Paste" | "Cut" | "Duplicate Line" | "Sort Lines"
    ) || (cmd == "complete" && a.get("index").is_some())
        || (cmd == "search" && matches!(a["action"].as_str(), Some("Replace" | "Replace All")))
    {
        let id = Id::unique(d.id);
        let mut st = TextEdit::load_state(c, id).unwrap_or_default();
        let mut history = st.undoer();
        history.add_undo(&(
            CCursorRange::two(
                CCursor::new(d.text[..d.a].chars().count()),
                CCursor::new(d.text[..d.b].chars().count()),
            ),
            d.text.clone(),
        ));
        st.set_undoer(history);
        st.store(c, id);
    }
    match cmd {
        "list_settings" => return Ok(settings(e)),
        "set_setting" => return setting(e, c, a),
        "Open Folder…" if a.get("path").is_none() && !c.embed_viewports() => e.browse(c, false),
        "open" | "Open File…" | "Open Folder…" | "Goto Anything…" => {
            let from = e.docs[e.i].id;
            e.try_open(path()?).map_err(|e| e.to_string())?;
            if a["beside"] == true {
                e.beside(from)
            }
        }
        "save" | "Save" | "Save As…" => {
            let p = if a.get("path").is_some() || cmd == "Save As…" {
                path()?
            } else {
                d.path.clone().ok_or("Choose a path first")?
            };
            e.write_tab(p, false, a["overwrite"] == true)
                .map_err(|e| e.to_string())?;
        }
        "list_files" => {
            let dir = path().or_else(|_| e.root.clone().ok_or("Open a folder first"))?;
            return Ok(V::Array(
                fs::read_dir(dir)
                    .map_err(|e| e.to_string())?
                    .flatten()
                    .map(|item| json!({"path":item.path(),"directory":item.path().is_dir()}))
                    .collect(),
            ));
        }
        "switch_tab" => {
            let i = index(a, "index")?;
            if i >= e.docs.len() {
                return Err("No such tab".into());
            }
            e.i = i;
            e.focus = true;
        }
        "read_text" => {
            let (start, end) = bounds(&d.text, a, true)?;
            return Ok(
                json!({"text":&d.text[start..end],"selection":&d.text[d.range()],"start":d.range().start,"end":d.range().end}),
            );
        }
        "select" | "edit" | "Paste" => {
            if cmd == "select" || a.get("start").is_some() {
                let (start, end) = bounds(&d.text, a, false)?;
                d.select(c, start, end);
            } else if a.get("end").is_some() {
                return Err("Provide start with end".into());
            }
            if cmd != "select" {
                let text = if cmd == "Paste" {
                    a["value"].as_str().unwrap_or(&e.clip)
                } else {
                    need(a, "text")?
                };
                d.replace_many(c, &formats::normalize(text).0, None);
            }
            e.jump = true;
            e.focus = true;
        }
        "Copy" | "Cut" => {
            let mut ranges = d.extra.clone();
            ranges.push(d.range());
            ranges.sort_by_key(|r| r.start);
            e.clip = ranges
                .into_iter()
                .map(|r| &d.text[r])
                .collect::<Vec<_>>()
                .join("\n");
            c.copy_text(e.clip.clone());
            if cmd == "Cut" {
                d.replace_many(c, "", None);
            }
            return Ok(json!({"text":e.clip}));
        }
        "Close File" => {
            if d.dirty() {
                confirm(a)?;
            }
            e.remove_tab(c, e.i);
        }
        "Exit" => {
            confirm(a)?;
            if e.docs.iter().any(Doc::dirty) {
                return Err("Save or close unsaved tabs first".into());
            }
            e.exit_from(c, 0);
        }
        "Set Encoding…" => {
            let value = need(a, "value")?;
            d.encoding = [
                Encoding::Utf8,
                Encoding::Bom,
                Encoding::Le,
                Encoding::Be,
                Encoding::Western,
            ]
            .into_iter()
            .find(|e| e.label() == value)
            .ok_or(
                "Use UTF-8, UTF-8 with BOM, UTF-16 LE with BOM, UTF-16 BE with BOM or Windows-1252",
            )?;
        }
        "Set Line Endings…" => {
            let value = need(a, "value")?;
            d.force_ending = if value == "Preserve" {
                None
            } else {
                Some(
                    formats::NAMES
                        .iter()
                        .position(|n| *n == value)
                        .ok_or("Use Preserve, LF, CRLF, LFCR or CR")?,
                )
            };
        }
        "Goto Line…" => {
            let v = need(a, "value")?;
            v.parse::<usize>().map_err(|_| "Enter a line number")?;
            e.q = v.into();
            e.action(c, "Go");
        }
        "search" => {
            e.q = need(a, "query")?.into();
            e.case = a["case"] == true;
            e.rx = a["regex"] == true;
            let re = e.pattern().ok_or("Invalid or empty query")?;
            let action = a["action"].as_str().unwrap_or("Find Next");
            if action == "Find in Files…" {
                e.panel = action.into();
                e.project.run(c, re, e.root.clone(), &e.docs);
                return Ok(e.project.snapshot());
            }
            if action.starts_with("Replace") {
                e.repl = need(a, "replacement")?.into();
            }
            e.action(c, action);
        }
        "project_results" => {
            if a["stop"] == true {
                e.project.stop();
            }
            return Ok(e.project.snapshot());
        }
        "complete" | "Auto Complete" => {
            e.completion.suggest(c, d, true);
            if a.get("index").is_none() {
                return Ok(json!(e.completion.words));
            }
            let n = index(a, "index")?;
            if n >= e.completion.words.len() {
                return Err("No such suggestion".into());
            }
            e.completion.index = n;
            e.completion.commit(c, d);
        }
        _ => e.action(c, cmd),
    }
    Ok(state(e))
}
