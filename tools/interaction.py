"""Measure renderer startup and interactive feedback through Flight's normal frame pipe."""

import json, os, subprocess, time, threading, statistics, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Page(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"""<!doctype html><title>Ready</title><style>body{margin:0;background:#112233}a,input,div,select,button{display:block;width:220px;height:60px;box-sizing:border-box}</style>
  <a href="/next" title="Link preview">Open</a><input>
  <div style="cursor:grab"></div><div style="cursor:crosshair"></div>
  <select onchange="if(this.value==='Third')document.body.style.background='#771122'"><option>First</option><option disabled>Disabled</option><optgroup label="More"><option>Third</option></optgroup></select>
  <button onclick="if(prompt('Name','default')==='Flight')document.body.style.background='#991122'">Dialog</button>
  <script>let flip=false;document.onkeydown=e=>{if(e.code==='KeyA')document.body.style.background=(flip=!flip)?'#336699':'#112233'}</script>""")


root = Path(__file__).resolve().parents[1]
server = ThreadingHTTPServer(("127.0.0.1", 0), Page)
threading.Thread(target=server.serve_forever, daemon=True).start()
url = "http://127.0.0.1:" + str(server.server_port)
exe = root / "web" / ("flight-web.exe" if os.name == "nt" else "flight-web")
env = dict(os.environ)
if os.name == "nt":
    env["GST_PLUGIN_SYSTEM_PATH_1_0"] = str(exe.parent / "lib/gstreamer-1.0")
now = time.perf_counter
start = now()
p = subprocess.Popen(
    [str(exe), url],
    cwd=exe.parent,
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    stderr=subprocess.DEVNULL,
    env=env,
    creationflags=0x08000000 if os.name == "nt" else 0,
)
timer = threading.Timer(22, p.kill)
timer.start()


def send(cmd, **args):
    p.stdin.write((json.dumps(dict(cmd=cmd, **args)) + "\n").encode())
    p.stdin.flush()


def click(y):
    send("move", x=30, y=y)
    for down in [True, False]:
        send("button", down=down, x=30, y=y)


seen = {}


def until(check):
    for line in p.stdout:
        if not line.startswith(b"FLIGHT "):
            continue
        v = json.loads(line[7:])
        if "width" in v:
            w, h = v["width"], v["height"]
            data = p.stdout.read(w * h * 4)
            send("ack")
            if w == 1280 and h == 720:
                v["rgb"] = data[-4:-1].hex()
        seen.update(v)
        if check(v):
            return v
    raise RuntimeError("Renderer stopped or timed out: " + str(seen)[:500])


try:
    until(lambda v: v.get("ready"))
    ready = now()
    send("size", w=1280, h=720, scale=1, bands=True)
    until(lambda v: v.get("rgb") == "112233")
    print(
        "ready ms",
        round((ready - start) * 1000),
        "first painted fixture ms",
        round((now() - start) * 1000),
        flush=True,
    )
    samples = []
    for i in range(24):
        t = now()
        for down in [True, False]:
            send("key", key="a", text=True, down=down)
        until(lambda v: v.get("rgb") == ("336699" if i % 2 == 0 else "112233"))
        samples.append((now() - t) * 1000)
    print(
        "key to frame ms median",
        round(statistics.median(samples), 2),
        "p95",
        round(sorted(samples)[22], 2),
        flush=True,
    )
    if "--timing-only" not in sys.argv:
        for y, expected in [
            (20, "Pointer"),
            (85, "Text"),
            (145, "Grab"),
            (205, "Crosshair"),
        ]:
            send("move", x=30, y=y)
            until(
                lambda v: (
                    (
                        seen.get("cursor") == expected
                        or (expected == "Pointer" and seen.get("link"))
                    )
                    and (y != 20 or seen.get("link") == url + "/next")
                )
            )
            print("hover", expected, flush=True)
        click(270)
        menu = until(lambda v: "options" in v)
        assert any(o.get("disabled") for o in menu["options"])
        choice = next(o for o in menu["options"] if o["label"] == "Third")
        send("resolve", serial=menu["serial"], accept=True, selected=[choice["id"]])
        until(lambda v: v.get("rgb") == "771122")
        click(330)
        prompt = until(lambda v: v.get("dialog") == "prompt")
        assert prompt["value"] == "default"
        send("resolve", serial=prompt["serial"], accept=True, value="Flight")
        until(lambda v: v.get("rgb") == "991122")
        print("Select and prompt passed")
finally:
    timer.cancel()
    p.kill()
    p.wait()
    server.shutdown()
