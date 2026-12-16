# Flight changelog

## 0.4.1 · 2026-12-16

### High-density rendering

- Removed the 1.5× rasterization ceiling. Flight now maps the page viewport to the display’s physical pixel grid at up to 4× scale, with a 4096-pixel limit per axis. Text, vector graphics and canvas content retain more detail on high-density displays.
- Synchronized pointer coordinates with the viewport’s raster scale so interactive regions track the rendered page at fractional and integer scaling factors.

### Incremental compositing

- Introduced differential framebuffer transfers between the web process and the desktop compositor. Flight compares RGBA scanlines, skips identical frames and uploads only the band spanning the first and last changed rows. A blinking caret or animated control can now update a small region of the page.
- Resizing the viewport or returning to a background tab triggers a full texture refresh before incremental updates resume.
- Frame acknowledgements and viewport updates now retry when the input queue fills, reducing the risk of a frozen page during bursts of input.

### Browser interface

- Integrated the active tab into the navigation surface with curved lower corners. Loading tabs retain their page titles alongside an animated progress indicator.
- Replaced the font-dependent reload glyph with a scalable vector control and refined the address bar’s focus and hover states.

## 0.4.0 · 2026-12-16

### Interactive web engine

- Integrated Servo with a dedicated rendering process for each live tab. SpiderMonkey brings just-in-time JavaScript compilation, DOM events and dynamic page updates to Flight.
- Added interactive forms, keyboard and pointer input, page zoom and in-page history navigation. Background tabs suspend painting until reactivated.
- Kept Reader available for text-focused browsing. Live tabs run remote scripts without an operating-system sandbox. Avoid sensitive accounts and payments.

### Graphics and media

- Enabled WebGL 2 and OffscreenCanvas. On Windows, ANGLE translates OpenGL ES commands to Direct3D for hardware-accelerated web graphics.
- Added GStreamer media decoding and experimental Media Source Extensions support for segmented audio and video. Playback can begin on supported YouTube streams. Long sessions and seeking remain limited.

## 0.3.0 · 2026-12-16

### Sessions and navigation

- Added same-origin GET form submission and in-memory navigation cookies.
- Reduced memory retention when closing tabs by preserving navigation history and fetching the document again on restore.
- Added YouTube search results with video metadata and thumbnails.

### Flight AI

- Extended model connectivity to OpenAI, OpenRouter and compatible chat endpoints alongside local Ollama models. Proposed destinations require approval before navigation.

## 0.2.0 · 2026-12-16

- Introduced HTML and CSS layout through Blitz, with Vello CPU rasterization, linked images and a dedicated Reader view.
- Integrated draggable tabs, overflow navigation and new-tab search into the dark desktop interface.
- Added X11 and Wayland support on Linux, native title bar integration on macOS and platform-specific keyboard shortcuts.

## 0.1.0 · 2026-12-16

- Introduced HTTP and HTTPS navigation, document text extraction, tab history, session bookmarks and local AI drafting through Ollama.
