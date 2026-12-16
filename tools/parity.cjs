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
  res.writeHead(200, { "Content-Type": "text/html" });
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
      example: "https://example.com/",
      discord: "https://discord.com/login",
    })) {
      const page = await browser.newPage({
        viewport: { width, height },
        deviceScaleFactor: 1,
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
        await compare(name);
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
      results.chromeContrast.dark > 5000 &&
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
