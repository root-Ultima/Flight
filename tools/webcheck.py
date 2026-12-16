"""Functional checks against Flight's content process. No personal profile."""

import json, os, sys, time, threading, subprocess, queue, concurrent.futures as cf
from pathlib import Path
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

root = Path(__file__).resolve().parents[1]
binary = Path(
    os.getenv(
        "FLIGHT_ENGINE",
        root / "web" / ("flight-web.exe" if os.name == "nt" else "flight-web"),
    )
).resolve()


long_video = "--sustained" in sys.argv


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        if (
            self.path not in ("/begin", "/logout")
            or self.headers.get("Content-Length") != "9"
            or self.rfile.read(9) != b"synthetic"
        ):
            self.send_error(400)
            return
        self.send_response(200)
        cookie = "fixture=active" if self.path == "/begin" else "fixture=; Max-Age=0"
        self.send_header("Set-Cookie", cookie + "; Path=/; HttpOnly; SameSite=Strict")
        self.end_headers()
        self.wfile.write(b"ok")

    def do_GET(self):
        if self.path in ("/session", "/isolated"):
            active = "fixture=active" in self.headers.get("Cookie", "")
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            if self.path == "/isolated":
                state = "shared" if active else "isolated"
                self.wfile.write(
                    f'<!doctype html><div id="flight-result">{state}</div>'.encode()
                )
                return
            self.wfile.write(
                b"""<!doctype html><div id="flight-result">pending</div><script>
            (async()=>{
              const result=document.getElementById('flight-result');
              const active=ACTIVE;
              const step=sessionStorage.getItem("step");
              if(document.cookie.includes('fixture='))return result.textContent='HttpOnly exposed';
              if(!step && !active){
                await fetch('/begin',{method:'POST',body:'synthetic'});
                sessionStorage.setItem('step','reload');location.reload();
              }else if(step==='reload' && active){
                sessionStorage.setItem('step','signed');result.textContent='signed in';
              }else if(step==='signed' && active){
                await fetch('/logout',{method:'POST',body:'synthetic'});
                sessionStorage.setItem('step','logout');location.reload();
              }else result.textContent=step==='logout'&&!active?'session cleared':'unexpected state';
            })()</script>""".replace(b"ACTIVE", b"true" if active else b"false")
            )
            return
        if self.path.startswith("/clip.webm"):
            data = (root / "target/clip.webm").read_bytes()
            mime = "video/webm"
        else:
            data = b"""<!doctype html><title>Flight test</title>
<style>body{margin:0}input{width:260px;height:60px}</style>
<form><input name="q"></form><div id="flight-result">pending</div>
<script>
const result=document.getElementById('flight-result');
document.cookie="flight=1; SameSite=Lax";
document.querySelector("form").onsubmit=e=>{
 e.preventDefault();
 const value=new FormData(e.target).get('q');
 result.textContent=value+" "+(document.cookie.includes('flight=1')?'cookie':'missing')
};
result.textContent="script "+(7*6);
</script>"""
            if self.path in ("/dark", "/native"):
                data += b"""<style>body{background:white;color:black}</style>"""
                if self.path == "/native":
                    data += b"""<style>@media(prefers-color-scheme:dark){
                      body{background:#112233;color:white}}</style>"""
                data += b"""<script>
                setTimeout(()=>{
                  const bg=getComputedStyle(document.body).backgroundColor;
                  result.textContent=matchMedia("(prefers-color-scheme:dark)").matches?bg:"light";
                },500);
                </script>"""
            if self.path == "/rtc":
                data += b"""<script>
                (async()=>{
                  const peers=[new RTCPeerConnection({iceServers:[]}),new RTCPeerConnection({iceServers:[]})];
                  const [a,b]=peers;
                  const pending=[[],[]];
                  peers.forEach((peer,i)=>peer.onicecandidate=({candidate})=>{
                    if(!candidate)return;
                    const other=peers[1-i];
                    if(other.remoteDescription)other.addIceCandidate(candidate);
                    else pending[1-i].push(candidate);
                  });
                  async function describe(i,desc){
                    await peers[i].setRemoteDescription(desc);
                    for(const c of pending[i])await peers[i].addIceCandidate(c);
                  }
                  b.ondatachannel=e=>e.channel.onmessage=m=>{
                    result.textContent="received:"+m.data;
                    peers.forEach(p=>p.close());
                  };
                  const channel=a.createDataChannel("flight");
                  channel.onopen=()=>setTimeout(()=>channel.send("local"),100);

                  await a.setLocalDescription(await a.createOffer());
                  await describe(1,a.localDescription);
                  await b.setLocalDescription(await b.createAnswer());
                  await describe(0,b.localDescription);
                })().catch(e=>result.textContent=String(e));
                </script>"""
            if self.path == "/seek":
                data += b"""<video muted autoplay src="/clip.webm"></video><script>
                const v=document.querySelector("video");
                v.addEventListener("playing",async()=>{
                  v.pause();
                  for(const fraction of [.65,.15]){
                    const target=v.duration*fraction;
                    await new Promise(resolve=>{
                      v.addEventListener("seeked",resolve,{once:true});
                      v.currentTime=target;
                    });
                    if(Math.abs(v.currentTime-target)>.12)return;
                  }
                  const start=v.currentTime;
                  v.ontimeupdate=()=>{if(v.currentTime>start+.15)result.textContent="sought"};
                  await v.play();
                },{once:true});
                </script>"""
            if self.path == "/append":
                data += b"""<video muted loop autoplay></video><script>
                const v = document.querySelector('video'), source=new MediaSource();
                source.addEventListener('sourceopen',async()=>{
                  const b=source.addSourceBuffer('video/webm; codecs="vp8"');
                  const bytes=await (await fetch('/clip.webm')).arrayBuffer();
                  let n=0;
                  b.addEventListener('updateend',()=>{if(n++===0)b.appendBuffer(bytes.slice(6000));else source.endOfStream()});
                  b.appendBuffer(bytes.slice(0,6000))
                });
                v.src=URL.createObjectURL(source);
                </script>"""
            if self.path == "/controls":
                data += b"""<video autoplay muted loop src="/clip.webm"></video>
                <script>
                const media=document.querySelector("video");
                let phase="start";
                media.addEventListener("timeupdate",()=>{
                  if(phase==="start"&&media.currentTime>.15){
                    phase="hold";media.pause();
                    setTimeout(async()=>{
                      if(!media.paused)return;
                      const t=media.currentTime;
                      await new Promise(resolve=>setTimeout(resolve,450));
                      if(!media.paused||Math.abs(media.currentTime-t)>.1)return;
                      phase="resume";await media.play();
                      result.textContent="resuming";
                    },220)
                  }else if(phase==="resume"&&!media.paused&&result.textContent==="resuming"){
                    phase="done";result.textContent="resumed";
                  }
                });
                </script>"""
            if self.path == "/movie":
                data += b'<video autoplay muted loop src="/clip.webm"></video>'
            mime = "text/html"
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def check(item):
    name, url = item
    env = dict(
        os.environ, GST_PLUGIN_SYSTEM_PATH_1_0=str(binary.parent / "lib/gstreamer-1.0")
    )
    if os.name == "nt":
        env["PATH"] = str(binary.parent / "bin") + os.pathsep + env["PATH"]
    # Only the child renderer inherits this sink policy.
    sinks = ("wasapisink", "wasapi2sink", "directsoundsink", "osxaudiosink",
             "pulsesink", "alsasink", "pipewiresink", "jackaudiosink", "oss4sink", "osssink")
    env["GST_PLUGIN_FEATURE_RANK"] = ",".join(name + ":NONE" for name in sinks)
    started = time.monotonic()
    p = subprocess.Popen(
        [str(binary), url, "--probe"],
        cwd=binary.parent,
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        creationflags=0x08000000 if os.name == "nt" else 0,
    )
    messages = queue.Queue()

    def read():
        for line in p.stdout:
            if line.startswith(b"FLIGHT "):
                try:
                    messages.put(json.loads(line[7:]))
                except ValueError:
                    pass

    threading.Thread(target=read, daemon=True).start()

    def send(cmd, **more):
        p.stdin.write((json.dumps(dict(cmd=cmd, **more)) + "\n").encode())
        p.stdin.flush()

    report = {"case": name, "ok": False}
    sample = {}
    typed = False
    measured = False
    sent = 0
    frames = set()
    logs = []
    last_probe = 0
    high = 0.0
    last_advance = None
    native_last = 0
    decoded = 0
    try:
        while (
            time.monotonic() - started
            < ((90 if long_video else 42) if name in ("youtube", "search") else 24)
            and p.poll() is None
        ):
            if time.monotonic() - last_probe > 0.65:
                send("probe")
                last_probe = time.monotonic()
            try:
                m = messages.get(timeout=0.3)
            except queue.Empty:
                continue
            if "frame" in m:
                if sample.get("canvas") or (sample.get("video") or 0) > 0:
                    frames.add(m["frame"])
                continue
            if "console" in m and len(logs) < 8:
                logs.append(m["console"])
            if "ready" in m:
                report["startup_s"] = round(time.monotonic() - started, 2)
            if "status" in m:
                report["status"] = m["status"]
            if "error" in m:
                report["error"] = m["error"]
                break
            if "graphics" in m:
                report["graphics"] = m["graphics"]
                report["ok"] = "Boolean(true)" in m["graphics"]
                break
            if not m.get("result"):
                continue
            sample = m["result"]
            if "first_s" not in report:
                report["first_s"] = round(time.monotonic() - started, 2)
            if name == "graphics":
                if not measured:
                    send("graphics")
                    measured = True
                continue
            if name == "search" and "results" not in report:
                results = sample.get("search") or {}
                rect = results.get("target")
                if rect and results["thumbnails"] and 0 <= rect["top"] < 670:
                    x = rect["left"] + rect["width"] / 2
                    y = min(665, rect["top"] + rect["height"] / 2)
                    send("move", x=x, y=y)
                    for down in (True, False):
                        send("button", x=x, y=y, down=down)
                    report["results"] = results
                continue
            if name in ("native", "dark"):
                expected = "rgb(17, 34, 51)" if name == "native" else "rgb(20, 22, 26)"
                report["ok"] = sample.get("fixture") == expected
            elif name == "rtc":
                report["ok"] = sample.get("fixture") == "received:local"
            elif name == "seek":
                report["ok"] = sample.get("fixture") == "sought"
            elif name == "controls":
                report["ok"] = (
                    sample.get("fixture") == "resumed"
                    and sample.get("videoWidth", 0) > 0
                    and len(frames) >= 3
                )
            elif name == "isolated":
                report["ok"] = sample.get("fixture") == "isolated"
            elif name == "session":
                if sample.get("fixture") == "signed in" and "isolated" not in report:
                    other = check(("isolated", url.rsplit("/", 1)[0] + "/isolated"))
                    report["isolated"] = other["ok"]
                    send("reload")
                report["ok"] = sample.get(
                    "fixture"
                ) == "session cleared" and report.get("isolated", False)
            elif name == "input":
                if not typed and sample.get("fixture") == "script 42":
                    typed = True
                    send("move", x=22, y=22)
                    send("button", down=True, x=22, y=22)
                    send("button", down=False, x=22, y=22)
                    time.sleep(0.25)
                    for char in "rust":
                        for down in (True, False):
                            send("key", key=char, down=down, text=True)
                    for down in (True, False):
                        send("key", key="Enter", down=down)
                report["ok"] = sample.get("fixture") == "rust cookie"
            elif name in ("video", "youtube", "append", "search"):
                b = sample.get("button")
                if name in ("youtube", "search") and b and b["width"] and not sent:
                    sent = 1
                    x, y = b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
                    send("move", x=x, y=y)
                    for down in (True, False):
                        send("button", x=x, y=y, down=down)
                report["ok"] = (
                    (sample.get("video") or 0)
                    > ((50 if long_video else 10) if name in ("youtube", "search") else 0.25)
                    and sample.get("videoWidth", 0) > 0
                    and len(frames) >= 3
                )
            elif name in ("discord", "login"):
                report["ok"] = (
                    sample.get("inputs", 0) >= 2 and "Discord" in sample["name"]
                )
            elif name == "three":
                report["ok"] = sample.get("canvas", False) and len(frames) >= 3
            else:
                report["ok"] = bool(
                    sample.get("body", 0) > 80 and sample.get("links", 0) > 0
                )
            if name in ("youtube", "search"):
                t = time.monotonic() - started
                value = sample.get("video") or 0
                report.setdefault("progress", []).append(round(value, 2))
                stream = sample.get("stream") or {}
                if stream.get("audioTime") is not None:
                    report.setdefault("audio_s", []).append(round(stream["audioTime"], 3))
                    report.setdefault("drift_s", []).append(round(stream["drift"], 3))
                native = sample.get("nativeTime") or 0
                if (
                    sample.get("videoWidth", 0) > 0
                    and not sample.get("seeking")
                    and not sample.get("paused")
                ):
                    decoded += max(0, min(native - native_last, 1.5))
                native_last = native
                report["native_progress_s"] = round(decoded, 2)
                if value > 0.25:
                    report.setdefault("playback_s", round(t, 2))
                if last_advance is not None:
                    report["max_gap_s"] = max(
                        report.get("max_gap_s", 0), round(t - last_advance, 2)
                    )
                if value > max(0.25, high + 0.05):
                    last_advance = t
                    high = value
                elif value < high - 1:
                    report["clock_regressed"] = True
                if report["ok"] and stream.get("audioState"):
                    report["ok"] = (
                        stream.get("audioTime", 0) > 5
                        and not stream["audioState"][3]
                    )
                if long_video:
                    audio = report.get("audio_s", [])
                    report["audio_progress"] = (
                        bool(audio) and audio[-1] > 48
                        and abs(audio[-1] - value) < 1.0
                        and not stream["audioState"][3]
                    )
                    report["ok"] = (
                        report["ok"]
                        and report["audio_progress"]
                        and decoded > 45
                        and report.get("max_gap_s", 0) < 3
                        and not report.get("clock_regressed")
                        and not sample.get("mediaError")
                    )
            if report["ok"]:
                break
    except (OSError, BrokenPipeError):
        pass
    finally:
        if p.poll() is None:
            p.kill()
        else:
            report["exit"] = p.returncode
        p.wait()
        try:
            p.stdin.close()
        except OSError:
            pass
    report["sample"] = sample
    report["console"] = logs
    report["frames"] = len(frames)
    print(
        name,
        report["ok"],
        report.get("status"),
        report.get("exit"),
        str(sample)[:270],
        flush=True,
    )
    return report


