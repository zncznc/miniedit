"""
MiniEdit Stateless STDIO MCP Server.

Runs inside the agent's process tree, holds ZERO state, and translates MCP
`tools/call` requests into single-line JSON bridge calls to the MiniEdit Host GUI.

Injected environment variables (per D:\\REA\\agent驱动GUI协议-规格.md):
  MINIEDIT_BRIDGE : bridge endpoint (e.g. tcp://127.0.0.1:<port>)
  MINIEDIT_AGENT  : agent name recorded as author of project-layer edits
  MINIEDIT_CHAT   : chat/session id to distinguish concurrent agent sessions
"""

from __future__ import annotations

import json
import os
import socket
import sys
from typing import Any


TOOLS = [
    {
        "name": "current_view",
        "description": "Read the user's current active tab, cursor position, selection, theme, and annotation counts.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False},
    },
    {
        "name": "open_target",
        "description": "Focus an open tab/file in MiniEdit and optionally move the cursor to line/col.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "target": {"type": "string", "description": "Tab id, file name, alias, or path."},
                "line": {"type": "integer", "minimum": 1},
                "col": {"type": "integer", "minimum": 1},
            },
            "required": ["target"],
        },
    },
    {
        "name": "set_view",
        "description": "Adjust MiniEdit view settings (syntax, theme, wrap, zoom).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "syntax": {"type": "string"},
                "theme": {"type": "string"},
                "wrap": {"type": "boolean"},
                "zoom": {"type": "integer"},
            },
        },
    },
    {
        "name": "rename",
        "description": "Assign a project-layer alias to a tab (undoable, author-tracked, never renames disk file).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "target": {"type": "string"},
                "new_name": {"type": "string"},
            },
            "required": ["target", "new_name"],
        },
    },
    {
        "name": "annotate",
        "description": "Add a project-layer note, comment, or bookmark on a line (undoable, never edits disk file).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "target": {"type": "string"},
                "kind": {"type": "string", "enum": ["note", "comment", "bookmark"]},
                "line": {"type": "integer", "minimum": 1},
                "text": {"type": "string"},
            },
            "required": ["text"],
        },
    },
    {
        "name": "list_history",
        "description": "List project-layer edit history (with author/chat/prev) and pending proposals.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": False},
    },
    {
        "name": "undo_edit",
        "description": "Undo the latest (or specified) project-layer agent edit.",
        "inputSchema": {
            "type": "object",
            "properties": {"edit_id": {"type": "string"}},
        },
    },
    {
        "name": "propose_patch",
        "description": "Propose a non-destructive text patch. Original file stays untouched; accepting writes `<orig>.patched`.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "target": {"type": "string"},
                "old_text": {"type": "string"},
                "new_text": {"type": "string"},
                "reason": {"type": "string"},
            },
            "required": ["old_text", "new_text", "reason"],
        },
    },
]


class BridgeClient:
    def __init__(self, uri: str, agent: str, chat: str) -> None:
        self.uri = uri
        self.agent = agent
        self.chat = chat
        self._seq = 1
        if uri.startswith("tcp://"):
            self.mode = "tcp"
            host, port_s = uri[len("tcp://") :].rsplit(":", 1)
            self.host = host
            self.port = int(port_s)
        elif uri.startswith(r"\\.\pipe\\") or uri.startswith("\\\\.\\pipe\\"):
            self.mode = "pipe"
        else:
            raise ValueError(f"Unsupported MINIEDIT_BRIDGE URI: {uri}")

    def call(self, tool: str, args: dict[str, Any]) -> dict[str, Any]:
        req = {
            "id": self._seq,
            "tool": tool,
            "args": args,
            "from": {"agent": self.agent, "chat": self.chat},
        }
        self._seq += 1
        payload = (json.dumps(req, ensure_ascii=False) + "\n").encode("utf-8")

        if self.mode == "pipe":
            with open(self.uri, "r+b", buffering=0) as pipe:
                pipe.write(payload)
                data = b""
                while not data.endswith(b"\n"):
                    chunk = pipe.read(4096)
                    if not chunk:
                        break
                    data += chunk
            return json.loads(data.decode("utf-8"))

        with socket.create_connection((self.host, self.port), timeout=5.0) as sock:
            sock.sendall(payload)
            data = b""
            while not data.endswith(b"\n"):
                chunk = sock.recv(4096)
                if not chunk:
                    break
                data += chunk
        return json.loads(data.decode("utf-8"))


def _reply(msg_id: Any, result: dict[str, Any] | None = None, error: dict[str, Any] | None = None) -> None:
    payload: dict[str, Any] = {"jsonrpc": "2.0", "id": msg_id}
    if error is not None:
        payload["error"] = error
    else:
        payload["result"] = result
    sys.stdout.write(json.dumps(payload, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def main() -> None:
    bridge_uri = os.environ.get("MINIEDIT_BRIDGE", "")
    agent_name = os.environ.get("MINIEDIT_AGENT", "antigravity")
    chat_id = os.environ.get("MINIEDIT_CHAT", "session-1")
    client = BridgeClient(bridge_uri, agent_name, chat_id) if bridge_uri else None

    for raw in sys.stdin:
        line = raw.strip()
        if not line:
            continue
        msg = json.loads(line)
        msg_id = msg.get("id")
        method = msg.get("method")
        params = msg.get("params") or {}

        if method == "initialize":
            _reply(
                msg_id,
                {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "miniedit-gui-bridge", "version": "0.1.0"},
                },
            )
        elif method == "notifications/initialized":
            continue
        elif method == "tools/list":
            _reply(msg_id, {"tools": TOOLS})
        elif method == "tools/call":
            if client is None:
                _reply(
                    msg_id,
                    {
                        "isError": True,
                        "content": [{"type": "text", "text": "MINIEDIT_BRIDGE is not set by host."}],
                    },
                )
                continue
            tool_name = params.get("name", "")
            tool_args = params.get("arguments") or {}
            resp = client.call(tool_name, tool_args)
            if resp.get("ok"):
                _reply(msg_id, {"content": [{"type": "text", "text": resp["text"]}]})
            else:
                _reply(
                    msg_id,
                    {
                        "isError": True,
                        "content": [{"type": "text", "text": resp.get("error", "Unknown bridge error")}],
                    },
                )
        elif msg_id is not None:
            _reply(msg_id, error={"code": -32601, "message": f"Method not found: {method}"})


if __name__ == "__main__":
    main()
