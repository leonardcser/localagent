"""After cargo build and web build: uv run --with playwright python tests/dictation.py.
Requires Playwright Chromium. Only the browser's synthetic microphone is used.
"""

import json
import socket
import subprocess
import tempfile
from pathlib import Path

from playwright.sync_api import expect, sync_playwright


def run(browser, url, mode):
    page = browser.new_page(
        permissions=["microphone"], viewport={"width": 375, "height": 790}
    )
    messages, uploads = [], []

    def stream(ws):
        size = 0

        def receive(data):
            nonlocal size
            if data == "finish":
                ws.send(json.dumps({"type": "commit", "text": "final"}))
                ws.send(json.dumps({"type": "done", "bytes": size}))
            elif not size:
                ws.send(json.dumps({"type": "preview", "text": "tentative"}))
                size += len(data)
            elif mode != "live":
                ws.close()
            else:
                size += len(data)

        ws.on_message(receive)

    def upload(route):
        uploads.append(route.request.post_data_buffer)
        if mode == "retry" and len(uploads) == 2:
            route.abort()
        else:
            route.fulfill(json={"text": "first" if len(uploads) == 1 else "second"})

    def send(route):
        messages.append(route.request.post_data_json["content"])
        route.fulfill(json={"id": 1, "ts": 1})

    page.route_web_socket("**/api/transcribe", stream)
    page.route("**/api/transcribe", upload)
    page.route("**/api/messages", send)
    page.goto(url + "/agent")
    page.get_by_role("button", name="Dictate").click()
    if mode == "live":
        expect(page.get_by_text("tentative")).to_be_visible()
    else:
        expect(page.get_by_text("Recording locally")).to_be_visible()
    if mode == "retry":
        # Cross the file boundary without recording ten minutes in CI.
        page.evaluate("""() => {
            const now = performance.now.bind(performance);
            performance.now = () => now() + 610000;
            const start = MediaRecorder.prototype.start;
            MediaRecorder.prototype.start = function(...args) {
                this.addEventListener('dataavailable', e => {
                    if (e.data.size) window.secondPartReady = true;
                });
                return start.apply(this, args);
            };
        }""")
        page.wait_for_function("window.secondPartReady")
    page.get_by_role("button", name="Send", exact=True).click()
    if mode == "retry":
        page.get_by_role("button", name="Retry").click()
        expect(page.get_by_role("textbox", name="Message")).to_have_value(
            "first second"
        )
        assert not messages and len(uploads) == 3
    else:
        expect(page.get_by_role("textbox", name="Message")).to_be_visible()
        assert messages == ["final" if mode == "live" else "first"]
        assert len(uploads) == (0 if mode == "live" else 1)
    page.close()


with tempfile.TemporaryDirectory() as home, sync_playwright() as pw:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        listen = f"127.0.0.1:{sock.getsockname()[1]}"
    Path(home, "config.json").write_text(json.dumps({"listen": listen}))
    gateway = subprocess.Popen(
        ["target/debug/localagent", "gateway"], env={"LOCALAGENT_HOME": home}
    )
    try:
        chrome = pw.chromium.launch(
            args=[
                "--use-fake-device-for-media-stream",
                "--use-fake-ui-for-media-stream",
            ]
        )
        for case in ("live", "disconnect", "retry"):
            run(chrome, "http://" + listen, case)
        chrome.close()
    finally:
        gateway.terminate()
        gateway.wait()
