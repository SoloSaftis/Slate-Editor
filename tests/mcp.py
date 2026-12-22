"""End-to-end stdio checks using an isolated config directory and fictional files."""
import json, os, subprocess as sp, sys, tempfile, time
from pathlib import Path

tmp = tempfile.TemporaryDirectory()
root = Path(tmp.name)
env = dict(os.environ, XDG_CONFIG_HOME=str(root / "config"), GIT_CONFIG_NOSYSTEM="1",
           GIT_CONFIG_GLOBAL=os.devnull, GIT_ALLOW_PROTOCOL="file",
           GIT_AUTHOR_NAME="Sol", GIT_AUTHOR_EMAIL="sol@example.org",
           GIT_COMMITTER_NAME="Sol", GIT_COMMITTER_EMAIL="sol@example.org")
app = sp.Popen([sys.argv[1], sys.argv[2] if len(sys.argv)>2 else "--mcp"],
               env=env, text=True, stdin=sp.PIPE, stdout=sp.PIPE)
seen = set()
serial = 0

def rpc(method, **params):
    global serial
    serial += 1
    request = dict(jsonrpc="2.0", method=method, params=params)
    if not method.startswith("notifications/"):
        request["id"] = serial
    print(json.dumps(request), file=app.stdin, flush=True)
    if "id" in request:
        result = json.loads(app.stdout.readline())
        assert result["id"] == serial and "result" in result, result
        return result["result"]

def call(name, fail=False, **args):
    r = rpc("tools/call", name=name, arguments=args)
    assert r["isError"] == fail, (name, args, r)
    if not fail:
        if name == "app_command":
            seen.add(args["command"])
        return json.loads(r["content"][0]["text"])

def cmd(command, **args):
    return call("app_command", command=command, **args)

info = rpc("initialize", protocolVersion="2025-06-18", capabilities={}, clientInfo=dict(name="check",version="1"))
assert info["protocolVersion"] == "2025-06-18"
rpc("notifications/initialized")
assert rpc("ping") == {}
tools = rpc("tools/list")["tools"]
assert len({t["name"] for t in tools}) == len(tools)
assert call("get_state")["version"] == info["serverInfo"]["version"]
catalog = {row["command"] for row in call("list_commands")}
assert catalog == set(next(t for t in tools if t["name"]=="app_command")["inputSchema"]["properties"]["command"]["enum"])
call("app_command", command="invalid", fail=True)
call("get_state", unknown=True, fail=True)
for page in ("User Guide","Keyboard Shortcuts","MCP Server",next(n for n in catalog if n.startswith("About "))):
    assert cmd(page)["help"] == page
    call("dismiss")
call("set_setting",key="scale",value="105")
assert call("list_settings")["scale"] == 105
file = root / "runés.py"
file.write_bytes(b'zeta\r\nalpha\r\n')
call("open",path=str(root))
if "--mcp-window" in sys.argv:
    assert cmd("Open Folder…")["folder_picker"]
    assert not call("dismiss")["folder_picker"]
else:
    cmd("Open Folder…", fail=True)
cmd("Open Folder…",path=str(root))
assert str(file) in [r["path"] for r in call("list_files")]
cmd("Open File…",path=str(file))
call("switch_tab",index=0)
for action in ("Goto Definition","Definition Beside","Find References","Project Symbols…"):
    cmd(action)
    call("dismiss")
cmd("Skip Occurrence")
call("select",start=0,end=0)
call("complete")
cmd("Sort Lines")
assert call("read_text")["text"] == "alpha\nzeta\n"
cmd("Save")
assert file.read_bytes()==b'alpha\r\nzeta\r\n'
cmd("Set Encoding…",value="UTF-8 with BOM")
cmd("Set Line Endings…",value="LF")
copy=root/"copy.py"
cmd("Save As…",path=str(copy))
assert copy.read_bytes().startswith(b'\xef\xbb\xbfalpha\n')
file.write_text("external")
call("save",path=str(file),fail=True)
copy.write_text("other")
call("save",fail=True)
assert copy.read_text()=="other"
cmd("New File")
call("edit",text="écho écho")
call("select",start=1,fail=True)
call("select",start=0,end=5)
cmd("Select All Occurrences")
call("edit",text="snow")
assert call("read_text")["text"]=="snow snow"
cmd("Select All")
assert cmd("Copy")["text"]=="snow snow"
cmd("Cut")
cmd("Paste")
assert call("read_text")["text"]=="snow snow"
call("search",query="snow",replacement="ice",action="Replace All")
assert call("read_text")["text"]=="ice ice"
cmd("Find Next")
cmd("Goto Line…",value="1")
cmd("Select Line")
cmd("Duplicate Line")
cmd("Undo")
assert call("read_text")["text"]=="ice ice"
cmd("Redo")
assert call("read_text")["text"]=="ice ice\nice ice"
cmd("Split into Lines")
cmd("Add Next Occurrence")
cmd("Auto Complete")
cmd("Two Columns")
cmd("Single Column")
cmd("Previous File")
cmd("Next File")
call("set_setting",key="theme",value="Porcelain")
assert call("list_settings")["theme"]=="Porcelain"
for k in call("list_settings")["toggles"]:
    cmd(k)
for name in ["Larger Font","Smaller Font","Reset Font","Reset Panel Sizes"]:
    cmd(name)
for name in ["Find…","Replace…","Find in Files…","Command Palette…","Panel Sizes…","Themes…"]:
    assert cmd(name)["panel"] == name
    call("dismiss")
call("search",query="external",action="Find in Files…")
for i in range(100):
    r=call("project_results")
    if not r["pending"]:
        break
    time.sleep(.01)
assert r["hits"],r
call("dismiss")
cmd("Goto Anything…",path=str(file))
cmd("Close Folder")
cmd("Close File",confirm=True)
cmd("Reopen Closed Tab")
while call("get_state")["tabs"][0]["name"]!="untitled" or len(call("get_state")["tabs"])>1:
    cmd("Close File",confirm=True)
if call("get_state")["tabs"][0]["dirty"]:
    cmd("Close File",confirm=True)
cmd("Exit",confirm=True)
assert not catalog-seen, catalog-seen
app.stdin.close()
assert app.wait(timeout=10)==0
print(info["serverInfo"],len(tools),"tools,",len(seen),"commands,",serial,"messages passed")
