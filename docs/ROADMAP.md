# Next iteration · reliability before expansion

## 1. Reproduce failures

Run the deterministic suite on all three platforms for every change. Reproduce site failures with the opt-in public probe, save the report and reduce each issue to a synthetic page. Track network failures separately from rendering failures. Never treat an HTTP response or title alone as application success.

## 2. Measure responsiveness and memory

Instrument input-to-present latency at native scale, long frames, CPU time, active worker count and process memory. Test cold and warm starts, 30 seconds of scrolling, 20 tabs, then closing 19. Compare five runs on the same hardware and fixtures. Investigate a median peak-memory increase above 10% or p95 frame time above 16.7 ms on the reference machine. These are targets, not measured guarantees.

Measure the new per-tab rendering process and single outstanding frame under load. Reuse buffers, avoid uploads of unchanged pixels, cancel abandoned navigation and suspend inactive tabs. Verify links and scrolling after each change. Add decoded-image and aggregate resource limits before increasing page budgets.

## 3. Establish isolation

Separate untrusted page work from the UI, broker network requests by origin and implement OS-level restrictions on filesystem, process creation, memory and networking. Validate worker termination, cancellation, redirects, cross-origin cookies, storage isolation, CSP and permission revocation. Live JavaScript is enabled in the preview. Treat sandboxing as a prerequisite for general use.

## 4. Extend web compatibility

| Priority | Deliverable | Exit test |
| --- | --- | --- |
| P0 | Script scheduling, DOM mutations, events, fetch and modules | Run selected Web Platform Tests with explicit pass and failure counts |
| P0 | Native form focus, input, POST and partitioned storage | Synthetic account flow survives reload and clears on logout |
| P1 | Video pipeline, audio clock, streaming and controls | Play, pause, seek and resume a licensed sample, then verify YouTube playback separately |
| P1 | GPU rendering and WebGL 2 | Render a Three.js scene, check pixels, resize and recover a lost context |
| P1 | WebSocket, WebRTC and media permissions | Two local peers transfer data and audio, then a consented Discord test call |
| P2 | Permission-scoped extensions and AI actions | Deny unauthorized origins, test revocation and require confirmation before side effects |

## 5. Ship only verified changes

For every failed case, record the reduced fixture, root cause, fix and rerun. Publish the unresolved list alongside the passing results. Review platform builds, distribution rights, upstream notices, signing and recovery before a public binary release.