if __name__ == "__main__":
    server = ThreadingHTTPServer(("127.0.0.1", 0), Fixture)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    local = "http://127.0.0.1:" + str(server.server_port)
    sites = {
        "native": local + "/native",
        "dark": local + "/dark",
        "search": "https://www.youtube.com/results?search_query=big+buck+bunny",
        "rtc": local + "/rtc",
        "input": local,
        "session": local + "/session",
        "graphics": local,
        "example": "https://example.com/",
        "wikipedia": "https://en.wikipedia.org/wiki/Rust_(programming_language)",
        "github": "https://github.com/rust-lang/rust",
        "mdn": "https://developer.mozilla.org/en-US/docs/Web/JavaScript",
        "rust": "https://www.rust-lang.org/",
        "news": "https://news.ycombinator.com/",
        "python": "https://www.python.org/",
        "google": "https://www.google.com/",
        "login": "https://discord.com/login",
        "discord": "https://discord.com/app",
        "three": "https://threejs.org/examples/webgl_geometry_cube.html",
        "youtube": "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
    }
    if (root / "target/clip.webm").exists():
        sites["seek"] = local + "/seek"
        sites["controls"] = local + "/controls"
        sites["video"] = local + "/movie"
        sites["append"] = local + "/append"
    with cf.ThreadPoolExecutor(max_workers=2) as pool:
        results = list(
            pool.map(
                check,
                [
                    (k, sites[k])
                    for k in (
                        list(sites)
                        if "--all" in sys.argv
                        else (
                            [k for k in sys.argv[1:] if k != "--sustained"]
                            or (
                                ["youtube"]
                                if long_video
                                else ["youtube", "discord", "three"]
                            )
                        )
                    )
                ],
            )
        )
    server.shutdown()
    (root / "outputs").mkdir(exist_ok=True)
    (
        root / ("outputs/sustained.json" if long_video else "outputs/engine.json")
    ).write_text(json.dumps(results, indent=2), encoding="utf8")
    sys.exit(int(any(not r["ok"] for r in results)))
