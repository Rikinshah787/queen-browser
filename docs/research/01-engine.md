# 01 Engine: what we should build on

Owner: engine lead. Date: 2026-12-28. Phase 0. macOS first. The user has ruled out Chromium.

**How to read this.** Every claim has a label:

- **[measured here]**: I ran it on this Mac (Apple M5, 24 GB, macOS 27.3).
- **[sourced]**: a primary source, linked beside the claim.
- **[inferred]**: my judgment. Treat it as an opinion to check.

## 1. Recommendation

**Use the WebKit that ships with macOS (WKWebView), called from Rust, as the main engine. Put our own engine interface in front of it, and keep Servo building behind that interface as an experiment.** WebKit opened all 20 popular sites we tried and is about three times faster than Servo here. With one blocking list and one small script, it let none of our 27 kinds of tracker request out. Servo gives us more control and is written in Rust, but on this Mac it has **no sandbox**: a bug in the engine would expose the whole browser process to a hostile page. That alone stops us from giving Servo to people for everyday browsing today.

**Main reason against this choice:** Apple controls the engine. We cannot see each request, we cannot deeply change how the page is fingerprinted, and engine fixes arrive only through Apple's updates.

**What would change it:** see section 8.

## 2. Comparison

| | System WebKit (WKWebView) | Servo | Own WebKit build | Gecko (Firefox) |
|---|---|---|---|---|
| Version checked | 27.3, build 22626.1.17.11.6 | 0.9.0, 2026-12-11 [sourced: [release](https://github.com/servo/servo/releases/tag/v0.9.0)] | Main branch, not built | 162.0.2 [sourced: [Mozilla](https://product-details.mozilla.org/1.0/firefox_versions.json)] |
| License | Part of macOS. Source is mostly LGPL and BSD [sourced: [WebKit](https://webkit.org/licensing-webkit/)] | MPL-2.0 [sourced: [crate](https://crates.io/crates/servo)] | LGPL and BSD | MPL-2.0 |
| JavaScript engine | JavaScriptCore | SpiderMonkey, from Firefox | JavaScriptCore | SpiderMonkey |
| Contains V8 | **No** | **No** | **No** | **No** |
| Opened a page here from Rust | **Yes** [measured here] | **Yes** [measured here] | Not tried | Not tried |
| 20 popular sites | 20 opened [measured here] | 3 failed, 2 badly damaged, 15 readable with flaws [measured here] | Not tried | Not tried |
| Speedometer 3.1, short run | 53.7 ± 13 [measured here] | 20.2 ± 2.1 [measured here] | Not tried | Not tried |
| Web standards tests (section 5) | 84.9% (Safari) | 74.2% | Same as WebKit [inferred] | 86.6% |
| Block requests | Yes, by a list made in advance | Yes, by our own Rust code | Any way we want | Any way we want, inside a fork |
| See each request | **No** | Yes, with one bug | Yes | Yes, inside a fork |
| Page sandbox on Apple Silicon | Yes, Apple's | **None** [measured here] | We must package it correctly [inferred] | Yes, in Firefox |
| Who ships security fixes | Apple | Us, from Servo updates | **Us** | **Us** |
| Can be embedded from Rust on a Mac | Yes | Yes | Yes | No supported way found |
| Windows and Linux | No (see section 9) | Both | Linux ports exist | Both, as a fork |

**Gecko, on paper only.** Mozilla documents GeckoView, its embedding library, as an Android product [sourced: [GeckoView](https://mozilla.github.io/geckoview/)]. I found no supported way to embed Gecko in a Mac app. In practice this means forking all of Firefox, with an interface that is not in Rust [inferred]. It is not stronger than the two engines we tested.

## 3. What we built and ran

### 3.1 Results

| | WebKit through wry | Servo |
|---|---|---|
| Versions | wry 0.58.2, tao 0.38.0, objc2-web-kit 0.3 | servo 0.9.0, winit 0.30.13 |
| First build | **13.5 s** | **8 min 45 s** for all of Servo's crates. My own file then failed (see 3.3). The corrected build took a further 3 min 3 s |
| Program size | **1.2 MB** | **103 MB**, without video support |
| example.com | Opened | Opened |
| Crashes | 0 in 23 site loads | 0 in 26 site loads |

All rows [measured here]. rustc 1.100.1, release builds. Other work was running on the Mac, so build times are rough.

**Proof for Gate 0** (each file was saved by our own Rust program):

- WebKit: picture not published
- Servo: picture not published

### 3.2 Commands and output

```
$ cargo build --release                       # WebKit
    Finished `release` profile [optimized] target(s) in 13.45s
$ wk-probe https://example.com
handlesURLScheme https=true http=true ws=true
setURLSchemeHandler(https): EXCEPTION 'https' is a URL scheme that WKWebView handles natively
NAVCB https://example.com/
LOADED 2.39s https://example.com/
JS "{\"title\":\"Example Domain\",\"text\":917,...}"
SHOT saved=true .../evidence/webkit-example-com.png

$ cargo build --release                       # Servo, second build
    Finished `release` profile [optimized] target(s) in 3m 03s
$ servo-spike https://example.com
STATUS 0.34s HeadParsed https://example.com/
STATUS 0.38s Complete https://example.com/
JS Ok(String("{\"title\":\"Example Domain\",\"text\":917,...}"))
SHOT saved=true .../evidence/servo-example-com.png
```

The load times are not a fair race: the WebKit run includes extra setup, and each ran only once.

### 3.3 Errors hit

- **Servo:** `error: could not compile servo-spike (bin "servo-spike") due to 6 previous errors`. This was my mistake. I changed the dependency list while the build was running. Servo itself had compiled.
- **Servo sandbox:** stops with an error on this Mac. See 4.2.
- **Servo pages:** `GLD_TEXTURE_INDEX_2D is unloadable`, printed once. The page still drew.
- **Screenshots:** macOS refused `screencapture` because there is no screen-recording permission. The programs capture their own windows instead.
- **System tools:** nothing was installed system-wide by me. CMake and Ninja came from a project-local folder.

The test programs (`wry-spike`, `servo-spike`, `probe`) are not in this repository.

## 4. Precise answers

### 4.1 WKWebView: what we can and cannot see or block

**The test.** A local page made 27 kinds of request to a pretend tracker. The tracker counted what really arrived. The kinds were images, styles, fonts, scripts, frames, video, audio, objects, fetch, XHR, beacons, event streams, WebSockets, pings, redirects, CSP reports, workers, shared workers, service workers and WebRTC. [measured here]

| Setup | What reached the tracker |
|---|---|
| No blocking | All 27 kinds |
| Block list for `http` and `https` only | WebSockets (page and worker) and WebRTC |
| Block list for every address type | **Only WebRTC** |
| The same list, plus a script that removes WebRTC | **Nothing** |

So **service workers, media, subresources and WebSockets can all be blocked.** The WebSocket rule must match `ws` and `wss`, which is an easy mistake to make.

**What we cannot do:**

- **See the requests.** Our Rust code was told only about page and frame navigations. It was not told about any image, script, fetch or WebSocket. [measured here]
- **Take over web loading.** Asking to handle `https` ourselves raises an error (output above). [measured here]
- **Read or change a response** before the page gets it. I found no public function for this. [sourced: WebKit headers in the macOS 27.3 SDK]
- **Count what was blocked.** I found no public report of a blocked request. The "what was blocked" screen in our TODO needs another method. [sourced: same headers]
- **Block WebRTC with a list.** It uses UDP, which lists do not cover. [measured here] Removing it by script also breaks video calls, so it should be a per-site choice.

**What block lists can and cannot do:**

| Point | Result |
|---|---|
| Size | 150,000 rules worked and compiled in 1.6 s. 150,001 were refused. [measured here] [Same limit in the source](https://github.com/WebKit/WebKit/blob/main/Source/WebCore/contentextensions/ContentExtensionParser.cpp). Several lists can be used together [inferred, not tested] |
| Actions that worked | Block, hide by CSS [measured here]. "Block cookies" was accepted, but I did not check its effect |
| Redirect | Accepted but **did nothing** to an image request [measured here] |
| Change headers | My rule was refused [measured here]. The source has this action, so the format may have been wrong |
| Patterns | "a or b" patterns such as `(ads|track)` are refused [measured here] |
| Decisions in code | None. All rules are fixed before the page loads [inferred from the interface] |

**A second layer: our own local proxy.** WebKit sent its traffic through a small proxy I ran, and the proxy could refuse a site by name. It sees names such as `example.com:443`, not full addresses. [measured here, HTTPS pages only] This could give us an exact count of blocked sites and hidden-tracker (CNAME) checks [inferred].

**Fingerprinting we cannot change through public settings:**

- Canvas and audio gave the same result in two separate runs, so no noise is added by default. [measured here]
- WebKit already hides some details: it says "Apple GPU", and 8 processors on this 10-core Mac. [measured here]
- Screen size, time zone, language and optional fonts such as Papyrus and Futura were visible. [measured here]
- The SDK has public settings for the browser name, Global Privacy Control (macOS 27) and a stricter security mode that turns off fast JavaScript (macOS 26.4). It has **none** for canvas, audio, fonts, screen or WebRTC. [sourced: `WKWebpagePreferences.h`, `WKWebView.h`]
- WebKit has **private** switches, including [WebRTC and WebGL](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/API/Cocoa/WKPreferencesPrivate.h). Apple can change these without notice, so we should not rely on them. [sourced]
- We can change values with an injected script, but pages can often detect that. [inferred]

### 4.2 Servo

**Sites.** Same 20 pages, logged out, first screen only, about 8 seconds each. [measured here]
Side by side: the pictures are not published, because they show other companies' pages and can show where the tester was.

| Result | Sites |
|---|---|
| **Failed** | YouTube ("Your browser can't play this video"), New York Times (blank), Netflix ("Something went wrong") |
| **Badly damaged** | Google Search (left edge of results hidden), GitHub (file details never load) |
| **Readable, with flaws** | Wikipedia and MDN (icons are black squares), X, Reddit and Facebook (missing logos, icons or codes), Apple (menu missing), Bing (simpler page), Amazon, LinkedIn, Instagram, DuckDuckGo, BBC, Stack Overflow, Hacker News, Google Maps |

- YouTube is partly our build: the published crate leaves video out unless we add GStreamer, a separate media library [sourced: [Servo book](https://book.servo.org/embedding/overview.html)].
- "Readable" does not mean "works". I did not log in, click, type or scroll.
- Servo's team says Cloudflare's check [does not pass yet](https://servo.org/blog/2026/12/11/servo-0.9.0-release/). [sourced]

**Crash rate.** 0 crashes in 26 short loads [measured here]. That is too few to promise stability. Servo has 91 open issues labelled as panics [sourced: GitHub search, 2026-12-28].

**No sandbox on Apple Silicon.** Turning it on gives: `Sandboxing is not supported on Windows, iOS, ARM, RISC-V targets and android.` [measured here] The line is [still in the main branch](https://github.com/servo/servo/blob/main/components/servo/servo.rs). By default Servo also runs everything in one process. [sourced: `opts.rs`, v0.9.0]

**Interface stability.** Not stable. There is a release about every month, each with a new 0.x number, which in Rust signals breaking changes. The long-term version (now 0.6) gets security fixes for 9 months on a "best-effort basis", with one named maintainer. The same page says using Servo "as a browser to render arbitrary content" carries a very different risk from showing trusted content. [sourced: [Servo LTS](https://book.servo.org/embedding/lts-release.html)]

**Can we intercept every request?** Nearly. Our code saw every kind Servo sent, including WebSockets, workers and beacons. [measured here] Three problems:

1. **Redirects hide the real destination.** When a site's own link forwards to a tracker, Servo asks our code about the *first* address again, not the tracker. The request got through. The cause is [`request.url()`](https://github.com/servo/servo/blob/main/components/net/request_interceptor.rs), where `current_url()` looks right. It is still in the main branch, looks like a one-line fix, and we should report it. [measured here, and read in the source]
2. **Blocking a frame stalls the page.** The page never reports that it has finished loading. The other 13 kinds I tested one by one were fine. [measured here]
3. Service workers and WebRTC are off by default, so they could not be tested. [measured here]

### 4.3 Could we ship our own WebKit?

**Possible, but not for a small team now.** I did not build it.

- **Size:** GitHub lists the repository at about 13.5 GB, with about 331,700 commits. [sourced: [GitHub](https://github.com/WebKit/WebKit)]
- **Pace:** about 3,700 commits in the last 30 days, against about 620 for Servo. [sourced: GitHub search]
- **Fixes:** Apple fixed WebKit holes on both 14 and 21 December. [sourced: [27.3](https://support.apple.com/en-us/150143), [27.3.1](https://support.apple.com/en-us/150285)] We would have to rebuild, test, sign and ship each time.
- **It can be done:** Microsoft's Playwright ships its own WebKit builds. Today it lists 27.2 while Apple ships 27.3.1. [sourced: [browsers.json](https://github.com/microsoft/playwright/blob/main/packages/playwright-core/browsers.json)]
- **What we may lose:** protected video, passkeys and Apple Pay may depend on Apple's own signing. Check before deciding. [inferred]
- **Cost:** at least one or two full-time engine engineers. [inferred]

**What we would gain:** real control of fingerprinting and every request.

### 4.4 Which plan is more realistic?

**WebKit first, with Servo growing behind it.** [inferred from the results above]

| | WebKit main, Servo experimental | Servo main, WebKit fallback |
|---|---|---|
| Everyday use | Works now | 5 of 20 popular sites fail or are badly damaged |
| Safety | Apple's sandbox | No sandbox for most pages |
| Tracking | One engine to test. Looks similar to Safari | Two engines to protect. A site opened in both sees one person with two fingerprints |
| Hiding in a crowd | Many Safari users | Very few Servo users, so each stands out |
| Deep control | Limited | Better |

An automatic fallback is also a leak in itself: a page can break on purpose to make us switch engines. If we ever offer Servo, the user should choose it, with separate cookies and storage.

**Others have taken this route.** DuckDuckGo's open-source Mac browser uses WebKit block lists in its code [sourced: [repository](https://github.com/duckduckgo/apple-browsers)]. Kagi's Orion is also [based on WebKit](https://help.kagi.com/orion/faq/faq.html) [sourced].

## 5. Speed and web standards

**Speedometer 3.1** (higher is better)

| Engine | Score | Source |
|---|---|---|
| WebKit | 53.7 ± 13 | [measured here], 5 rounds, battery at about 14% |
| Servo | 20.2 ± 2.1 | [measured here], same settings |
| WebKit | 58.5 to 60.8 | [measured here] by the benchmark lead, 3 runs, battery |
| Chrome 159 | 65.8 to 66.3 | [measured here] by the benchmark lead, 3 runs, battery |
| Servo 0.9.0 | 11.84 (7.66 in 0.6.0) | [sourced: [Servo](https://servo.org/blog/2026/12/11/servo-0.9.0-release/)], another laptop |

These are early numbers. **Do not publish them.** The Mac was on battery and busy. JetStream and MotionMark belong in the benchmark report.

**Web Platform Tests.** I calculated these from the raw public files. The score is the average for each file, over the 129,043 files that all four browsers ran. [measured here from [wpt.fyi](https://wpt.fyi/) data, 18 to 28 December 2026]

| Chrome 159 | Firefox 162 | Safari 27.3 | Servo 0.9.0 |
|---|---|---|---|
| 91.6% | 86.6% | 84.9% | 74.2% |

Servo's own chart shows 67.9%, because it counts differently. It was 45.6% on 1 January 2026, so progress is fast. [sourced: [Servo](https://servo.org/wpt/)]

## 6. AI agent control

The agent lead covers this fully in [03-agent.md](03-agent.md), section 9. What I ran:

| | WebKit | Servo |
|---|---|---|
| Run JavaScript and get a result | Yes [measured here] | Yes [measured here] |
| Screenshot | Window capture [measured here]. `takeSnapshot` exists, not run | Window and `take_screenshot` [measured here] |
| Input and accessibility tree | Not tested | Not tested |

**The Rust bindings lag behind Apple.** `objc2-web-kit` 0.3.2 is from October 2025. See the note in section 9.

## 7. Second engine for background agent work

**Recommendation: no.** Do not put a second, lightweight engine in the browser. Run background work in a hidden WebKit view with its own temporary storage. I read these projects but **did not run them**.

| | Obscura | Lightpanda | Blood Browser |
|---|---|---|---|
| Language, license | Rust, Apache-2.0 | Zig, **AGPL-3.0** | Blood, MIT |
| **Contains V8** | **Yes**, version 150.4.0 through `deno_core` | **Yes**, own fork | **No**, own JavaScript engine |
| Usable as a Rust library | **Yes**, from GitHub only | No, separate process | No, separate process |
| CDP | Yes | Yes | Yes |
| Layout and drawing | Yes, its own CPU renderer | Text-only pictures | Yes, its own |
| Published web-compat score | None found | [Public page](https://perf.lightpanda.io/wpt), not read | 71.0% of its script tests, 66.6% of its visual tests |
| Age and people | 8 months. One person made most commits | Since 2023, several main contributors | **3 days** old in public, "pre-alpha" |
| Page sandbox | Found only for its WebGL helper | None found | Its security page says its processes "are not a sandbox" and "no security audit" |
| Everyday visible browser? | **No**, headless | **No**, headless | **No**, headless |

[sourced: [Obscura](https://github.com/h4ckf0r0day/obscura), [Lightpanda](https://github.com/lightpanda-io/browser), [Blood Browser](https://github.com/context-dot-dev/blood-browser), code and docs read 2026-12-28]

**Why no:**

- **The agent would see a different page.** The user could approve an action on a page that the agent never saw in that form. This is the most serious problem. [inferred]
- **It is less safe.** Pages can be hostile, and I found no full page sandbox in any of them.
- **Everything doubles:** blocking, cookies, fingerprinting, updates and testing. [inferred]
- **Other concerns.** Lightpanda [sends usage data by default](https://github.com/lightpanda-io/browser#readme), and its AGPL license would affect our own. Obscura's "stealth" mode does not fit our promise to be open about what we do.
- **Careful:** the `obscura` package on crates.io is a **different project** from 2019. Do not install it by name.

**V8 is still the user's decision.** If V8 is also out, only Blood Browser remains of these three.

**A conflict in our plan.** TODO phase 4 wants us to beat 95.15 on an x86 **Linux** machine. System WebKit runs only on Apple systems, so the browser recommended here **cannot enter that contest**. We need to drop that target, or treat a headless tool as a separate project. Servo is the natural first candidate, as it is Rust and has no V8. I have not measured whether it could win. [inferred]

## 8. When to look again

Move Servo up when **all** of these pass, checked every three months:

1. A working page sandbox on Apple Silicon.
2. The redirect and blocked-frame bugs are fixed.
3. At least 19 of our 20 sites work, including logging in and video.
4. Speedometer is at least 70% of WebKit's on the same Mac.
5. The privacy lead's basic storage and cookie tests pass.

Consider our own WebKit build if a protection we have promised needs it **and** we have people to keep it patched.

## 9. Risks and limits

**Top risks**

1. **Apple's limits.** No view of single requests, and few fingerprinting settings. *Reduce it:* block lists, a local proxy, and honest claims.
2. **Apple's timing.** People who do not update macOS keep old engine holes. *Reduce it:* warn about old versions, and set a minimum one.
3. **Windows later.** `wry` uses Microsoft's WebView2 there, which **is Chromium**. That breaks the "No Chromium" rule, so Windows needs Servo or another plan. [sourced: [wry](https://github.com/tauri-apps/wry)]

**Bindings.** Use `objc2-web-kit` directly for privacy features. `wry` is fine for the window, but it does not offer block lists. Newer macOS 27 features need small bindings written by us.

**Limits of this work**

- Sites were tested once or twice, logged out, for a few seconds. I did not check that YouTube's video plays in WebKit; the video area looks blank in the capture.
- Site pictures have my edits: location details, maps and login codes are blurred.
- WebKit's sandbox was not attacked or tested. I rely on Apple for that row.
- One WebKit picture (Instagram) has a stray letter in a field. Someone may have typed while the test window was open.

## 10. Dropped: Chromium (kept for the record)

Stopped on the user's decision. What we had learned:

- CEF 158 through the Rust `cef` crate opened example.com here. The build took 4 min 5 s and the app was 345 MB. [measured here]
- The newest `cef` crate used version 158, which CEF already [listed as unsupported](https://chromiumembedded.github.io/cef/branches_and_building). Chrome now releases every two weeks and CEF follows every second version, so patching would have been constant work. [sourced]
