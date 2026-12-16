# Flight development plan

Use the standalone Servo renderer and Rust desktop on all platforms. Never import a personal profile. Chrome is an optional external reference. Keep the default live loop to YouTube, Discord and Three.js. Run targeted local tests for each change.

## Implementation order and release criteria

| Area | Current change | Next acceptance check |
| --- | --- | --- |
| Performance | Skip pixel searches when the margins of a frame patch are unchanged. | Measure readback, copy, upload and private bytes independently. Compare 1, 5 and 20 tabs before selecting a shared texture backend. |
| Media | Load search results, follow a thumbnail, wait for audio readiness and track both decoders. | Exercise 30 minutes, seek across segment boundaries, verify actual sound against a timed flash and repeat after throttling. |
| Browser features | Stage Windows SRTP and SCTP plugins, check a local data channel and explicitly deny unscoped permission requests. | Verify requesting-frame origins, sandbox isolation, revocation, authenticated storage and two-way synthetic calls before enabling real accounts. |
| Compatibility | Add a search-to-play workflow and local seek checks. Run offline segment checks in desktop CI. | Compare screenshots and input on all three desktop platforms and run the full renderer tests on native GPU hosts. |

## 1. Diagnose stalls and broken interactions

| Work | Completion criteria |
| --- | --- |
| Media startup and continuity | Time playback from launch, track stalls and regressions in the clock, check at least 50 seconds. Then validate pause, resume, seeking and audio sync with local media. |
| Forms and sessions | Exercise a synthetic POST, HttpOnly cookie, reload, logout and a second isolated renderer. Never use a personal account in automation. |
| Graphics | Check GPU pixels after resizing, canvas patches, hidden tabs and high DPI. Compare static pages, interactive states and animations separately. |
| Responsiveness | Record cold and warm startup, input-to-frame latency and transfer volume. Keep the old implementation when an experiment adds work without measurable benefit. |

## 2. Remove remaining engine bottlenecks

1. Replace finite media snapshots with incremental demux and bounded segment eviction. Track byte ranges against timestamps and separate audio and video clocks. Verify 30 minutes of licensed content, random seeking, throttled delivery and switching resolution. Include retained bytes and decoder errors.
2. Measure GPU readback separately from frame upload. Prototype shared textures on each platform, with a tested CPU path. Compare five runs of 30 seconds of scrolling, video and WebGL. Require matching pixels, lower p95 latency and no increase in idle activity.
3. Keep browser input responsive while a renderer launches. Measure process count, private memory and time to useful content with 1, 5 and 20 tabs. Test a stalled renderer and reclaim resources after closing 19 tabs.
4. Test held keys, IME, drag selection, keyboard navigation, accessibility, file controls, clipboard and fullscreen. Require that page content cannot obscure permission prompts or browser identity.

## 3. Protect sessions before enabling persistence

1. Minimize inherited process state and contain renderer descendants. Test cleanup, crashes and renderer restart. A process boundary alone does not prevent filesystem or network access.
2. Add an OS sandbox per target with brokered network, storage, file selection and device permissions. Verify denied access outside the profile, navigation between origins, cross-site cookies, permission revocation and recovery.
3. Design an encrypted, opt-in Flight profile with separate private browsing. Test same-profile and separate-profile tabs, expiration, sign-out and clear-site-data. Keep real credentials out of development builds until the sandbox and session tests pass.
4. Verify WebSocket reconnects and WebRTC with local peers and synthetic tracks. Validate authenticated chat and calls only with consent and dedicated test accounts.

## 4. Broaden compatibility and release coverage

- Maintain a versioned Web Platform Tests subset covering HTML, CSS, SVG, forms, storage, media and WebGL. Report unsupported cases separately from network failures.
- Review matched screenshots and interactions on Windows, macOS and Linux. Track dynamic regions separately. Include at least one integrated and one discrete GPU where available.
- Gate extensions and AI actions on origin permissions, scoped tools, explicit approval for side effects and revocation. Keep API keys outside renderers.
- Follow the [release checklist](RELEASING.md) before distributing binaries. Record remaining failures in the [compatibility guide](COMPATIBILITY.md).

Success is measured per workflow. A passing sign-in screen cannot establish chat or calling support, and a changing canvas cannot establish game compatibility.
