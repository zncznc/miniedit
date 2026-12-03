"""
End-to-end acceptance tests for MiniEdit Agent-Driven GUI Protocol.
Covers all 5 criteria from D:\\REA\\agent驱动GUI协议-规格.md §8 over real MCP stdio + JSON-line socket.
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from host_bridge import JsonLineBridgeServer, MiniEditHostState


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def mcp_rpc(proc: subprocess.Popen[str], req_id: int, method: str, params: dict | None = None) -> dict:
    payload = {"jsonrpc": "2.0", "id": req_id, "method": method, "params": params or {}}
    assert proc.stdin and proc.stdout
    proc.stdin.write(json.dumps(payload, ensure_ascii=False) + "\n")
    proc.stdin.flush()
    line = proc.stdout.readline()
    return json.loads(line)


def call_tool(proc: subprocess.Popen[str], req_id: int, name: str, arguments: dict | None = None) -> dict:
    resp = mcp_rpc(proc, req_id, "tools/call", {"name": name, "arguments": arguments or {}})
    return resp["result"]


def run_all() -> None:
    state = MiniEditHostState()
    bridge = JsonLineBridgeServer(state)
    bridge.start()

    with tempfile.TemporaryDirectory(prefix="miniedit-bridge-test-") as td:
        sample = Path(td) / "demo.py"
        sample.write_text("def greet():\n    return 'hello'\n", encoding="utf-8")
        orig_sha = sha256_file(sample)

        env = os.environ.copy()
        env["MINIEDIT_BRIDGE"] = bridge.bridge_uri
        env["MINIEDIT_AGENT"] = "Antigravity"
        env["MINIEDIT_CHAT"] = "chat_test_01"

        proc = subprocess.Popen(
            [sys.executable, str(Path(__file__).parent / "mcp_server.py")],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            env=env,
        )
        try:
            # 0. MCP handshake & tools/list
            init = mcp_rpc(proc, 1, "initialize", {})
            assert init["result"]["serverInfo"]["name"] == "miniedit-gui-bridge"
            tools = mcp_rpc(proc, 2, "tools/list", {})
            tool_names = {t["name"] for t in tools["result"]["tools"]}
            assert {"current_view", "open_target", "set_view", "rename", "annotate", "propose_patch"} <= tool_names

            # Criterion 1: Read (empty -> null fields, then populated)
            empty_view = json.loads(call_tool(proc, 3, "current_view")["content"][0]["text"])
            assert empty_view["file"] is None and empty_view["line"] is None

            state.add_tab(tab_id="t1", name="demo.py", path=str(sample), syntax="python.mac")
            state.add_tab(tab_id="t2", name="notes.md", path=None, syntax="markdown.mac")
            view1 = json.loads(call_tool(proc, 4, "current_view")["content"][0]["text"])
            assert view1["name"] == "demo.py" and view1["line"] == 1 and view1["open_tabs"] == 2

            # Criterion 2: Navigate (open_target + set_view)
            nav = call_tool(proc, 5, "open_target", {"target": "t2", "line": 12, "col": 4})
            assert not nav.get("isError")
            sv = call_tool(proc, 6, "set_view", {"theme": "Monokai.ini", "wrap": True, "zoom": 2})
            assert not sv.get("isError")
            view2 = json.loads(call_tool(proc, 7, "current_view")["content"][0]["text"])
            assert view2["tab_id"] == "t2" and view2["line"] == 12 and view2["theme"] == "Monokai.ini" and view2["wrap"] is True

            # Criterion 3: Project-layer write (author-tracked + one-click undo)
            call_tool(proc, 8, "open_target", {"target": "t1", "line": 2})
            ren = call_tool(proc, 9, "rename", {"target": "t1", "new_name": "GreeterModule"})
            assert not ren.get("isError")
            ann = call_tool(proc, 10, "annotate", {"kind": "note", "line": 2, "text": "Entry greeting"})
            assert not ann.get("isError")
            hist = json.loads(call_tool(proc, 11, "list_history")["content"][0]["text"])["history"]
            assert len(hist) == 2
            assert hist[0]["author"] == "Antigravity" and hist[0]["chat"] == "chat_test_01"
            assert state.tabs[0]["alias"] == "GreeterModule"

            # Undo both edits and verify restoration
            call_tool(proc, 12, "undo_edit")  # undo annotate
            call_tool(proc, 13, "undo_edit")  # undo rename
            assert state.tabs[0]["alias"] is None
            assert state.annotations.get("t1", []) == []

            # Criterion 4: Proposal-only patch (original file SHA-256 unchanged; accept writes .patched copy)
            prop_res = call_tool(
                proc,
                14,
                "propose_patch",
                {"old_text": "'hello'", "new_text": "'hello REA'", "reason": "Update greeting text"},
            )
            assert not prop_res.get("isError")
            assert "Suggested to the user" in prop_res["content"][0]["text"]
            assert sha256_file(sample) == orig_sha  # Target untouched before accept

            patch_id = state.proposals[-1]["id"]
            patched_path = state.accept_patch_proposal(patch_id)
            assert patched_path.name == "demo.py.patched"
            assert "'hello REA'" in patched_path.read_text(encoding="utf-8")
            assert sha256_file(sample) == orig_sha  # Target STILL untouched after accept!

            # Criterion 5: Verb-based permission table (Never rejects with clear guidance)
            state.set_permission("rename", "Never")
            denied = call_tool(proc, 15, "rename", {"target": "t1", "new_name": "ShouldFail"})
            assert denied.get("isError") is True
            assert "Never" in denied["content"][0]["text"]

            print("ACCEPTANCE_ALL_PASSED (5/5 criteria + MCP stdio round-trip + SHA-256 immutability)")
        finally:
            proc.terminate()
            proc.wait(timeout=3)
            bridge.stop()


if __name__ == "__main__":
    run_all()
