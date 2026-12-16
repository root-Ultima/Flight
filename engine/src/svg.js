// Servo serializes inline SVG to XML, supplying the namespace declaration.
// HTML parsing and DOM setAttribute produce different namespace keys.
(() => {
  if (document.contentType !== "text/html") return;
  const uri = "http://www.w3.org/2000/svg";
  const xmlns = "http://www.w3.org/2000/xmlns/";
  function normalize(svg) {
    if (svg.namespaceURI !== uri) return;
    if (svg.getAttributeNS(xmlns, "xmlns") === uri) {
      svg.removeAttributeNS(xmlns, "xmlns");
      // Invalidate an already serialized subtree without replacing live nodes.
      const marker = document.createComment("");
      svg.appendChild(marker);
      marker.remove();
    }
    if (svg.getAttributeNS(null, "xmlns") === uri)
      svg.removeAttributeNS(null, "xmlns");
  }
  document.addEventListener("DOMContentLoaded", () => {
    document.querySelectorAll("svg").forEach(normalize);
  }, { once: true });
  new MutationObserver((records) => {
    for (const { addedNodes } of records) {
      for (const node of addedNodes) {
        if (node.nodeType !== 1 || !node.isConnected) continue;
        if (node.localName === "svg") normalize(node);
        if (node.firstElementChild) node.querySelectorAll("svg").forEach(normalize);
      }
    }
  }).observe(document, { childList: true, subtree: true });
})();
