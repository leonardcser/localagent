"""After cargo build and web build: uv run --with playwright python tests/voice.py.
Chromium, synthetic microphone, local gateway, intercepted voice socket.
"""

import json
import socket
import subprocess
import tempfile
from pathlib import Path

from playwright.sync_api import sync_playwright


REQUESTS = [
    {"id": i + 1, "text": text, "state": state}
    for i, (text, state) in enumerate(
        [
            ("What is on my calendar?", "done"),
            ("Add a task to buy milk tomorrow.", "done"),
            ("Create a task to call the dentist.", "working"),
            ("Remind me to renew my passport.", "queued"),
        ]
    )
]


def run(browser, listen, rate, early_reply):
    page = browser.new_page(
        permissions=["microphone"], viewport={"width": 375, "height": 790}
    )
    page.add_init_script(f"window.rate = {rate};" + """
        window.peaks = [];
        window.AudioContext = class extends AudioContext {
            constructor(opts) { super({...opts, sampleRate: rate}); }
        };
        const play = HTMLMediaElement.prototype.play;
        HTMLMediaElement.prototype.play = function () {
            if (!this.srcObject) return play.call(this);
            const track = this.srcObject.getAudioTracks()[0];
            const reader = new MediaStreamTrackProcessor({track}).readable.getReader();
            (async () => {
                while (true) {
                    const {value: frame, done} = await reader.read();
                    if (done) break;
                    const samples = new Float32Array(frame.numberOfFrames);
                    frame.copyTo(samples, {planeIndex: 0, format: 'f32-planar'});
                    peaks.push(Math.max(...samples.map(Math.abs)));
                    frame.close();
                }
            })();
            return play.call(this).then(() => new Promise(r => window.release = r));
        };
    """)
    mic, played = [], []

    def start(ws):
        ws.on_message(
            lambda data: played.append(json.loads(data))
            if isinstance(data, str)
            else mic.append(len(data))
        )
        ws.send(json.dumps({"type": "session.ready"}))
        if early_reply:
            ws.send(b"\x00\x40" * 7680)  # 160 ms of half-scale PCM
            ws.send(json.dumps({"type": "audio.end", "id": "1"}))
            assert not played
        ws.send(json.dumps({"type": "requests", "items": REQUESTS}))

    page.route_web_socket("**/api/voice", start)
    page.goto(f"http://{listen}/agent")
    page.get_by_role("button", name="Start a voice call").first.click()
    page.wait_for_function("window.release && peaks.length >= 40", timeout=5000)
    assert mic and mic[0] == 2560
    assert played == ([{"type": "playback.drained", "id": "1"}] if early_reply else [])
    rows = page.get_by_role("list", name="Requests").get_by_role("listitem")
    assert rows.all_inner_texts() == [r["text"] for r in REQUESTS[-3:]]
    assert rows.get_by_role("img", name="Working").count() == 1
    before = page.evaluate("() => { release(); return peaks; }")
    assert (max(before) > 0.4) == early_reply
    page.wait_for_function("peaks.length >= 190", timeout=5000)
    after = page.evaluate("peaks")[len(before):]
    assert (max(after) > 0.01) != early_reply
    assert max(after[:5] + after[-20:]) == 0
    page.keyboard.press("Escape")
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
            args=["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"],
            ignore_default_args=["--mute-audio"],
        )
        for rate in (44100, 48000):
            for early in (False, True):
                run(chrome, listen, rate, early)
        chrome.close()
    finally:
        gateway.terminate()
        gateway.wait()
