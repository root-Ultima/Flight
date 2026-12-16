"""Exercise the same pixel and navigation pipe used by the desktop app."""

from pathlib import Path
import subprocess, os, threading, json, struct, zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        if self.path == "/pixel.png":

            def chunk(tag, data):
                return (
                    struct.pack(">I", len(data))
                    + tag
                    + data
                    + struct.pack(">I", zlib.crc32(tag + data))
                )

            self.send_header("Content-Type", "image/png")
            self.end_headers()
            self.wfile.write(
                bytes.fromhex("89504e470d0a1a0a")
                + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(bytes.fromhex("00ff00ff")))
                + chunk(b"IEND", b"")
            )
            return
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        text = "second" if self.path == "/next" else "first"
        color = "#1664de" if text == "first" else "#de6416"
        self.wfile.write(
            f'<title>{text}</title><style>body{{margin:0;background:{color}}}a{{display:block;height:150px}}</style><a href="/next">next page</a>'.encode()
        )

        self.wfile.write(b"""<div style="display:flex">
<img src="/pixel.png" width="60" height="40">
<svg width="60" height="40"><rect width="60" height="40" fill="#00ff00"/></svg>
<canvas width="60" height="40"></canvas></div>
<script>
let ctx=document.querySelector('canvas').getContext('2d');
function paint(color){ctx.fillStyle=color;ctx.fillRect(0,0,60,40)}
paint('#ffff00');
document.querySelector('canvas').onclick=()=>paint('#00ffff');
</script>""")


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
screen = bytearray()


def click(x, y):
    send(cmd="move", x=x, y=y)
    for down in (True, False):
        send(cmd="button", x=x, y=y, down=down)


try:
    for line in p.stdout:
        if not line.startswith(b"FLIGHT "):
            continue
        v = json.loads(line[7:])
        if "ready" in v:
            send(cmd="size", w=900, h=600, scale=1, bands=True, patches=True)
        if "width" not in v:
            continue
        w, h, y, full = (v[k] for k in ("width", "height", "y", "fullHeight"))
        x, screen_w = v["x"], v["fullWidth"]
        assert 0 <= x < x + w <= screen_w and 0 <= y < y + h <= full
        data = p.stdout.read(w * h * 4)
        assert len(data) == w * h * 4
        if (w, h) == (screen_w, full):
            screen = bytearray(data)
        else:
            assert len(screen) == screen_w * full * 4
            for row in range(h):
                i = ((row + y) * screen_w + x) * 4
                screen[i : i + w * 4] = data[row * w * 4 : (row + 1) * w * 4]
        patch_width = w
        w = screen_w
        send(cmd="ack")

        def rgb(x, y):
            i = (y * w + x) * 4
            return screen[i : i + 3].hex()

        if stage == 4:
            print(
                w,
                full,
                rgb(700, 600),
                [rgb(x, 340) for x in (60, 180, 300)],
                flush=True,
            )
            if (
                (w, full) == (1200, 800)
                and rgb(700, 600) == "1664de"
                and [rgb(x, 340) for x in (60, 180, 300)]
                == ["ff00ff", "00ff00", "00ffff"]
            ):
                stage = 5
                break
            continue
        if (w, full) != (900, 600):
            continue
        color = rgb(400, 300)
        tiles = [rgb(x, 170) for x in (30, 90, 150)]
        print(stage, y, h, color, tiles, flush=True)
        if stage == 0 and tiles == ["ff00ff", "00ff00", "ffff00"]:
            stage = 1
            click(150, 170)
        elif stage == 1 and tiles == ["ff00ff", "00ff00", "00ffff"]:
            print("Canvas update", patch_width, h, flush=True)
            assert patch_width <= 64 and h <= 44, (
                "Small canvas change sent oversized frame"
            )
            stage = 2
            send(cmd="active", on=False)
            send(cmd="active", on=True)
        elif stage == 2 and h == full and tiles[-1] == "00ffff":
            stage = 3
            click(10, 10)
        elif stage == 3 and color == "de6416":
            stage = 4
            send(cmd="back")
            send(cmd="size", w=1200, h=800, scale=2, bands=True, patches=True)
finally:
    timer.cancel()
    p.kill()
    p.wait()
    server.shutdown()
if stage != 5:
    raise SystemExit("Navigation failure at stage " + str(stage))
print("PNG, SVG, canvas patch, tab resume, link, history and 2x scaling passed")
