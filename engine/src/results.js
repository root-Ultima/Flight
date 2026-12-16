// YouTube can finish populating the current results while leaving the
// two-column container hidden. Give normal navigation a chance to settle.
(() => {
  if (location.hostname !== "www.youtube.com" || window !== top) return;
  // Use document navigation for ordinary watch links. Keeping the search
  // document alive can leave the newly attached player stuck on frame one.
  window.addEventListener("click", e => {
    if (location.pathname !== "/results" || e.defaultPrevented || !e.isTrusted ||
        e.button !== 0 || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    const link = e.target.closest?.('ytd-search a[href^="/watch?"]');
    if (!link || link.origin !== location.origin || link.hasAttribute("download") ||
        (link.target && link.target !== "_self")) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    location.assign(link.href);
  }, true);
  let timer;
  function check() {
    clearTimeout(timer);
    if (location.pathname !== "/results") return;
    const url = location.href;
    let attempts = 0;
    function reveal() {
      if (location.href !== url) return;
      const list = document.querySelector(
        "ytd-search:not([hidden]) ytd-two-column-search-results-renderer[hidden]",
      );
      if (list?.querySelector('a[href^="/watch?"],a[href^="/shorts/"]')) {
        list.hidden = false;
        return;
      }
      if (++attempts < 8) timer = setTimeout(reveal, 500);
    }
    timer = setTimeout(reveal, 450);
  }
  for (const event of ["DOMContentLoaded", "yt-navigate-finish", "yt-page-data-updated"])
    document.addEventListener(event, check, true);
  window.addEventListener("pageshow", check);
})();
