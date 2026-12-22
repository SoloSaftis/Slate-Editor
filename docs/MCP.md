# Local MCP server

## Control this window

1. Open **Help → MCP Server** or **Preferences → MCP Server**. Choose **This window · HTTP**.
2. The listener is off by default. Choose a free port and click **Start server**. The default address is `http://127.0.0.1:8741/mcp`.
3. **Copy MCP configuration** copies JSON with a `mcpServers` entry for `slate-editor`, the displayed URL, HTTP transport and an Authorization bearer header. Paste it into a trusted desktop client supporting this format. For other formats transfer the URL and header to the corresponding settings. **Copy URL** alone omits the secret.
4. Close the panel. The **MCP on** button takes you back to recent client initialization and tool calls. This stateless Streamable HTTP endpoint accepts JSON POSTs from local desktop clients. It rejects browser Origin headers. Activity is a recent history, not a persistent connection list.
5. Click **Stop server** or quit the app to invalidate the token. Copy a new configuration on each start. Anyone with the token on this computer can use the tools directly on the current workspace. Keep the config out of source control, screenshots and shared clipboard histories.

![MCP settings and example activity](mcp.png)

## Launch a separate session

Choose **Background · stdio** or **New window · stdio** to copy a launch configuration using the installed executable path.

```json
{"mcpServers":{"slate-editor":{"command":"slate-editor","args":["--mcp"]}}}
```

The server speaks newline-delimited JSON-RPC over standard input and output. No HTTP port or background service is enabled. The client starts a separate workspace. Change the argument to `--mcp-window` to launch a visible window owned by the client. Other running windows remain separate. Close the client connection when finished.

Use a trusted client and enable its approval controls. The server runs as your user and has access to your files. Theme and layout changes affect saved preferences. Review actions before authorizing them. Never share credentials in tool arguments.

Start with `list_commands` for descriptions, `get_state` for the active session and `list_settings` for available preferences. Use `set_setting` with a key and string value. Use `dismiss` to clear an open panel or dialog.

## Editing a file

1. Use `open` with a file or folder path. Use `list_files` to inspect a directory and `switch_tab` with a zero-based index to change documents.
2. Call `read_text`. The in-memory text uses LF breaks. Offsets in `select`, `edit` and search results count UTF-8 bytes, with the end excluded. A caret between characters uses equal offsets.
3. Use `edit` with `{"start":0,"end":0,"text":"# Notes\n"}` to insert a heading. Omitting offsets edits the current selections. `complete` lists suggestions and accepts a zero-based index.
4. Use `search` with `query`, optional `case` and `regex`, and the action `Find Next`, `Previous`, `Replace`, `Replace All` or `Find in Files…`. For project searches, poll `project_results` until `pending` is false. Replacements require `replacement`.
5. Review the text, then use `save`. For a new tab, supply a path. An existing different destination requires `overwrite: true`. If the original file changed externally, save a separate copy.

For `app_command`, send the exact command label including the ellipsis. Open and Save As commands take `path`. In a visible session, omit `path` from Open Folder… to let the user choose a folder in Slate’s floating window. Check `folder_picker` in `get_state` until the chooser closes. Goto Line, Set Encoding and Set Line Endings take a string `value`. Copy and Cut return text. Paste takes `value` or the session’s last copied text. Closing a dirty tab with `confirm: true` discards its edits. Exit requires confirmation and clean tabs. End a headless session by closing stdin. Save first.

Use `set_setting` with a string key and value. For example, `{"key":"theme","value":"Porcelain"}` or `{"key":"split_ratio","value":"0.6"}`. Use names from `list_settings` for themes, toggles and sizes. Theme and layout choices persist.

Pass `beside: true` with `open` to show another file beside the current document. Use `app_command` for Goto Definition, Definition Beside, Project Symbols…, Find References or Skip Occurrence. Symbol and reference pickers require a visible window for interactive selection.

## Testing

Run `cargo test --locked`, `cargo build --release --locked` and `python3 tests/mcp.py target/release/slate-editor` from the repository root. Append `--mcp-window` for a desktop test. Tests use temporary projects and configuration files.
