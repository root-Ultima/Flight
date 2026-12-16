# Third-party components

Flight builds from the pinned [desktop](Cargo.lock), [worker](worker/Cargo.lock) and [engine](engine/Cargo.lock) dependency graphs. Key components include [egui](https://github.com/emilk/egui), [Blitz](https://github.com/DioxusLabs/blitz), [Vello](https://github.com/linebender/vello), [ureq](https://github.com/algesten/ureq), [scraper](https://github.com/rust-scraper/scraper) and [Boa](https://github.com/boa-dev/boa).

Review Servo, SpiderMonkey, ANGLE, GStreamer and each staged codec or plugin separately. Native libraries may carry additional notice, licensing and source obligations.

Run `python tools/notices.py` after building. It writes the target package inventory and available top-level notices to `outputs/THIRD_PARTY_NOTICES.txt`. Review transitive assets, embedded fonts and native code separately. This inventory is not a redistribution clearance.
