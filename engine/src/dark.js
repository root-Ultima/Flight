// Let the native media query win. Only adapt light surfaces and dark ink.
(() => {
  if (document.contentType !== "text/html") return;
  function apply() {
    const body = document.body, root = document.documentElement;
    if (!body || !matchMedia("(prefers-color-scheme: dark)").matches ||
        matchMedia("(forced-colors: active)").matches) return;
    function tone(color) {
      const c = color.match(/[\d.]+/g)?.map(Number);
      if (!c || c.length < 3 || c[3] < .8) return null;
      return .21*c[0] + .72*c[1] + .07*c[2];
    }
    const bg = tone(getComputedStyle(body).backgroundColor) ??
               tone(getComputedStyle(root).backgroundColor);
    if ((bg !== null && bg < 165) ||
        (bg === null && tone(getComputedStyle(body).color) > 150)) return;
    const style = document.createElement("style");
    style.textContent = `@media screen and (prefers-color-scheme: dark) {
      :root { color-scheme: dark; background-color:#14161a!important; color:#e3e6ec!important }
      body { background-color:#14161a!important; color:#e3e6ec!important }
      a:link {color:#94bcff} a:visited {color:#ceb2ff}
      input,textarea,select,button { background-color:#282c34; color:#eef1f6; border-color:#595e69 }
    }`;
    (document.head || root).append(style);
    const queue = new Set();
    let scheduled = false;
    function enqueue(node) {
      if (node.nodeType !== 1 || queue.size >= 3000) return;
      queue.add(node);
      if (!scheduled) { scheduled = true; requestAnimationFrame(scan); }
    }
    function scan() {
      scheduled = false;
      if (!document.body) {queue.clear();return;}
      const changes = [];
      let count = 0;
      for (const el of queue) {
        queue.delete(el);
        if (el.isConnected && !el.matches("svg,img,video,canvas,picture,iframe,script,style,template")) {
          const css = getComputedStyle(el);
          const light = tone(css.backgroundColor);
          const ink = tone(css.color);
          if (css.backgroundImage === "none" && (light === null || light > 165)) {
            if (light !== null) changes.push([el,"background-color",light > 245 ? "#191c21" : "#272b32"]);
            if (ink !== null && ink < 115 && (light !== null || el.firstElementChild === null))
              changes.push([el,"color",el.closest("a") ? "#94bcff" : "#e3e6ec"]);
          }
          for (const child of el.children) {
            if (queue.size >= 3000) break;
            queue.add(child);
          }
        }
        if (++count >= 64) break;
      }
      for (const [el,key,value] of changes) el.style?.setProperty?.(key,value,"important");
      if (queue.size) {scheduled=true; requestAnimationFrame(scan);}
    }
    for (const child of body.children) enqueue(child);
    new MutationObserver(records => {
      for (const r of records) for (const n of r.addedNodes) enqueue(n);
    }).observe(body,{childList:true,subtree:true});
  }
  document.addEventListener("DOMContentLoaded",apply,{once:true});
})();
