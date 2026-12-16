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

## Static reader

A shared agent keeps top-level cookies in memory. Resources use a separate agent per rendered document, four workers, a request cap and a per-response byte limit. Layout, painting and texture uploads still run on the UI thread.

The script worker is a separate Cargo project with its own dependency lock. Standard input and output carry bounded JSON. Flight passes selected text nodes, the title and inline scripts from an explicitly enabled numeric loopback page. There is no browser network or filesystem binding in the script API. A timeout and interpreter limits provide fault containment, not an OS sandbox.

The assistant uses its own network client without the browsing cookie jar. It receives only submitted drafts. No provider key is intentionally included in document data or committed to source.
