// Offline SourceBuffer tests. The synthetic blocks test indexing only, not decoding.
const assert = require("node:assert/strict");
const { once } = require("node:events");
global.window = global;
class Element extends EventTarget {
  get currentTime() {
    return this.t || 0;
  }
  set currentTime(v) {
    this.t = v;
  }
  get src() {
    return this.url;
  }
  set src(s) {
    this.url = s;
  }
  canPlayType() {
    return "probably";
  }
}
global.HTMLMediaElement = Element;
global.document = { createElement: () => new Element() };
require("../engine/src/media.js");
function cluster(t) {
  const block = (delta) => [0xa3, 0x85, 0x81, 0, delta, 0x80, 0];
  const payload = [0xe7, 0x82, t >> 8, t & 255, ...block(0), ...block(40)];
  return Uint8Array.from([31, 67, 182, 117, 128 | payload.length, ...payload]);
}
async function test() {
  const el = new Element(),
    ms = new MediaSource();
  const opened = once(ms, "sourceopen");
  const url = URL.createObjectURL(ms);
  el.src = url;
  await opened;
  URL.revokeObjectURL(url);
  const b = ms.addSourceBuffer("video/webm");
  async function append(data) {
    const done = once(b, "updateend");
    b.appendBuffer(data);
    await done;
  }
  const a = cluster(0),
    c = cluster(80);
  await append(a.subarray(0, 14));
  assert.equal(b.buffered?.length || 0, 0);
  await append(Uint8Array.from([...a.subarray(14), ...c, ...cluster(160)]));
  assert.equal(b.buffered.length, 1);
  assert.equal(b.buffered.start(0), 0);
  assert.equal(b.buffered.end(0), 0.2);
  const retained = b.retained;
  await append(c);
  assert.equal(b.retained, retained);
  assert.throws(() => b.buffered.start(1), { name: "IndexSizeError" });
  const count = b.segments.length;
  const ended = once(b, "updateend");
  b.appendBuffer(cluster(240));
  b.abort();
  await ended;
  assert.equal(b.updating, false);
  assert.equal(b.segments.length, count);
  el.paused = true;
  b.base = 0.16;
  b.until = 0.2;
  el.currentTime = 0.02;
  el.dispatchEvent(new Event("canplay"));
  assert.equal(b.base, 0);
  assert.equal(el.currentTime, 0.02);
  b.until = 0.04;
  el.currentTime = 0.17;
  el.currentTime = 0.18;
  el.dispatchEvent(new Event("canplay"));
  assert.equal(b.base, 0.16);
  assert.equal(el.currentTime, 0.18);
  const closed = once(ms, "sourceclose");
  el.src = "";
  await closed;
  assert.equal(b.retained, 0);
  assert.equal(ms.readyState, "closed");
  console.log(
    "Split and combined clusters, duplicates, abort and detachment passed",
  );
}
test().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
