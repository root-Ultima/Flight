# Responsiveness and compatibility review

## What to measure

A page can load quickly and still respond slowly. Separate the following measurements before choosing a fix.

| Stage | Measurement | Limitation |
| --- | --- | --- |
| Process launch | Start to renderer ready | Includes platform initialization. Record the first run separately. |
| Page load | Navigation start, first byte, asset requests, first useful paint | A title or a completed network request cannot establish a usable page. |
| Interaction | Input arrival, event handling, visible result | The local key benchmark stops when the frame arrives at the receiver. Desktop upload and physical display latency remain unmeasured. |
| Animation | Frame intervals, missed refreshes, bytes transferred, memory retained | A changing frame hash establishes movement only. |

Use [Navigation Timing](https://developer.mozilla.org/en-US/docs/Web/API/PerformanceNavigationTiming) where available. The [LCP breakdown](https://web.dev/articles/optimize-lcp) separates response time, resource discovery, resource loading and rendering. The [INP guide](https://web.dev/articles/optimize-inp) distinguishes input delay, processing and presentation. Flight's local measurements are neither LCP nor INP.

## Input and controls

- [CSS cursor behavior](https://www.w3.org/TR/css-ui-4/#cursor) and the [Servo webview interface](https://docs.rs/crate/servo/0.9.0/source/webview.rs) inform native cursor selection. Custom image cursors and a page's explicit default arrow on a link need separate coverage.
- [Pointer Events](https://www.w3.org/TR/pointerevents3/#coalesced-events) describes the fidelity tradeoff in combining samples. Check drawing, drag selection, pointer capture, wheel cancellation and movement across frame boundaries.
- [HTML focus management](https://html.spec.whatwg.org/multipage/interaction.html#focus) and [keyboard repeat](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/repeat) guide dropdown focus and held keys. Verify IME composition, non-US layouts, keyboard-only navigation and accessibility tools separately.
- [HTML dialogs](https://html.spec.whatwg.org/multipage/timers-and-user-prompts.html#simple-dialogs) need an explicit response. Flight labels these as website dialogs. The displayed origin is the top-level page. Subframe attribution remains incomplete. The select bridge limits the displayed list to 4096 rows.
- [Page Visibility](https://developer.mozilla.org/en-US/docs/Web/API/Page_Visibility_API) is distinct from hiding a rendering surface. Releasing an inactive texture does not guarantee background JavaScript suspension.

## Regression gates

1. Run the [local interaction and frame checks](COMPATIBILITY.md) on a graphics session. Compare like-sized viewports on the same machine, recording cold and warm starts independently.
2. Use the three default public checks. When a page looks wrong, compare the same viewport and user action in a reference browser. Mask session-specific content and avoid real accounts.
3. Before claiming faster browsing, measure p95 input-to-display latency, long video playback, scroll smoothness and memory across multiple tabs. Include missing resources, font fallback, broken focus and failed navigation in the report.

The most important unresolved areas are renderer startup on a newly built executable, full-surface GPU readback, sustained media playback, cross-tab session behavior, assistive technology support and OS-level process isolation.
