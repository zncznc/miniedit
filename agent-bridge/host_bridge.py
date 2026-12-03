"""
MiniEdit Agent-Driven GUI Host Bridge (JSON-lines over local socket).

Implements the protocol specification in D:\\REA\\agent驱动GUI协议-规格.md:
- Three roles: Host GUI (owns state) <-> Stateless MCP server <-> Agent
- Transport: 1 JSON object per line over local socket
  Request:  {"id": 1, "tool": "...", "args": {...}, "from": {"agent": "...", "chat": "..."}}
  Response: {"id": 1, "ok": true, "text": "..."} or {"id": 1, "ok": false, "error": "..."}
- Three non-negotiable safety rules:
  1. Target files are strictly read-only (never modified in place).
  2. Every project-layer write records {author, chat, timestamp, prev} and is undoable.
  3. Patches are always proposals first; accepting writes only to `<orig>.patched`.
- Verb-based permission table (6 static rows: Allow / Ask / Never).
"""

from __future__ import annotations

import copy
import datetime
import json
import os
import socket
import threading
from pathlib import Path
from typing import Any


VALID_PERMS = ("Allow", "Ask", "Never")

TOOL_VERB_MAP = {
    "current_view": "read_target",
    "list_history": "read_target",
    "open_target": "move_view",
    "set_view": "move_view",
    "rename": "rename",
    "annotate": "annotate",
    "undo_edit": "annotate",
    "propose_patch": "propose_patch",
}


