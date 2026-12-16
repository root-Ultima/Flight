// External reference test only. Run from the repository root.
const fs = require("node:fs"),
  http = require("node:http"),
  { spawn } = require("node:child_process");
const { setTimeout: wait } = require("node:timers/promises");
const { chromium } = require("playwright-core"),
  { PNG } = require("pngjs");
const dir = "outputs/parity/";
fs.mkdirSync(dir, { recursive: true });
const width = 1080,
  height = 680;
const server = http.createServer((req, res) => {
  if (req.url === "/clip.webm") {
    const bytes = fs.readFileSync("target/clip.webm");
    const range = /^bytes=(\d+)-(\d*)$/.exec(req.headers.range || "");
    const headers = {"Content-Type":"video/webm","Accept-Ranges":"bytes"};
    if(range){
      const start=Number(range[1]),end=Math.min(bytes.length-1,Number(range[2]||bytes.length-1));
      if(start>end){res.writeHead(416,{"Content-Range":"bytes */"+bytes.length});return res.end();}
      res.writeHead(206,{...headers,"Content-Length":end-start+1,
        "Content-Range":"bytes "+start+"-"+end+"/"+bytes.length});
      return res.end(bytes.subarray(start,end+1));
    }
    res.writeHead(200, {...headers,"Content-Length":bytes.length});
    return res.end(bytes);
  }
  res.writeHead(200, { "Content-Type": "text/html" });
  if (req.url === "/motion") return res.end(`<!doctype html>
    <style>body{margin:0;background:#123}canvas,video{display:block;width:320px;height:180px}</style>
    <canvas width="320" height="180"></canvas><video muted preload="auto" src="/clip.webm"></video>
    <script>
    const canvas=document.querySelector("canvas"), gl=canvas.getContext("webgl2"),
      video=document.querySelector("video");
    function draw(r,g,b) {gl.clearColor(r,g,b,1);gl.clear(gl.COLOR_BUFFER_BIT)}
    draw(1,0,0);
    let held=false;
    onkeydown=e=>{if(e.code==="KeyW")held=true};
    onkeyup=e=>{if(e.code==="KeyW")held=false};
    canvas.onmousedown=()=>{if(held)requestAnimationFrame(()=>draw(0,1,0))};
    video.onloadedmetadata=()=>{video.currentTime=video.duration*.7};
    video.onseeked=()=>{
      if(video.currentTime>video.duration*.6) video.currentTime=video.duration*.2;
      else if(Math.abs(video.currentTime-video.duration*.2)<.15)
        document.body.style.background="#113355";
    };
    </script>`);

  res.end(`<!doctype html><style>body{margin:0;background:#123;height:2000px}button{position:absolute;left:40px;top:40px;width:150px;height:60px;border:none;background:#cc3300;color:white;font:20px Arial}#box{position:absolute;top:300px;width:100%;height:300px;background:#008877}</style>
 <svg xmlns="http://www.w3.org/2000/svg" style="position:absolute;left:250px;top:40px" width="80" height="60" viewBox="0 0 80 60"><path fill="#00ff00" d="M0 0H80V60H0Z"/></svg>
 <button onclick="this.style.background='#00aa00';this.textContent='Clicked'">Click</button><div id=box></div>
 <script>onkeydown=e=>{if(e.code==='KeyA')box.style.background='#5555ff'}</script>`);
});
function launch(url) {
  const p = spawn(
    require("path").resolve(
      process.platform === "win32" ? "web/flight-web.exe" : "web/flight-web",
    ),
    [url],
    {
      windowsHide: true,
      env: {
        ...Object.fromEntries(
          Object.entries(process.env).filter(
            ([k]) => !/TOKEN|SECRET|PASSWORD|API_KEY/i.test(k),
          ),
        ),
        ...(process.platform === "win32"
          ? {
              GST_PLUGIN_SYSTEM_PATH_1_0: require("path").resolve(
                "web/lib/gstreamer-1.0",
              ),
            }
          : {}),
      },
    },
  );
  const send = (v) => p.stdin.write(JSON.stringify(v) + "\n");
  let frame,
    buf = Buffer.alloc(0),
    pending;
  p.stdin.on("error", () => {});
  p.stderr.resume();
  p.stdout.on("data", (data) => {
    buf = Buffer.concat([buf, data]);
    while (buf.length) {
      if (pending) {
        if (buf.length < pending) break;
        frame = Buffer.from(buf.subarray(0, pending));
        buf = buf.subarray(pending);
        pending = 0;
        send({ cmd: "ack" });
        continue;
      }
      const end = buf.indexOf(10);
      if (end < 0) break;
      const line = buf.toString("utf8", 0, end);
      buf = buf.subarray(end + 1);
      if (!line.startsWith("FLIGHT ")) continue;
      const msg = JSON.parse(line.slice(7));
      if (msg.ready) send({ cmd: "size", w: width, h: height, scale: 1 });
      if (msg.width) {
        if (msg.width !== width || msg.height !== height)
          throw Error("viewport");
        pending = width * height * 4;
      }
    }
  });
  return { send, stop: () => p.kill(), frame: () => frame };
}
async function run() {
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const browser = await chromium.launch({ channel: "chrome", headless: true, args: ["--mute-audio"] });
  const results = {};
  try {
    for (const [name, url] of Object.entries({
      controls: "http://127.0.0.1:" + server.address().port,
      ...(fs.existsSync("target/clip.webm") ? {motion:"http://127.0.0.1:"+server.address().port+"/motion"} : {}),
      ...(process.argv.includes("--local") ? {} : {
      three: "https://threejs.org/examples/webgl_geometry_cube.html",
      example: "https://example.com/",
      discord: "https://discord.com/login"}),
    })) {
      const page = await browser.newPage({
        viewport: { width, height },
        deviceScaleFactor: 1, colorScheme: "dark",
      });
      const live = launch(url);
      async function compare(key) {
        const chrome = PNG.sync.read(await page.screenshot());
        const data = live.frame();
        if (!data || chrome.width !== width || chrome.height !== height)
          throw Error("No matching viewport");
        // Login codes are unique to a session. Measure contrast, then redact before writing.
        if (key === "discord") {
          for (const [label, bytes] of Object.entries({
            flight: data,
            chrome: chrome.data,
          })) {
            let dark = 0,
              bright = 0;
            for (let y = 180; y < 360; y++)
              for (let x = 690; x < 880; x++) {
                const i = 4 * (y * width + x);
                dark += bytes[i] < 30;
                bright += bytes[i] > 240;
              }
            results[label + "Contrast"] = { dark, bright };
            console.log(label, dark, bright);
          }
        }
        const diff = Buffer.alloc(data.length);
        let changed = 0,
          exact = 0,
          pixels = 0;
        for (let i = 0; i < data.length; i += 4) {
          const x = (i / 4) % width,
            y = Math.floor(i / 4 / width);
          if (key === "discord" && y >= 170 && y < 370 && x >= 675 && x < 900)
            continue;
          pixels++;
          let max = 0;
          for (let j = 0; j < 3; j++)
            max = Math.max(max, Math.abs(data[i + j] - chrome.data[i + j]));
          if (max) exact++;
          if (max > 12) changed++;
          diff[i] = max;
          diff[i + 3] = 255;
        }
        for (const [label, bytes] of Object.entries({
          flight: data,
          chrome: chrome.data,
          diff,
        })) {
          if (key === "discord")
            for (let y = 170; y < 370; y++)
              bytes.fill(128, (y * width + 675) * 4, (y * width + 900) * 4);
          fs.writeFileSync(
            dir + key + "-" + label + ".png",
            PNG.sync.write({ width, height, data: bytes }),
          );
        }
        results[key] = { different: exact, above12: changed, pixels };
        console.log(key, results[key]);
      }
      try {
        await page.goto(url, { waitUntil: "domcontentloaded", timeout: 25000 });
        await wait(name === "discord" ? 14000 : 2500);
        if (name==="motion") {
          await page.keyboard.down("w");
          live.send({cmd:"key",key:"w",code:"KeyW",text:true,down:true});
          await page.mouse.click(70,70);
          live.send({cmd:"move",x:70,y:70});
          for (const down of [true,false]) live.send({cmd:"button",x:70,y:70,down});
          await page.keyboard.up("w");
          live.send({cmd:"key",key:"w",code:"KeyW",text:true,down:false});
          await wait(500);
        }
        if(name==="three"){
          await wait(4000);
          const initial=live.frame();
          const first=await page.screenshot();
          await wait(700);
          if(!initial || initial.equals(live.frame()) || first.equals(await page.screenshot()))
            throw Error("Three.js animation stopped");
        }
        await compare(name);
        if(name==="motion") {
          for(const image of [live.frame(),PNG.sync.read(await page.screenshot()).data]){
            if(image.readUInt32BE(4*(70*width+70))!==0x00ff00ff) throw Error("WebGL input");
            if(image.readUInt32BE(4*(400*width+400))!==0x113355ff) throw Error("Seek");
          }
        }
        if (
          name === "controls" &&
          live.frame().readUInt32BE(4 * (60 * width + 270)) !== 0x00ff00ff
        )
          throw Error("Missing SVG");
        if (name === "controls") {
          await page.mouse.click(80, 65);
          live.send({ cmd: "move", x: 80, y: 65 });
          for (const down of [true, false])
            live.send({ cmd: "button", down, x: 80, y: 65 });
          await wait(400);
          await compare("click");
          await page.keyboard.press("a");
          for (const down of [true, false])
            live.send({ cmd: "key", key: "a", text: true, down });
          await wait(400);
          await compare("key");
          await page.mouse.wheel(0, 180);
          live.send({ cmd: "wheel", dy: -180, x: 80, y: 65 });
          await wait(700);
          await compare("scroll");
        }
      } finally {
        live.stop();
        await page.close();
      }
    }
    fs.writeFileSync(dir + "metrics.json", JSON.stringify(results, null, 2));
    if (
      results.scroll.different ||
      results.key.above12 > 3000 ||
      results.click.above12 > 1000
    )
      throw Error("Input mismatch");
    if (
      results.chromeContrast?.dark > 5000 &&
      results.flightContrast.dark < 5000
    )
      throw Error("Missing high-contrast graphic");
  } finally {
    await browser.close();
  }
}
run()
  .catch((e) => {
    console.error(e);
    process.exitCode = 1;
  })
  .finally(() => server.close());
