#!/usr/bin/env python3
"""A tiny OpenAI-compatible server for testing the agent without a key.

It speaks just enough of the protocol for Gitwright: `POST
/v1/chat/completions` with optional SSE streaming, and `GET /v1/models`.

The planner prompt gets a JSON plan, the explain prompt gets a plain answer,
and every other prompt gets a short text. No network access beyond localhost
and no model cost.

Usage:
    python3 scripts/mock-llm.py
    python3 scripts/mock-llm.py --port 8765 --plan /tmp/plan.json
    python3 scripts/mock-llm.py --delay 0.001   # near-instant streaming

Then in Gitwright:
    Base URL: http://127.0.0.1:8765/v1
    Model:    mock-model
    API key:  test            (any non-empty value)
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

DEFAULT_PLAN = {
    "rationale": "Exercise the agent end to end with a local, deterministic plan.",
    "steps": [
        {"kind": "createBranch", "name": "feat/mock", "from": None},
        {"kind": "commit", "message": "feat: mock agent run"},
        {"kind": "noop", "reason": "the mock plan is finished"},
    ],
}

EXPLANATION = (
    "This is the mock provider.\n\n"
    "- It streams tokens so the interface can be exercised.\n"
    "- It never contacts a real model.\n"
    "- Switch to Plan mode to test a real execution."
)

GENERIC = "feat: mock answer from the local test server"


class Handler(BaseHTTPRequestHandler):
    server_version = "GitwrightMockLLM/1.0"
    protocol_version = "HTTP/1.1"

    plan: dict = DEFAULT_PLAN
    delay: float = 0.02

    def log_message(self, fmt: str, *args) -> None:  # noqa: A003 - stdlib name
        print(f"mock-llm: {fmt % args}", file=sys.stderr, flush=True)

    def _json(self, status: int, body: dict) -> None:
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def _sse_start(self) -> None:
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream; charset=utf-8")
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Connection", "keep-alive")
        self.end_headers()

    def _sse_delta(self, text: str) -> None:
        payload = {"choices": [{"index": 0, "delta": {"content": text}}]}
        self.wfile.write(f"data: {json.dumps(payload)}\n\n".encode())
        self.wfile.flush()

    def do_GET(self) -> None:  # noqa: N802 - stdlib name
        if self.path.rstrip("/") in ("/v1/models", "/models"):
            self._json(
                200,
                {
                    "object": "list",
                    "data": [
                        {
                            "id": "mock-model",
                            "object": "model",
                            "owned_by": "gitwright-tests",
                        }
                    ],
                },
            )
            return
        self._json(404, {"error": {"message": "not found"}})

    def do_POST(self) -> None:  # noqa: N802 - stdlib name
        if not self.path.endswith("/chat/completions"):
            self._json(404, {"error": {"message": "not found"}})
            return

        length = int(self.headers.get("Content-Length") or 0)
        raw = self.rfile.read(length) if length else b"{}"
        try:
            request = json.loads(raw or b"{}")
        except json.JSONDecodeError:
            self._json(400, {"error": {"message": "invalid JSON"}})
            return

        messages = request.get("messages") or []
        system = next((m.get("content", "") for m in messages if m.get("role") == "system"), "")
        user = next(
            (m.get("content", "") for m in reversed(messages) if m.get("role") == "user"),
            "",
        )
        print(f"mock-llm: request -> {user[:160]!r}", file=sys.stderr, flush=True)

        if "planning layer" in system:
            content = json.dumps(self.plan)
        elif "You explain a git repository" in system:
            content = EXPLANATION
        else:
            content = GENERIC

        if request.get("stream"):
            self._sse_start()
            # Stream in small pieces so progress and cancellation are testable.
            for index in range(0, len(content), 8):
                self._sse_delta(content[index : index + 8])
                if self.delay:
                    time.sleep(self.delay)
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()
        else:
            self._json(
                200,
                {
                    "id": "chatcmpl-mock",
                    "object": "chat.completion",
                    "model": request.get("model", "mock-model"),
                    "choices": [
                        {
                            "index": 0,
                            "message": {"role": "assistant", "content": content},
                            "finish_reason": "stop",
                        }
                    ],
                },
            )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8765)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--plan", help="JSON file whose content is returned as the plan")
    parser.add_argument(
        "--delay",
        type=float,
        default=0.02,
        help="seconds between streamed chunks (0 disables the pause)",
    )
    args = parser.parse_args()

    if args.plan:
        with open(args.plan, encoding="utf-8") as handle:
            Handler.plan = json.load(handle)
    Handler.delay = max(0.0, args.delay)

    server = ThreadingHTTPServer((args.host, args.port), Handler)
    print(
        f"Mock LLM on http://{args.host}:{args.port}/v1\n"
        f"  base URL: http://{args.host}:{args.port}/v1\n"
        f"  model:    mock-model\n"
        f"  API key:  test (any non-empty value)\n"
        "Press Ctrl+C to stop.",
        file=sys.stderr,
        flush=True,
    )
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print("\nmock-llm: stopped", file=sys.stderr)
    finally:
        server.server_close()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
