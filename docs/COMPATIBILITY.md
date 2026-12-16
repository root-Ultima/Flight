# Compatibility testing

Build the web process first using the [setup instructions](../README.md#build-and-run). The hidden window needs a working graphics session. Run these commands from the project root.

| Command | Coverage |
| --- | --- |
| `python tools/webcheck.py` | Three public cases, up to two processes at once |
| `python tools/webcheck.py search` | Require visible YouTube links and decoded thumbnails, click one and verify playback |
| `python tools/webcheck.py rtc` | One local data channel message without external ICE servers, camera or microphone |
| `python tools/webcheck.py seek` | Seek forward and backward and resume a local WebM clip |
| `python tools/webcheck.py youtube` | Reproduce one failing case |
| `python tools/webcheck.py --sustained` | Public YouTube continuity check with a separate report |
| `python tools/webcheck.py session graphics input` | Synthetic POST and logout, isolated renderer, shader drawing after resize and scripted form input |
| `node tools/mediacheck.cjs` | Offline split and combined clusters, duplicate detection, cancellation and detachment |
| `python tools/webcheck.py video controls append` | Optional local WebM playback, pause and resume and appended media. Requires a synthetic VP8 clip at `target/clip.webm`. |
| `python tools/interaction.py` | Local startup, 24 key-to-frame samples, link status, cursors, dropdown and prompt |
| `cargo test --release --locked live::desktop_cursor_feedback -- --ignored --exact` | Real staged renderer and desktop cursor output in an egui test window |
| `python tools/framecheck.py` | Desktop transport, pixel colors, click navigation, resize and history |
| `python tools/webcheck.py --all` | Expanded suite including reference sites and local fixtures |

The live runner writes `outputs/engine.json` and exits with a nonzero status if a case fails. Save the report before rerunning. Each case starts a separate process. Public pages can vary by region, network and consent requirements.

## Default checks

- **YouTube** requires a playback clock beyond ten seconds, positive video width and at least three distinct page frames. Other page elements can also animate. This does not verify the audio track or uninterrupted playback.
- **Discord** requires a Discord title and at least two inputs. The test enters no credentials and performs no account actions.
- **Three.js** requires a canvas and at least three distinct page frames on the cube demo. Run the local graphics test to verify framebuffer output separately.

The sustained check writes `outputs/sustained.json`. It requires more than 50 seconds on the media timeline, over 45 seconds of positive native clock movement sampled while playing, no observed reversal over one second and less than three seconds between advancing samples. It cannot detect every dropped frame, short interruption or audio defect. The reference stream and its encoding may vary.

The experimental MediaSource adapter shares 48 MiB of retained compressed chunks across up to two buffers. Temporary assembly, blobs and decoded frames use additional memory. Long playback can stall. Cache storage is document-local. Site rendering alone cannot establish session persistence, accessibility or complete standards compliance.

## Regression procedure

Record the commit, OS, GPU and failing case. Inspect the status, sample and console in the report. Reduce failures to a local fixture where possible, rerun the failing case after a fix, then run the default three. Keep private data out of reports.

## Optional Chrome reference comparison

With Node.js, installed Google Chrome and the staged Flight renderer, run from the repository root.

~~~sh
npm install --prefix target/parity-deps --ignore-scripts playwright-core@1.66.0 pngjs@7.0.0
~~~

Set NODE_PATH to the absolute path of target/parity-deps/node_modules and run `node tools/parity.cjs`. These dependencies are for development only. The comparison starts Chrome with a temporary profile and a separate Flight web process. It does not use personal account data.

The runner captures a 1080 × 680 viewport at 1× scale. A local page exercises SVG, pointer input, keyboard codes and scrolling. Example Domain and the public Discord login page provide live comparisons. The controls are sent to the rendering process, so this test excludes the desktop toolbar and OS input translation.

Review `outputs/parity/metrics.json` and the paired images locally. The report counts RGB differences and pixels with an absolute channel difference above 12. The session-specific Discord QR area is masked at fixed coordinates and assessed separately for contrast. Inspect screenshots before sharing because page layouts can change. Fonts, antialiasing, focus and live content can affect the totals. The exit code covers specific regressions, not complete visual equivalence.