class MiniEditHostState:
    """In-memory project layer + view state owned exclusively by the Host GUI."""

    def __init__(self) -> None:
        self.tabs: list[dict[str, Any]] = []
        self.active_index: int = -1
        self.theme: str = "EverEdit.ini"
        self.wrap: bool = False
        self.zoom: int = 0
        self.review_mode: bool = False

        # Project-layer metadata (never written back to target files)
        self.annotations: dict[str, list[dict[str, Any]]] = {}  # tab_id -> notes/bookmarks
        self.history: list[dict[str, Any]] = []
        self.proposals: list[dict[str, Any]] = []
        self._seq: int = 1

        # 6-row static verb permission table
        self.permissions: dict[str, str] = {
            "read_target": "Allow",
            "move_view": "Allow",
            "rename": "Allow",
            "annotate": "Allow",
            "propose_patch": "Allow",  # Always produces a proposal, never mutates target
            "run_command": "Ask",
        }

    def _next_id(self, prefix: str) -> str:
        val = f"{prefix}_{self._seq}"
        self._seq += 1
        return val

    def _now(self) -> str:
        return datetime.datetime.now(datetime.timezone.utc).isoformat()

    def set_permission(self, verb: str, level: str) -> None:
        if verb not in self.permissions:
            raise ValueError(f"Unknown permission verb: {verb}")
        if level not in VALID_PERMS:
            raise ValueError(f"Permission must be one of {VALID_PERMS}")
        self.permissions[verb] = level

    def add_tab(
        self,
        *,
        tab_id: str,
        name: str,
        path: str | None = None,
        syntax: str = "text.mac",
        encoding: str = "utf-8",
        line: int = 1,
        col: int = 1,
    ) -> dict[str, Any]:
        tab = {
            "id": tab_id,
            "name": name,
            "alias": None,
            "path": path,
            "syntax": syntax,
            "encoding": encoding,
            "line": line,
            "col": col,
            "selection": None,
        }
        self.tabs.append(tab)
        if self.active_index < 0:
            self.active_index = 0
        return tab

    def active_tab(self) -> dict[str, Any] | None:
        if 0 <= self.active_index < len(self.tabs):
            return self.tabs[self.active_index]
        return None

    def _find_tab(self, target: str) -> tuple[int, dict[str, Any]] | tuple[None, None]:
        for idx, t in enumerate(self.tabs):
            if target in (t["id"], t["name"], t.get("alias"), t.get("path")):
                return idx, t
        return None, None

    def dispatch(self, req: dict[str, Any]) -> dict[str, Any]:
        req_id = req.get("id")
        tool = req.get("tool")
        args = req.get("args") or {}
        sender = req.get("from") or {}
        author = str(sender.get("agent") or "unknown-agent")
        chat = str(sender.get("chat") or "default")

        if tool not in TOOL_VERB_MAP:
            return {
                "id": req_id,
                "ok": False,
                "error": f"Unknown tool '{tool}'. Available tools: {', '.join(sorted(TOOL_VERB_MAP))}.",
            }

        verb = TOOL_VERB_MAP[tool]
        perm = self.permissions.get(verb, "Never")
        if perm == "Never":
            return {
                "id": req_id,
                "ok": False,
                "error": (
                    f"Permission denied: verb '{verb}' is set to Never in Host settings. "
                    f"Ask the user to change '{verb}' to Allow/Ask or use a read-only tool like current_view."
                ),
            }
        if perm == "Ask" and tool != "propose_patch":
            return {
                "id": req_id,
                "ok": False,
                "error": (
                    f"Confirmation required: verb '{verb}' is set to Ask. "
                    f"Surface this intent to the user or use propose_patch for non-destructive suggestions."
                ),
            }

        handler = getattr(self, f"_tool_{tool}")
        try:
            text = handler(args, author, chat)
            return {"id": req_id, "ok": True, "text": text}
        except Exception as exc:
            return {"id": req_id, "ok": False, "error": str(exc)}

    # ---------- Category A: Read Context ----------

    def _tool_current_view(self, _args: dict[str, Any], _author: str, _chat: str) -> str:
        tab = self.active_tab()
        if tab is None:
            payload = {
                "file": None,
                "tab_id": None,
                "name": None,
                "alias": None,
                "line": None,
                "col": None,
                "selection": None,
                "syntax": None,
                "theme": self.theme,
                "wrap": self.wrap,
                "zoom": self.zoom,
                "open_tabs": 0,
                "annotations": 0,
                "pending_proposals": sum(1 for p in self.proposals if p["status"] == "pending"),
            }
        else:
            payload = {
                "file": tab["path"],
                "tab_id": tab["id"],
                "name": tab["name"],
                "alias": tab["alias"],
                "line": tab["line"],
                "col": tab["col"],
                "selection": tab["selection"],
                "syntax": tab["syntax"],
                "theme": self.theme,
                "wrap": self.wrap,
                "zoom": self.zoom,
                "open_tabs": len(self.tabs),
                "annotations": len(self.annotations.get(tab["id"], [])),
                "pending_proposals": sum(1 for p in self.proposals if p["status"] == "pending"),
            }
        return json.dumps(payload, ensure_ascii=False)

    def _tool_list_history(self, _args: dict[str, Any], _author: str, _chat: str) -> str:
        return json.dumps(
            {
                "history": self.history,
                "proposals": self.proposals,
            },
            ensure_ascii=False,
        )

    # ---------- Category B: Navigate / Move View ----------

    def _tool_open_target(self, args: dict[str, Any], _author: str, _chat: str) -> str:
        target = args.get("target")
        if not target:
            raise ValueError("Missing required argument 'target' (tab id, name, or file path).")
        idx, tab = self._find_tab(str(target))
        if tab is None:
            raise ValueError(
                f"Target '{target}' is not open. Open tabs: {[t['name'] for t in self.tabs]}."
            )
        self.active_index = idx
        if "line" in args and args["line"] is not None:
            tab["line"] = max(1, int(args["line"]))
        if "col" in args and args["col"] is not None:
            tab["col"] = max(1, int(args["col"]))
        if "selection" in args:
            tab["selection"] = args["selection"]
        return f"Focused '{tab['alias'] or tab['name']}' at line {tab['line']}, col {tab['col']}."

    def _tool_set_view(self, args: dict[str, Any], _author: str, _chat: str) -> str:
        changed = []
        if "theme" in args and args["theme"]:
            self.theme = str(args["theme"])
            changed.append(f"theme={self.theme}")
        if "wrap" in args and args["wrap"] is not None:
            self.wrap = bool(args["wrap"])
            changed.append(f"wrap={self.wrap}")
        if "zoom" in args and args["zoom"] is not None:
            self.zoom = int(args["zoom"])
            changed.append(f"zoom={self.zoom}")
        if "syntax" in args and args["syntax"]:
            tab = self.active_tab()
            if tab is None:
                raise ValueError("No active tab to change syntax. Call open_target first.")
            tab["syntax"] = str(args["syntax"])
            changed.append(f"syntax={tab['syntax']}")
        if not changed:
            raise ValueError("Provide at least one view field: theme, syntax, wrap, or zoom.")
        return "Updated view: " + ", ".join(changed) + "."

    # ---------- Category C: Project-Layer Undoable Writes ----------

    def _tool_rename(self, args: dict[str, Any], author: str, chat: str) -> str:
        target = args.get("target")
        new_name = str(args.get("new_name") or "").strip()
        if not target or not new_name:
            raise ValueError("Missing required arguments 'target' and 'new_name'.")
        _, tab = self._find_tab(str(target))
        if tab is None:
            raise ValueError(f"Target '{target}' not found.")

        if self.review_mode:
            pid = self._next_id("prop")
            self.proposals.append(
                {
                    "id": pid,
                    "kind": "rename",
                    "target": tab["id"],
                    "new_name": new_name,
                    "author": author,
                    "chat": chat,
                    "timestamp": self._now(),
                    "status": "pending",
                }
            )
            return f"Suggested to the user ({pid}): rename '{tab['name']}' to '{new_name}' in project layer."

        prev = tab["alias"]
        tab["alias"] = new_name
        eid = self._next_id("edit")
        self.history.append(
            {
                "id": eid,
                "op": "rename",
                "target": tab["id"],
                "prev": prev,
                "next": new_name,
                "author": author,
                "chat": chat,
                "timestamp": self._now(),
            }
        )
        return f"Renamed '{tab['name']}' to '{new_name}' in project layer (edit {eid}, author={author})."

    def _tool_annotate(self, args: dict[str, Any], author: str, chat: str) -> str:
        tab = self.active_tab()
        if args.get("target"):
            _, tab = self._find_tab(str(args["target"]))
        if tab is None:
            raise ValueError("No active or matching tab to annotate.")
        kind = str(args.get("kind") or "note")
        if kind not in ("note", "comment", "bookmark"):
            raise ValueError("Argument 'kind' must be one of: note, comment, bookmark.")
        line = max(1, int(args.get("line", tab["line"])))
        text = str(args.get("text") or "").strip()
        if not text:
            raise ValueError("Argument 'text' must be non-empty.")

        if self.review_mode:
            pid = self._next_id("prop")
            self.proposals.append(
                {
                    "id": pid,
                    "kind": "annotate",
                    "target": tab["id"],
                    "annotation": {"kind": kind, "line": line, "text": text},
                    "author": author,
                    "chat": chat,
                    "timestamp": self._now(),
                    "status": "pending",
                }
            )
            return f"Suggested to the user ({pid}): add {kind} at line {line} on '{tab['name']}'."

        prev = copy.deepcopy(self.annotations.get(tab["id"], []))
        entry = {
            "id": self._next_id("ann"),
            "kind": kind,
            "line": line,
            "text": text,
            "author": author,
            "chat": chat,
            "timestamp": self._now(),
        }
        self.annotations.setdefault(tab["id"], []).append(entry)
        eid = self._next_id("edit")
        self.history.append(
            {
                "id": eid,
                "op": "annotate",
                "target": tab["id"],
                "prev": prev,
                "next": copy.deepcopy(self.annotations[tab["id"]]),
                "author": author,
                "chat": chat,
                "timestamp": self._now(),
            }
        )
        return f"Added {kind} at {tab['name']}:{line} in project layer (edit {eid}, author={author})."

    def _tool_undo_edit(self, args: dict[str, Any], _author: str, _chat: str) -> str:
        if not self.history:
            raise ValueError("History is empty; nothing to undo.")
        edit_id = args.get("edit_id")
        if edit_id:
            idx = next((i for i, h in enumerate(self.history) if h["id"] == edit_id), None)
            if idx is None:
                raise ValueError(f"Edit '{edit_id}' not found in history.")
            rec = self.history.pop(idx)
        else:
            rec = self.history.pop()

        _, tab = self._find_tab(rec["target"])
        if tab is None:
            raise ValueError(f"Target tab '{rec['target']}' no longer exists.")

        if rec["op"] == "rename":
            tab["alias"] = rec["prev"]
        elif rec["op"] == "annotate":
            self.annotations[tab["id"]] = copy.deepcopy(rec["prev"])
        return f"Undid {rec['op']} ({rec['id']}, by {rec['author']}) on '{tab['name']}'."

    # ---------- Category D: Proposal-Only Patch ----------

    def _tool_propose_patch(self, args: dict[str, Any], author: str, chat: str) -> str:
        tab = self.active_tab()
        if args.get("target"):
            _, tab = self._find_tab(str(args["target"]))
        if tab is None or not tab.get("path"):
            raise ValueError("Target tab must be backed by a file path to propose a patch.")
        old_text = str(args.get("old_text") or "")
        new_text = str(args.get("new_text") or "")
        reason = str(args.get("reason") or "").strip()
        if not old_text or not reason:
            raise ValueError("Arguments 'old_text' and 'reason' are required.")

        pid = self._next_id("patch")
        self.proposals.append(
            {
                "id": pid,
                "kind": "patch",
                "target": tab["id"],
                "file_path": tab["path"],
                "old_text": old_text,
                "new_text": new_text,
                "reason": reason,
                "author": author,
                "chat": chat,
                "timestamp": self._now(),
                "status": "pending",
            }
        )
        return (
            f"Suggested to the user ({pid}): patch '{tab['name']}' ({reason}). "
            f"Original file was NOT modified; accepting will write a '.patched' copy."
        )

    def accept_patch_proposal(self, proposal_id: str) -> Path:
        """Host-side user acceptance: NEVER touches original file; writes `<orig>.patched`."""
        prop = next((p for p in self.proposals if p["id"] == proposal_id and p["kind"] == "patch"), None)
        if prop is None:
            raise ValueError(f"Patch proposal '{proposal_id}' not found.")
        orig = Path(prop["file_path"])
        content = orig.read_text(encoding="utf-8")
        if prop["old_text"] not in content:
            raise ValueError("Original text snippet not found in target file.")
        patched_content = content.replace(prop["old_text"], prop["new_text"], 1)
        out_path = Path(str(orig) + ".patched")
        out_path.write_text(patched_content, encoding="utf-8")
        prop["status"] = "accepted"
        prop["patched_path"] = str(out_path)
        return out_path


