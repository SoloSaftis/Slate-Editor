![Slate Editor](docs/banner.svg)

<p align="center">
  <a href="https://github.com/SoloSaftis/Slate-Editor/releases/latest"><strong>Download v0.6.0</strong></a> ·
  <a href="#install-on-linux">Linux installation</a> ·
  <a href="https://github.com/SoloSaftis/Slate-Editor/issues">Report a bug</a>
</p>

Edit multiple selections, split files side by side and search a project without leaving the keyboard. Slate detects [190 file-associated syntaxes](docs/LANGUAGES.md) and includes [40 new color schemes](docs/THEMES.md).

![Slate Editor running on Linux](docs/preview.png)

*Follow KDE · TypeScript React*

<details>
<summary>See Breeze Light with Python and browse all 40 new palettes</summary>

![Python in Breeze Light](docs/light.png)
![Color scheme gallery](docs/schemes.svg)

</details>

**File → Open Folder** opens a floating folder chooser in the same Slate process. Select a folder and click **Open Folder**, double-click to browse, or use **Ctrl+L** to enter a path. **Alt+Up** goes to the parent and **Esc** cancels. Open File and Save As still use the desktop file chooser.

## Navigate without losing your place

- Ctrl+click a tab or sidebar file, or press Ctrl+Enter in **Goto Anything**, to open it beside your current tab.
- Press F12 on an identifier, or Ctrl+F12 for a split. From autocomplete, F12 or **Definition beside** opens the highlighted declaration alongside your code. Return to the original tab to resume the suggestion.
- Ctrl+Shift+R searches project symbols. Shift+F12 lists whole-word references. Lookup uses declaration patterns in open buffers and the current project. It can miss language-specific forms and include unrelated identifiers with the same name.
- Ctrl+D adds the next match. Ctrl+K followed by Ctrl+D skips the latest match without dropping earlier selections.

![Inspecting a TypeScript definition alongside the caller](docs/definition.png)

## Make Slate your own

In **Preferences → Themes**, choose **Follow KDE** to track desktop colors or pick an installed KDE scheme. **UI size** scales the interface from 85% to 140%. Search the same list for 44 built-in themes. Each choice updates tabs, menus, dialogs, the sidebar and the editing area together.

The minimap uses the document’s actual text layout and syntax colors. Click a location to jump or drag the highlighted viewport to scroll.

Drag the divider between Open Files and Folders, beside the sidebar or minimap, between split panes, or above Themes, Find in Files and command lists. For an exact size, use **View → Panel Sizes**. Double-click a divider to reset it or choose **View → Reset Panel Sizes** to reset all sizes. Narrow windows move extra menu items into **More**.

Use **Ctrl+Shift+T** or **Undo** to reopen the last closed tab, including its in-memory edits. The close animation lasts 80 ms and never delays the action.

Open a file or directory with `slate-editor PATH`. Use `slate-editor --split first.rs second.rs` to compare files. The Fjord palette pairs a navy canvas with a mint cursor.

To make Slate the desktop default for plain text, record the result of `xdg-mime query default text/plain` and run `xdg-mime default slate-editor.desktop text/plain`. Restore the previous desktop ID with the same command.

**Follow KDE** reads the current Plasma color roles from `kdeglobals` and checks for changes every two seconds. The interface uses egui with desktop fonts through Fontconfig when available. Qt widget styles and Plasma effects are separate. Layout, scale and scheme preferences are saved under `$XDG_CONFIG_HOME/slate-editor/interface.ini` (normally `~/.config/slate-editor/interface.ini`).

## Help and automation

Press **F1** to search the built-in guide. **Help → Keyboard Shortcuts** filters the guide to key bindings. **Help → About** shows the version of the running binary.

Open **Help → MCP Server → This window · HTTP** and select **Start server** to control the current window at `http://127.0.0.1:8741/mcp`. **Copy MCP configuration** includes a private session token. Copy again after restarting the server. Use `slate-editor --mcp` for a dedicated session or `slate-editor --mcp-window` to watch the client work in a new window. [Setup, tool examples and permissions](docs/MCP.md)

<details>
<summary>See the searchable user guide</summary>

![Guide in the KDE color scheme](docs/guide.png)

</details>

## Install on Linux

Use a graphical session with OpenGL, X11 or Wayland and a working desktop portal for file dialogs. These instructions build version 0.6.0. Only CachyOS x86-64 was tested locally.

### Arch Linux, CachyOS, EndeavourOS and Manjaro

Install the x86-64 package from [Releases](https://github.com/SoloSaftis/Slate-Editor/releases/latest) with `sudo pacman -U ./slate-editor-0.6.0-1-x86_64.pkg.tar.zst` after checking its SHA256SUMS. For a local build, run the following as a normal user.

```sh
sudo pacman -S --needed base-devel git rust
git clone --branch v0.6.0 --depth 1 https://github.com/SoloSaftis/Slate-Editor.git slate-editor
cd slate-editor/arch
makepkg -si
```

If you already use rustup, keep it and select stable instead of installing the conflicting rust package. Remove with `sudo pacman -R slate-editor`.

### Other distributions

Install the prerequisites for your distribution, then follow the shared build steps below. On a minimal desktop, install a portal backend for your environment as well.

**Ubuntu, Debian, Linux Mint and Pop!_OS**

```sh
sudo apt update
sudo apt install build-essential pkg-config fontconfig git curl libgl1 libx11-6 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 xdg-desktop-portal
```

**Fedora and RHEL derivatives**

```sh
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config fontconfig git curl libglvnd-glx libX11 libxkbcommon libxkbcommon-x11 libwayland-client xdg-desktop-portal
```

**openSUSE Leap and Tumbleweed**

```sh
sudo zypper install gcc gcc-c++ make pkg-config fontconfig git curl libGL1 libX11-6 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 xdg-desktop-portal
```

**Alpine Linux**

```sh
doas apk add build-base pkgconf fontconfig git curl mesa-gl libx11 libxkbcommon libxkbcommon-x11 wayland xdg-desktop-portal
export RUSTFLAGS="-C target-feature=-crt-static"
```

### Build and install for your user

Use current stable Rust from [rustup](https://rustup.rs/). If rustup is already installed, run `rustup update stable`. Run these commands without sudo.

```sh
git clone --branch v0.6.0 --depth 1 https://github.com/SoloSaftis/Slate-Editor.git slate-editor
cd slate-editor
cargo +stable test --locked --release &&
cargo +stable install --locked --path . --root "$HOME/.local" &&
install -Dm644 assets/icon.svg "$HOME/.local/share/icons/hicolor/scalable/apps/slate-editor.svg" &&
install -Dm644 slate-editor.desktop "$HOME/.local/share/applications/slate-editor.desktop"
```

Ensure `~/.local/bin` is in your desktop session's PATH. Sign out and back in after changing PATH. To uninstall, run `cargo uninstall --root "$HOME/.local" slate-editor` and remove `~/.local/share/applications/slate-editor.desktop` and `~/.local/share/icons/hicolor/scalable/apps/slate-editor.svg`.

## Testing

Run `cargo test --release --locked` and `cargo clippy --release --locked --all-targets -- -D warnings`. Tests cover encodings, external edits, repeated saves, symlinks, split panes, search and completion. Live network authentication and other distributions remain unverified.

## License

Slate Editor is made available under the [Functional Source License, Version 1.1, ALv2 Future License](LICENSE.md)
(FSL-1.1-ALv2). You may use, change and share it for anything except a competing commercial product or
service, and each version becomes available under the Apache License 2.0 two years after its release.
Contributions are merged only after the contributor agrees to a contributor licence agreement.
