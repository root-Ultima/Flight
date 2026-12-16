# Compatibility lab

The deterministic suite runs without public websites. The opt-in live suite uses Flight's own network, parser, layout and CPU painting path. It runs each URL in a separate temporary process without a browser window, personal profile, authentication or media permissions.

~~~sh
python tools/verify.py
python tools/check.py
python tools/check.py search wikipedia --output outputs/subset.json
~~~

The first command builds and tests both Rust projects, then runs a real script-worker round trip. The second writes **outputs/sites.json** and returns a failing exit status for unsupported, failed or timed-out cases. Requires Python 3.10+ and Cargo's standard target location. Network checks contact public sites and may be affected by regional consent pages, rate limits and dynamic data.

## Windows sample · 0.3.0

One local pass at 1280 × 720. Peak working set covers the test process. The p95 column measures 20 forced CPU paints after attempted scrolls, excluding GPU upload, user input and display. A short page may not actually scroll.

| Case | Outcome | Peak MiB | Paint p95 ms |
| --- | --- | ---: | ---: |
| Example Domain | Static pass | 27.8 | 1.03 |
| Rust homepage | Static pass | 52.0 | 3.64 |
| Wikipedia Rust article | Static pass | 96.2 | 6.55 |
| YouTube homepage | Preview only | 29.2 | 1.04 |
| YouTube search | Static pass, 19 video links | 40.7 | 4.28 |
| Discord app | Unsupported | 45.8 | 1.57 |
| Three.js examples | Unsupported | 32.1 | 1.27 |

A static pass requires a matching title, extracted text and varied pixels. Search also requires video links. These checks do not verify complete styling or usability. Three interactive cases are deliberately marked unsupported until task-specific assertions replace those flags. A green page-title check cannot establish playback, chat or 3D support.

The earlier YouTube home path peaked at 75.8 MiB. The current preview renders much less content. Network responses also vary. This is not a controlled comparison of identical workloads.

## When a test fails

1. Rerun just the affected case. Separate connection errors, content mismatches and missing engine features.
2. Reduce the issue to a local page without tokens or personal content. Add a failing regression test.
3. Make the smallest fix, rerun the fixture and all deterministic tests, then rerun the public case.
4. Compare memory and timing on repeated identical workloads. Record remaining gaps in the roadmap.