class JsonLineBridgeServer:
    """Local IPC server speaking 1 JSON line per request/response.

    Uses Windows Named Pipe (`\\\\.\\pipe\\miniedit-bridge-<pid>`) on Windows
    per D:\\REA\\agent驱动GUI协议-规格.md §2, and loopback TCP elsewhere.
    """

    def __init__(
        self,
        state: MiniEditHostState,
        pipe_name: str | None = None,
        host: str = "127.0.0.1",
        port: int = 0,
    ) -> None:
        self.state = state
        self._running = False
        self._thread: threading.Thread | None = None
        self._is_pipe = os.name == "nt"

        if self._is_pipe:
            self.pipe_name = pipe_name or rf"\\.\pipe\miniedit-bridge-{os.getpid()}-{id(self)}"
            self._sock = None
        else:
            self.pipe_name = ""
            self._sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            self._sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            self._sock.bind((host, port))
            self._sock.listen(8)
            self.address = self._sock.getsockname()

    @property
    def bridge_uri(self) -> str:
        if self._is_pipe:
            return self.pipe_name
        return f"tcp://{self.address[0]}:{self.address[1]}"

    def start(self) -> None:
        self._running = True
        target = self._serve_pipe if self._is_pipe else self._serve_tcp
        self._thread = threading.Thread(target=target, daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._running = False
        if self._is_pipe:
            # Poke the waiting ConnectNamedPipe so the accept loop exits cleanly.
            try:
                with open(self.pipe_name, "r+b", buffering=0):
                    pass
            except OSError:
                pass
        elif self._sock is not None:
            try:
                self._sock.close()
            except OSError:
                pass
        if self._thread:
            self._thread.join(timeout=2.0)

    def _serve_pipe(self) -> None:
        import _winapi

        while self._running:
            handle = _winapi.CreateNamedPipe(
                self.pipe_name,
                _winapi.PIPE_ACCESS_DUPLEX,
                0,  # PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT
                _winapi.PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                0,
            )
            try:
                _winapi.ConnectNamedPipe(handle, 0)
            except OSError:
                _winapi.CloseHandle(handle)
                continue
            if not self._running:
                _winapi.CloseHandle(handle)
                break
            threading.Thread(target=self._handle_pipe_client, args=(handle,), daemon=True).start()

    def _handle_pipe_client(self, handle: int) -> None:
        import _winapi

        buf = b""
        try:
            while True:
                try:
                    chunk, _ = _winapi.ReadFile(handle, 65536)
                except OSError:
                    break
                if not chunk:
                    break
                buf += chunk
                while b"\n" in buf:
                    raw_line, buf = buf.split(b"\n", 1)
                    line = raw_line.decode("utf-8").strip()
                    if not line:
                        continue
                    try:
                        req = json.loads(line)
                    except json.JSONDecodeError as exc:
                        resp = {"id": None, "ok": False, "error": f"Invalid JSON: {exc}"}
                    else:
                        resp = self.state.dispatch(req)
                    out = (json.dumps(resp, ensure_ascii=False) + "\n").encode("utf-8")
                    _winapi.WriteFile(handle, out)
        finally:
            try:
                _winapi.CloseHandle(handle)
            except OSError:
                pass

    def _serve_tcp(self) -> None:
        assert self._sock is not None
        while self._running:
            try:
                conn, _ = self._sock.accept()
            except OSError:
                break
            threading.Thread(target=self._handle_tcp_client, args=(conn,), daemon=True).start()

    def _handle_tcp_client(self, conn: socket.socket) -> None:
        with conn:
            rfile = conn.makefile("r", encoding="utf-8", newline="\n")
            wfile = conn.makefile("w", encoding="utf-8", newline="\n")
            for line in rfile:
                line = line.strip()
                if not line:
                    continue
                try:
                    req = json.loads(line)
                except json.JSONDecodeError as exc:
                    resp = {"id": None, "ok": False, "error": f"Invalid JSON: {exc}"}
                else:
                    resp = self.state.dispatch(req)
                wfile.write(json.dumps(resp, ensure_ascii=False) + "\n")
                wfile.flush()
