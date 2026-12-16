"""Exercise the same pixel and navigation pipe used by the desktop app."""

from pathlib import Path
import subprocess, os, threading, json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        text = "second" if self.path == "/next" else "first"
        color = "#1664de" if text == "first" else "#de6416"
        self.wfile.write(
            f'<title>{text}</title><style>body{{margin:0;background:{color}}}a{{display:block;height:150px}}</style><a href="/next">next page</a>'.encode()
        )


server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
root = Path(__file__).resolve().parents[1]
bin = Path(
    os.getenv(
        "FLIGHT_ENGINE",
        root / "web" / ("flight-web.exe" if os.name == "nt" else "flight-web"),
    )
).resolve()
env = dict(os.environ, GST_PLUGIN_SYSTEM_PATH_1_0=str(bin.parent / "lib/gstreamer-1.0"))
p = subprocess.Popen(
    [str(bin), "http://127.0.0.1:" + str(server.server_port)],
    cwd=bin.parent,
    stdin=subprocess.PIPE,
    stdout=subprocess.PIPE,
    env=env,
    creationflags=0x08000000 if os.name == "nt" else 0,
)


def send(**v):
    p.stdin.write((json.dumps(v) + "\n").encode())
    p.stdin.flush()


timer = threading.Timer(45, p.kill)
timer.start()
stage = 0
try:
    for line in p.stdout:
        if not line.startswith(b"FLIGHT "):
            continue
        v = json.loads(line[7:])
        if "ready" in v:
            send(cmd="size", w=900, h=600, scale=1.0)
        if "title" in v:
            print("title", v["title"], flush=True)
        if "width" not in v:
            continue
        w, h = v["width"], v["height"]
        px = p.stdout.read(w * h * 4)
        if len(px) != w * h * 4:
            break
        color = px[(w * 300 + 400) * 4 : (w * 300 + 400) * 4 + 3].hex()
        print(stage, w, h, color, flush=True)
        send(cmd="ack")
        if w != 900:
            continue
        if color == "1664de" and stage == 0:
            stage = 1
            send(cmd="move", x=10, y=10)
            for b in (True, False):
                send(cmd="button", x=10, y=10, down=b)
        elif color == "de6416" and stage == 1:
            stage = 2
            send(cmd="back")
        elif color == "1664de" and stage == 2:
            stage = 3
            break
finally:
    timer.cancel()
    p.kill()
    p.wait()
    server.shutdown()
if stage != 3:
    raise SystemExit("Navigation failure at stage " + str(stage))
print("Page color, resize, link, history and frame transport passed")
