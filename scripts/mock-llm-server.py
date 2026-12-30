#!/usr/bin/env python3
"""OpenAI-compatible stub for local development and pipeline tests.

Speaks just enough of `POST /v1/chat/completions` to stand in for a
vision-capable model, so the API's request building, image downscaling,
JSON parsing, persistence and client uploads can be exercised without a real
provider (and without spending tokens).

It answers with a deterministic EcoRight classification and logs what it
received — image bytes, pixel dimensions and prompt size — to stderr, which is
what makes it useful for checking that uploads are downscaled before they are
sent to a small-context model.

Usage:
    python3 scripts/mock-llm-server.py --port 8099
    LLM_PROVIDER=openai LLM_BASE_URL=http://127.0.0.1:8099/v1 \
    LLM_MODEL=stub-vision LLM_API_KEY=stub cargo run -p ecoright-api

Options:
    --port PORT          listen port (default 8099)
    --host HOST          bind address (default 127.0.0.1)
    --fail STATUS        always reply with this HTTP status (error-path tests)
    --no-vision          reject requests that contain an image, mimicking a
                         server started without its vision encoder
"""

import argparse
import base64
import io
import json
import re
import struct
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CLASSIFICATION = {
    "results": [
        {
            "item": "plastic bottle",
            "item_zh": "塑料瓶",
            "item_ms": "botol plastik",
            "item_ta": "பிளாஸ்டிக் பாட்டில்",
            "category": "Recyclable",
            "category_zh": "可回收",
            "category_ms": "Boleh dikitar semula",
            "category_ta": "மறுசுழற்சி செய்யக்கூடியது",
            "bin": "Blue bin",
            "bin_color": "blue",
            "reason": "Clean plastic bottles can be recycled",
            "reason_zh": "干净的塑料瓶可以回收",
            "reason_ms": "Botol plastik yang bersih boleh dikitar semula",
            "reason_ta": "சுத்தமான பிளாஸ்டிக் பாட்டில்களை மறுசுழற்சி செய்யலாம்",
            "instructions": "Empty, rinse, and remove labels",
            "instructions_zh": "倒空、冲洗并撕掉标签",
            "instructions_ms": "Kosongkan, bilas dan tanggalkan label",
            "instructions_ta": "காலி செய்து, கழுவி, லேபிள்களை அகற்றவும்",
            "confidence": 0.95,
        }
    ]
}

def image_dimensions(data: bytes):
    """Best-effort width/height for PNG and JPEG, without extra dependencies."""
    if data[:8] == b"\x89PNG\r\n\x1a\n" and len(data) >= 24:
        width, height = struct.unpack(">II", data[16:24])
        return width, height
    if data[:2] != b"\xff\xd8":
        return None

    # Walk the JPEG segments until a start-of-frame marker carries the size.
    i = 2
    while i + 9 < len(data):
        if data[i] != 0xFF:
            i += 1
            continue
        marker = data[i + 1]
        if marker in (0xD8, 0xD9) or 0xD0 <= marker <= 0xD7:
            i += 2
            continue
        length = struct.unpack(">H", data[i + 2:i + 4])[0]
        if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
            height, width = struct.unpack(">HH", data[i + 5:i + 9])
            return width, height
        i += 2 + length
    return None


class Handler(BaseHTTPRequestHandler):
    fail_status = 0
    no_vision = False

    def log_message(self, fmt, *args):  # quieter default logging
        sys.stderr.write("[stub] " + fmt % args + "\n")

    def _json(self, status, payload):
        body = json.dumps(payload).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path.rstrip("/").endswith("/models"):
            self._json(200, {"object": "list", "data": [{"id": "stub-vision", "object": "model"}]})
        else:
            self._json(404, {"error": {"message": "not found"}})

    def do_POST(self):
        if not self.path.rstrip("/").endswith("/chat/completions"):
            self._json(404, {"error": {"message": "not found"}})
            return

        length = int(self.headers.get("Content-Length") or 0)
        try:
            payload = json.loads(self.rfile.read(length) or b"{}")
        except json.JSONDecodeError:
            self._json(400, {"error": {"type": "invalid_request_error", "message": "bad json"}})
            return

        if self.fail_status:
            self._json(
                self.fail_status,
                {"error": {"type": "invalid_request_error", "message": "stub failure"}},
            )
            return

        image_bytes = None
        text_chars = 0
        for message in payload.get("messages", []):
            content = message.get("content")
            if isinstance(content, str):
                text_chars += len(content)
                continue
            for part in content or []:
                if part.get("type") == "text":
                    text_chars += len(part.get("text", ""))
                elif part.get("type") == "image_url":
                    url = (part.get("image_url") or {}).get("url", "")
                    _, _, encoded = url.partition(",")
                    try:
                        image_bytes = base64.b64decode(encoded)
                    except Exception:  # noqa: BLE001 - diagnostic only
                        image_bytes = b""

        if image_bytes is None:
            sys.stderr.write("[stub] text-only request (%d chars)\n" % text_chars)
        else:
            dims = image_dimensions(image_bytes)
            sys.stderr.write(
                "[stub] image %d bytes%s\n"
                % (image_bytes and len(image_bytes), f", {dims[0]}x{dims[1]}" if dims else "")
            )

        if self.no_vision and image_bytes is not None:
            self._json(
                400,
                {
                    "error": {
                        "type": "invalid_request_error",
                        "message": "this server was started without the vision encoder, "
                        "so it cannot read images",
                    }
                },
            )
            return

        content = json.dumps(CLASSIFICATION, ensure_ascii=False)
        self._json(
            200,
            {
                "id": "chatcmpl-stub",
                "object": "chat.completion",
                "model": payload.get("model", "stub-vision"),
                "choices": [
                    {"index": 0, "message": {"role": "assistant", "content": content}, "finish_reason": "stop"}
                ],
                "usage": {
                    "prompt_tokens": text_chars // 4 + (len(image_bytes) // 4096 if image_bytes else 0),
                    "completion_tokens": len(content) // 4,
                    "total_tokens": 0,
                },
            },
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--port", type=int, default=8099)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--fail", type=int, default=0, help="always reply with this HTTP status")
    parser.add_argument("--no-vision", action="store_true", help="reject requests containing an image")
    args = parser.parse_args()

    Handler.fail_status = args.fail
    Handler.no_vision = args.no_vision

    server = ThreadingHTTPServer((args.host, args.port), Handler)
    sys.stderr.write(f"[stub] listening on http://{args.host}:{args.port}/v1\n")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
