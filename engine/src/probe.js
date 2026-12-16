(() => {
  const a = document.querySelector("canvas"),
    v = document.querySelector("video");
  let gl = false;
  return JSON.stringify({
    search: location.pathname === "/results" ? (() => {
      const cards = [...document.querySelectorAll('ytd-search a[href^="/watch?"]')]
        .filter(e => e.offsetWidth && e.offsetHeight);
      const pictures = [...document.querySelectorAll("ytd-search img")]
        .filter(e => e.naturalWidth > 100 && e.offsetWidth && e.offsetHeight);
      const target = cards.find(e => e.querySelector("img")?.naturalWidth > 100);
      return {
        links: cards.length, thumbnails: pictures.length,
        target: target?.getBoundingClientRect().toJSON(),
      };
    })() : undefined,
    stream: window.__flightMediaStats,
    cacheApi: typeof caches,
    db: typeof indexedDB,
    h264: document
      .createElement("video")
      .canPlayType('video/mp4; codecs="avc1.42E01E, mp4a.40.2"'),
    playability: window.ytInitialPlayerResponse?.playabilityStatus?.status,
    errors: (window.__flightErrors || []).slice(-4),
    player: document
      .querySelector(".ytp-error-content")
      ?.textContent?.slice(0, 100),
    currentSource: !!v?.currentSrc,
    mediaError: v?.error?.code,
    button: document
      .querySelector(".ytp-large-play-button")
      ?.getBoundingClientRect()
      ?.toJSON?.(),
    name: document.title.slice(0, 100),
    body: document.body?.innerText?.length,
    links: document.links.length,
    images: Array.from(document.images).filter((i) => i.naturalWidth > 0)
      .length,
    inputs: document.querySelectorAll("input").length,
    webgl2: typeof WebGL2RenderingContext === "function",
    canvas: !!a?.width,
    rtc: typeof RTCPeerConnection === "function",
    wasm: typeof WebAssembly === "object",
    mse: typeof MediaSource === "function",
    webm: document
      .createElement("video")
      .canPlayType('video/webm; codecs="vp9"'),
    paused: v?.paused,
    ended: v?.ended,
    seeking: v?.seeking,
    videoWidth: v?.videoWidth,
    nativeTime: v
      ? Object.getOwnPropertyDescriptor(
          HTMLMediaElement.prototype,
          "currentTime",
        ).get.call(v)
      : null,
    video: v?.currentTime ?? null,
    ready: v?.readyState ?? null,
    fixture: document.querySelector("#flight-result")?.textContent ?? null,
  });
})();
