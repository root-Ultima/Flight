// Experimental segment adapter for WebM and fragmented MP4.
// Uses a capped, document-local buffer. No remote fetching or key handling.
(() => {
  if ("MediaSource" in window) return;
  const sources = new Map();
  const attached = new WeakMap();
  const stats = (window.__flightMediaStats = {
    created: 0,
    attached: 0,
    types: [],
    appends: 0,
    bytes: 0,
    flushed: 0,
    rejected: 0,
  });
  // Track complete, single-track WebM clusters and fragmented MP4 segments.
  // Never use the file's declared duration as a substitute for buffered time.
  function webm(bytes, track) {
    const uint = (i, n) => {
      let value = 0;
      while (n--) value = value * 256 + bytes[i++];
      return value;
    };
    function element(i) {
      function vint(id) {
        const b = bytes[i++];
        if (!b) throw Error("missing vint");
        const n = Math.clz32(b) - 24;
        if (i + n > bytes.length) throw Error("split vint");
        const v = (id ? b : b & (127 >> n)) * 256 ** n + uint(i, n);
        i += n;
        return v;
      }
      const id = vint(true),
        size = vint(false);
      return [id, i, i + size];
    }
    let from = Infinity,
      to = -1;
    for (let i = 0; i < bytes.length;) {
      const [id, start, end] = element(i);
      if (id === 0x18538067) {
        i = start;
        continue;
      }
      if (end > bytes.length) break;
      if (id === 0x1549a966 || id === 0x1f43b675) {
        let base = 0;
        for (let j = start; j < end;) {
          const [key, a, b] = element(j);
          if (b > end) break;
          if (key === 0x2ad7b1 && b - a <= 8)
            track.scale = uint(a, b - a) / 1e9;
          if (key === 0xe7 && b - a <= 8) {
            base = uint(a, b - a);
            track.clock = { a, b, ticks: base };
          }
          if (key === 0xa3 && b - a >= 4 && bytes[a] >= 128) {
            const time = base + ((uint(a + 1, 2) << 16) >> 16);
            from = Math.min(from, time);
            to = Math.max(to, time);
          }
          j = b;
        }
      }
      i = end;
    }
    const scale = track.scale || 0.001;
    if (to >= from) return [from * scale, to * scale];
  }
  function mp4(bytes, track) {
    const d = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
    const u = (i) => d.getUint32(i);
    const wide = (i) => u(i) * 4294967296 + u(i + 4);
    let duration = 0,
      base,
      def = 0,
      media = false;
    function boxes(start, end, depth) {
      if (depth > 5) return;
      for (let i = start; i + 8 <= end;) {
        const n = u(i),
          b = i + n,
          p = i + 8;
        if (n < 8 || b > end) break;
        const tag = String.fromCharCode(...bytes.subarray(i + 4, p));
        if (["moov", "trak", "mdia", "moof", "traf"].includes(tag))
          boxes(p, b, depth + 1);
        if (tag === "mdat") media = true;
        if (tag === "mdhd") track.timescale = u(p + (bytes[p] ? 20 : 12));
        if (tag === "tfdt") {
          base = bytes[p] ? wide(p + 4) : u(p + 4);
          track.clock = { a: p + 4, b: p + (bytes[p] ? 12 : 8), ticks: base };
        }
        if (tag === "tfhd") {
          const flags = u(p);
          if (flags & 8)
            def = u(p + 8 + (flags & 1 ? 8 : 0) + (flags & 2 ? 4 : 0));
        }
        if (tag === "trun") {
          const flags = u(p),
            count = u(p + 4);
          let offset = p + 8 + (flags & 1 ? 4 : 0) + (flags & 4 ? 4 : 0);
          const stride =
            (flags & 256 ? 4 : 0) +
            (flags & 512 ? 4 : 0) +
            (flags & 1024 ? 4 : 0) +
            (flags & 2048 ? 4 : 0);
          if (offset + count * stride > b || count > 65536) return;
          if (flags & 256)
            for (let k = 0; k < count; k++, offset += stride)
              duration += u(offset);
          else duration += def * count;
        }
        i = b;
      }
    }
    boxes(0, bytes.length, 0);
    if (media && track.timescale && base != null && duration)
      return [base / track.timescale, (base + duration) / track.timescale];
  }
  function ranges(list) {
    function at(i) {
      if (!list[i]) throw new DOMException("Outside buffer", "IndexSizeError");
      return list[i];
    }
    return {
      length: list.length,
      start: (i) => at(i)[0],
      end: (i) => at(i)[1],
    };
  }
  function indexSegment(track, bytes) {
    try {
      const web = track.type.endsWith("webm");
      if (
        web &&
        bytes.length >= 4 &&
        bytes[0] === 26 &&
        bytes[1] === 69 &&
        bytes[2] === 223 &&
        bytes[3] === 163
      ) {
        track.init = bytes;
        stats.init = (stats.init || 0) + 1;
      }
      const header =
        bytes.length >= 8 &&
        (web
          ? bytes[0] === 31 &&
            bytes[1] === 67 &&
            bytes[2] === 182 &&
            bytes[3] === 117
          : bytes[4] === 109 &&
            bytes[5] === 111 &&
            bytes[6] === 111 &&
            bytes[7] === 102);
      if (header) {
        track.parts = [];
        track.partBase = track.size;
        track.first = track.chunks.length - 1;
        track.clock = null;
        track.expected = 0;
        if (web && bytes.length >= 12 && bytes[4]) {
          const size = Math.clz32(bytes[4]) - 24;
          let n = bytes[4] & (127 >> size);
          for (let j = 0; j < size; j++) n = n * 256 + bytes[5 + j];
          if (n < 16777216) track.expected = 5 + size + n;
        }
      }

      if (track.parts) {
        track.parts.push(bytes);
        if (
          track.expected &&
          track.size + bytes.length - track.partBase < track.expected
        )
          return;
        if (track.parts.length > 1) {
          const size = track.parts.reduce((n, a) => n + a.length, 0);
          if (size > 16777216 || track.parts.length > 2048) {
            track.parts = null;
            return;
          }
          bytes = new Uint8Array(size);
          let i = 0;
          for (const part of track.parts) {
            bytes.set(part, i);
            i += part.length;
          }
        }
      }
      const time = web ? webm(bytes, track) : mp4(bytes, track);
      if (!time) return;
      track.parts = null;
      const [start, end] = time.map((t) => t + track.timestampOffset);
      if (!Number.isFinite(end) || start < 0 || end <= start) return;
      if (track.clock && track.first != null) {
        if (
          track.segments.some(
            (part) => part.start === start && part.end === end,
          )
        ) {
          const duplicate = track.chunks.splice(track.first);
          track.retained -= duplicate.reduce((n, c) => n + c.length, 0);
          stats.duplicates = (stats.duplicates || 0) + 1;
          track.first = null;
          return;
        }

        track.segments.push({
          start,
          end,
          init: track.init,
          first: track.first,
          last: track.chunks.length,
          ...track.clock,
        });
        track.first = null;
      }
      const previous = track.times.at(-1);
      if (previous && start >= previous[0] && start <= previous[1] + 0.08)
        previous[1] = Math.max(end, previous[1]);
      else if (!previous || start > previous[1]) track.times.push([start, end]);
      stats[track.type] = track.times.at(-1)[1];
    } catch {
      /* Unsupported or incomplete container. Native decoding still runs. */
    }
  }

  function mediaFor(source, type) {
    if (!type.startsWith("audio/")) return source.element;
    if (!source.audio) {
      const a = (source.audio = document.createElement("audio")),
        v = source.element;
      let catchUp;
      const sync = (source.sync = (event) => {
        if (a.muted !== v.muted) a.muted = v.muted;
        if (a.volume !== v.volume) a.volume = v.volume;
        if (a.playbackRate !== v.playbackRate) a.playbackRate = v.playbackRate;
        stats.audioTime = a.currentTime;
        stats.audioState = [a.readyState, a.paused, a.seeking, a.error?.code];
        stats.drift = a.currentTime - v.currentTime;
        if (!a.currentSrc || a.readyState < 2) return;
        // Fragmented MP4 snapshots can reject a seek during decoder rollover.
        // Hold leading audio briefly instead of repeatedly seeking both tracks.
        clearTimeout(catchUp);
        const delta = a.currentTime - v.currentTime;
        if (event?.type === "seeked" && !a.seeking && Math.abs(delta) > 1) {
          const track = source.sourceBuffers.find(b => b.el === a);
          if (track && v.currentTime >= track.base && v.currentTime < track.until)
            a.currentTime = v.currentTime;
        }
        if (!v.paused && !v.ended && delta > 0.35 && !a.seeking) {
          a.pause();
          catchUp = setTimeout(sync, 150);
          return;
        }
        if (v.paused || v.ended) a.pause();
        else if (a.paused) a.play().catch(() => {});
      });
      for (const e of [
        "volumechange",
        "playing",
        "pause",
        "ended",
        "timeupdate",
        "ratechange",
        "seeked",
      ])
        v.addEventListener(e, sync);
      source.cancelSync = () => clearTimeout(catchUp);
      a.preload = "auto";
      a.addEventListener("canplay", sync);
      sync();
    }
    return source.audio;
  }
  const make = URL.createObjectURL.bind(URL);
  const release = URL.revokeObjectURL.bind(URL);
  const desc = Object.getOwnPropertyDescriptor(
    HTMLMediaElement.prototype,
    "src",
  );
  const evt = (target, type) => {
    const e = new Event(type);
    target.dispatchEvent(e);
    target["on" + type]?.call(target, e);
  };
  const nativeClock = Object.getOwnPropertyDescriptor(
    HTMLMediaElement.prototype,
    "currentTime",
  );
  function tail(track, segment, stop) {
    const chunks = segment.init
      ? [segment.init]
      : track.chunks.slice(0, track.segments[0].first);
    for (const part of track.segments) {
      if (part.first < segment.first) continue;
      if (part.first >= stop) break;
      const prefix = track.chunks[part.first];
      if (part.b > prefix.length || part.ticks < segment.ticks) return null;
      const bytes = prefix.slice(0, part.b);
      let relative = part.ticks - segment.ticks;
      for (let i = part.b - 1; i >= part.a; i--) {
        bytes[i] = relative % 256;
        relative = Math.floor(relative / 256);
      }
      chunks.push(bytes, prefix.subarray(part.b));
      for (let j = part.first + 1; j < part.last; j++)
        chunks.push(track.chunks[j]);
    }
    return chunks;
  }
  class SourceBuffer extends EventTarget {
    constructor(source, type) {
      super();
      this.source = source;
      this.epoch = 0;
      this.el = mediaFor(source, type);
      this.type = type.split(";")[0];
      this.mode = "segments";
      this.base = 0;
      const track = this;
      Object.defineProperty(this.el, "currentTime", {
        configurable: true,
        get() {
          return track.base + nativeClock.get.call(this);
        },
        set(t) {
          const target = Number(t);
          if (!Number.isFinite(target)) throw new TypeError("Invalid media time");
          if (track.el === source.element) {
            for (const other of source.sourceBuffers)
              if (other !== track) other.seek(target);
          }
          track.seek(target);
        },
      });

      this.segments = [];
      this.times = [];
      this.parts = null;
      this.chunks = [];
      this.pendingResume = false;
      this.el.addEventListener(
        "timeupdate",
        (this.tick = () => {
          if (
            !this.el.seeking &&
            (this.size > this.latest ||
              this.published < this.segments.at(-1)?.last) &&
            this.el.currentTime > 0 &&
            this.until &&
            this.until - this.el.currentTime < 0.45
          )
            this.flush();
        }),
      );
      this.el.addEventListener(
        "ended",
        (this.finished = () => {
          if (
            this.size > this.latest ||
            this.published < this.segments.at(-1)?.last
          ) {
            this.pendingResume = true;
            this.flush();
          }
        }),
      );
      this.el.addEventListener(
        "waiting",
        (this.waiting = () => {
          if (
            (this.size > this.latest ||
              this.published < this.segments.at(-1)?.last) &&
            this.el.currentTime > 0
          )
            this.flush();
        }),
      );
      // Recover one stalled first frame without overriding a user pause.
      this.watchStart = () => {
        clearTimeout(this.startTimer);
        if (this.retried || this.el !== source.element || this.el.currentTime >= 0.1) return;
        const generation = this.epoch;
        this.startTimer = setTimeout(() => {
          const el = this.el;
          if (generation !== this.epoch || el.paused || el.ended || el.seeking ||
              el.currentTime >= 0.1 || this.updating || !this.segments.length) return;
          this.retried = true;
          this.flush(this.segments[0], this.segments[0].start);
        }, 3000);
      };
      this.el.addEventListener("playing", this.watchStart);
      this.size = 0;
      this.retained = 0;
      this.timestampOffset = 0;
      this.appendWindowStart = 0;
      this.appendWindowEnd = Infinity;
      this.updating = false;
    }
    get buffered() {
      return this.times.length
        ? ranges(this.times.map((r) => r.slice()))
        : this.el.buffered;
    }
    seek(target) {
      if (target < this.base || target >= this.until) {
        const segment = this.segments.find(s => s.start <= target && target < s.end);
        if (segment) {
          if (this.updating) this.pendingSeek = target;
          else this.flush(segment, target);
          return;
        }
      }
      this.pendingSeek = undefined;
      // While the replacement decoder is opening, the last scrub wins.
      if (this.openingSeek !== undefined) {
        this.openingSeek = target;
        return;
      }
      nativeClock.set.call(this.el, Math.max(0, target - this.base));
    }
    dispose() {
      clearTimeout(this.startTimer);
      this.el.removeEventListener("playing", this.watchStart);
      clearTimeout(this.timer);
      clearTimeout(this.updateTask);
      this.el.removeEventListener("timeupdate", this.tick);
      this.el.removeEventListener("ended", this.finished);
      this.el.removeEventListener("waiting", this.waiting);
      if (this.previous) release(this.previous);
      this.init = null;
      this.chunks = [];
      this.times = [];
      this.parts = null;
      this.segments = [];
      this.retained = 0;
      this.latest = -1;
      this.epoch++;
      delete this.el.currentTime;
    }
    trim(before) {
      const i = this.segments.findIndex((s) => s.end > before);
      if (i < 1) return;
      const start = this.segments[0].first;
      const end = this.segments[i].first;
      const count = end - start;
      for (const b of this.chunks.splice(start, count))
        this.retained -= b.length;
      this.segments.splice(0, i);
      for (const s of this.segments) {
        s.first -= count;
        s.last -= count;
      }
      if (this.first != null) this.first -= count;
      if (this.published != null)
        this.published = Math.max(start, this.published - count);
      this.times = this.times.filter((r) => r[1] > this.segments[0].start);
      if (this.times.length) this.times[0][0] = this.segments[0].start;
      stats.evicted = (stats.evicted || 0) + count;
    }
    ingest(bytes) {
      const store = (chunk) => {
        const copy =
          chunk.byteLength === chunk.buffer.byteLength ? chunk : chunk.slice();
        this.chunks.push(copy);
        indexSegment(this, copy);
        this.size += chunk.length;
        this.retained += chunk.length;
      };
      if (!this.type.endsWith("webm")) return store(bytes);
      let i = 0;
      while (i < bytes.length) {
        if (this.parts && this.expected) {
          const left = this.partBase + this.expected - this.size;
          if (left > 0) {
            const n = Math.min(left, bytes.length - i);
            store(bytes.subarray(i, i + n));
            i += n;
            continue;
          }
        }
        if (
          bytes.length - i < 12 ||
          bytes[i] !== 31 ||
          bytes[i + 1] !== 67 ||
          bytes[i + 2] !== 182 ||
          bytes[i + 3] !== 117 ||
          !bytes[i + 4]
        )
          return store(bytes.subarray(i));
        const k = Math.clz32(bytes[i + 4]) - 24;
        let n = bytes[i + 4] & (127 >> k);
        for (let j = 0; j < k; j++) n = n * 256 + bytes[i + 5 + j];
        n += 5 + k;
        const end = Math.min(i + n, bytes.length);
        store(bytes.subarray(i, end));
        i = end;
      }
    }
    appendBuffer(data) {
      stats.appends++;
      stats.bytes += data.byteLength;
      if (this.updating)
        throw new DOMException("Updating", "InvalidStateError");
      // Keep the old 48 MiB aggregate ceiling. Share it between tracks.
      const limit =
        48 * 1024 * 1024 -
        this.source.sourceBuffers.reduce(
          (sum, b) => sum + (b === this ? 0 : b.retained),
          0,
        );
      if (this.retained > 16 * 1024 * 1024) this.trim(this.el.currentTime - 10);
      if (this.retained + data.byteLength > limit)
        this.trim(this.el.currentTime);
      if (this.retained + data.byteLength > limit) {
        stats.quota = (stats.quota || 0) + 1;
        throw new DOMException("Full", "QuotaExceededError");
      }
      const bytes = ArrayBuffer.isView(data)
        ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength)
        : new Uint8Array(data);
      const pending = bytes.slice();
      this.updating = true;
      const task = (this.updateTask = setTimeout(() => {
        evt(this, "updatestart");
        if (!this.updating || task !== this.updateTask) return;
        this.ingest(pending);
        this.updating = false;
        evt(this, "update");
        evt(this, "updateend");
        if (this.pendingSeek !== undefined) {
          const target = this.pendingSeek;
          this.pendingSeek = undefined;
          this.seek(target);
        }
        // A continuous stream of appends must not postpone startup forever.
        if (this.timer != null) return;
        if (
          !this.latest ||
          !this.until ||
          this.el.ended ||
          (this.el.currentTime < 0.1 && this.el.readyState < 2)
        )
          this.timer = setTimeout(() => {
            this.timer = null;
            this.flush();
          }, this.latest ? 400 : 250);
      }, 0));
    }
    flush(selected, target) {
      if (
        this.updating ||
        !this.chunks.length ||
        (!selected && this.latest === this.size &&
          !(this.published < this.segments.at(-1)?.last))
      )
        return;
      this.until = this.times.at(-1)?.[1];
      this.latest = this.size;
      stats.flushed++;
      const el = this.el;
      const position = target ?? el.currentTime;
      const resume = !el.paused || el.ended || this.pendingResume;
      this.pendingResume = resume;
      const generation = (this.epoch = (this.epoch || 0) + 1);
      const next = selected || (
        position > 0.1 &&
        this.segments.find(
          (s) => s.first >= this.published && Math.abs(s.start - position) < 1,
        ));
      const stop =
        next &&
        this.segments.find(
          (s) =>
            s.first > next.first &&
            (s.init !== next.init ||
              (s.start >= next.start + 26 && s.start < this.until - 2)),
        );
      const parts = next && tail(this, next, stop?.first ?? Infinity);
      if (parts && stop) this.until = stop.start;
      if (parts) stats.rotations = (stats.rotations || 0) + 1;
      this.base = parts ? next.start : 0;
      this.published = parts && stop ? stop.first : this.segments.at(-1)?.last;
      const url = make(new Blob(parts || this.chunks, { type: this.type }));
      this.openingSeek = selected ? position : undefined;
      desc.set.call(el, url);
      if (this.previous) release(this.previous);
      this.previous = url;
      el.addEventListener(
        "canplay",
        () => {
          if (this.epoch !== generation) return;
          const restore = () => {
            if (this.epoch !== generation || !resume) return;
            el.play()
              .then(() => {
                this.pendingResume = false;
              })
              .catch(() => {});
          };
          const requested = this.openingSeek ?? position;
          this.openingSeek = undefined;
          if ((!parts && requested > 0.1) || (selected && requested > this.base)) {
            el.addEventListener("seeked", restore, { once: true });
            nativeClock.set.call(el, Math.max(0, requested - this.base));
          }
          restore();
        },
        { once: true },
      );
    }
    abort() {
      if (!this.updating) return;
      clearTimeout(this.updateTask);
      this.pendingSeek = undefined;
      this.updating = false;
      setTimeout(() => {
        evt(this, "abort");
        evt(this, "updateend");
      }, 0);
    }
    remove(start, end) {
      if (start === 0 && end >= this.source.duration) {
        this.segments = [];
        this.times = [];
        this.parts = null;
        this.chunks = [];
        this.size = 0;
        this.init = null;
        this.epoch++;
        this.latest = 0;
        this.retained = 0;
        this.published = 0;
        this.first = null;
      } else if (start === 0 && end <= this.el.currentTime) this.trim(end);
      else {
        stats.unsupportedRemoval = [start, end];
        throw new DOMException(
          "Partial removal unavailable",
          "NotSupportedError",
        );
      }
      setTimeout(() => evt(this, "updateend"), 0);
    }
    changeType(type) {
      this.type = type.split(";")[0];
    }
  }
  class MediaSource extends EventTarget {
    constructor() {
      super();
      stats.created++;
      this.readyState = "closed";
      this.duration = NaN;
      this.sourceBuffers = [];
      this.activeSourceBuffers = this.sourceBuffers;
    }
    static isTypeSupported(type) {
      return (
        /^(video|audio)\/(webm|mp4)(;|$)/i.test(type) &&
        !!document.createElement("video").canPlayType(type)
      );
    }
    addSourceBuffer(type) {
      if (stats.types.length < 8) stats.types.push(type);
      if (
        this.sourceBuffers.length >= 2 ||
        !MediaSource.isTypeSupported(type)
      ) {
        stats.rejected++;
        throw new DOMException("Unsupported stream", "NotSupportedError");
      }
      const b = new SourceBuffer(this, type);
      this.sourceBuffers.push(b);
      return b;
    }
    removeSourceBuffer(b) {
      const n = this.sourceBuffers.indexOf(b);
      if (n >= 0) {
        b.dispose();
        this.sourceBuffers.splice(n, 1);
      }
    }
    detach() {
      const v = this.element;
      if (this.audio) {
        for (const e of [
          "volumechange",
          "playing",
          "pause",
          "ended",
          "timeupdate",
          "ratechange",
          "seeked",
        ])
          v.removeEventListener(e, this.sync);
        this.audio.removeEventListener("canplay", this.sync);
        this.cancelSync();
        this.audio.pause();
        this.audio.removeAttribute("src");
        this.audio = null;
      }
      this.sourceBuffers.forEach((b) => b.dispose());
      this.sourceBuffers.length = 0;
      this.element = null;
      this.readyState = "closed";
      attached.delete(v);
      setTimeout(() => evt(this, "sourceclose"), 0);
    }
    endOfStream() {
      this.sourceBuffers.forEach((b) => b.flush());
      this.readyState = "ended";
      evt(this, "sourceended");
    }
  }
  URL.createObjectURL = (value) => {
    if (!(value instanceof MediaSource)) return make(value);
    const url = make(new Blob([]));
    sources.set(url, value);
    return url;
  };
  URL.revokeObjectURL = (url) => {
    sources.delete(url);
    release(url);
  };
  Object.defineProperty(HTMLMediaElement.prototype, "src", {
    ...desc,
    set(value) {
      const source = sources.get(String(value));
      const last = attached.get(this);

      if (last && last !== source) last.detach();
      if (!source) return desc.set.call(this, value);
      attached.set(this, source);
      if (source.element === this) return;
      stats.attached++;
      source.element = this;
      setTimeout(() => {
        if (source.element !== this) return;
        source.readyState = "open";
        evt(source, "sourceopen");
      }, 0);
    },
  });
  Object.assign(window, { MediaSource, SourceBuffer });
})();
