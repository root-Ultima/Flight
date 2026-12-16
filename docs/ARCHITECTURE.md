# Architecture

~~~mermaid
flowchart LR
  UI[egui window] --> Nav[Rust navigation]
  Nav --> Web[Per-tab flight-web process]
  Web --> Servo[Servo and SpiderMonkey]
  Servo --> GPU[WebGL and compositing]
  Servo --> Media[GStreamer]
  GPU --> UI
  Nav --> Net[HTTP and session agent]
  Net --> Parse[HTML parser]
  Parse --> Text[Reader and forms]
  Parse --> DOM[Blitz layout]
  DOM --> Paint[Vello CPU]
  Paint --> UI
  Text --> UI
  Parse -. opt-in loopback only .-> JS[Boa worker]
  JS -. text mutations .-> Parse
  UI --> Draft[Reviewed draft]
  Draft --> Provider[Selected AI endpoint]
  Provider --> Approval[URL preview]
  Approval -. user approval .-> Nav
~~~

The window retains navigation history and session bookmarks. Closed tabs retain URL history rather than a full document. In live mode, the shell sends navigation, resize and input events over standard input. The renderer returns status and pixel frames over standard output. Only one frame waits for acknowledgement at a time. Background tabs stop painting. The engine injects document-local cache and experimental media adapters. Tests enable additional probes explicitly.

## Interaction and rendering

Flight consumes Servo cursor and status callbacks independently of texture updates. The link destination provides a fallback for anchors when Servo supplies no hand cursor. Pointer samples are coalesced only between adjacent movement events while no button is held. Drag paths keep intermediate samples. A per-tab serial identifies each outstanding website dialog so a stale response cannot answer a later request.

The renderer compares frames in two stages. It first excludes unchanged rows, then narrows the left and right margins. When changes occupy at least three quarters of the width it sends contiguous rows instead of repacking them. The desktop validates both offsets against the full dimensions before allocating texture pixels. The renderer still reads back the entire surface and holds one previous frame during active browsing. The optimization targets pipe and upload traffic. A fresh full frame restores a tab after it becomes active.

Read the [responsiveness review](RESPONSIVENESS.md) for measurement scope and remaining work.

## Segmented media

The adapter indexes [WebM clusters](https://www.w3.org/TR/mse-byte-stream-format-webm/) and [fragmented MP4](https://www.w3.org/TR/mse-byte-stream-format-isobmff/) decode times. It exposes ranges for recognized segments and hands bounded batches to the native player through blob URLs. When a new batch starts, the parser adjusts the timestamps relative to that batch. The media element reports the native clock plus the batch start. The sustained probe records the underlying clock separately.

The adapter implements a subset of [Media Source Extensions](https://www.w3.org/TR/media-source-2/). It does not provide a full demultiplexer, seamless switching, arbitrary removal or reliable backwards seeking across evicted data. Native incremental decoding remains a roadmap item.

## Static reader

A shared agent keeps top-level cookies in memory. Resources use a separate agent per rendered document, four workers, a request cap and a per-response byte limit. Layout, painting and texture uploads still run on the UI thread.

The script worker is a separate Cargo project with its own dependency lock. Standard input and output carry bounded JSON. Flight passes selected text nodes, the title and inline scripts from an explicitly enabled numeric loopback page. There is no browser network or filesystem binding in the script API. A timeout and interpreter limits provide fault containment, not an OS sandbox.

The assistant uses its own network client without the browsing cookie jar. It receives only submitted drafts. No provider key is intentionally included in document data or committed to source.

## Local rendering diagnostics

Flight writes rate-limited timing events beside the renderer in `web/flight-performance.log`. The file rotates at approximately 1 MiB. Each record contains Unix time, process ID, category and milliseconds. Console errors are counted as events without their messages. Frame acknowledgement time includes the frame production interval. No URL, input, page text or screenshot is recorded here.

The dark preference follows [CSS Color Adjustment](https://www.w3.org/TR/css-color-adjust-1/). The fallback adapts light HTML surfaces in batches. Complex artwork and custom controls can require site-specific adjustments. The renderer separates event processing from [presentation delay](https://web.dev/articles/optimize-inp). Its bounded segment adapter remains a partial implementation of [Media Source Extensions](https://www.w3.org/TR/media-source-2/).
