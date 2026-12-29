# How the code is organised

## Crates

| Crate | What it holds | May use `unsafe` |
|---|---|---|
| `queen-engine` | The engine interface: traits and types, with no WebKit in it | No |
| `queen-engine-webkit` | That interface on top of the WebKit in macOS, and a few safe AppKit helpers | Yes, with a safety comment on each block |
| `queen-app` | Tabs, address bar, settings, window | No |
| `queen-testkit` | A local web server and a runner for main-thread tests | No |

`shell.rs` makes all decisions. It knows only the `Engine` and `Window` traits. `window/` draws what the shell says and sends back what the user does. Only `window/`, `main.rs` and the test programs name `WebKitEngine`, because something must put the page on screen.

## Why direct AppKit and WebKit bindings, not wry and tao

We call AppKit and WebKit through the `objc2` crates. The engine test used wry and tao, which were quick to start with, but:

| Need | wry 0.58 | Direct |
|---|---|---|
| Scripts in an isolated world | Not offered. Scripts run where the page can see and change them | Yes |
| No way for a page to call the browser | wry adds a `window.ipc` message channel to pages | Pages get nothing. A test checks this |
| Dialogs, new windows and file choosers with a frame's real origin | Partly | Yes |
| Knowing the main frame from other frames before a navigation | Address only | Frame, method and cause |
| Shortcuts that a page cannot take over | Needs our own window class anyway | Yes |
| Moving to other systems | Easier | A new window crate for each system |

The last row is the price. On Windows, wry uses Chromium, which the project has ruled out, so wry would not have saved that work.

The toolbar is made of native AppKit views. A toolbar made of web content would be simpler to style, but page titles and addresses would then be inserted into HTML.

## The engine interface against the must-have list

The list is in `docs/research/03-agent.md`, section 9.3. Its last four points are wanted, not required. The tests are in `crates/queen-engine-webkit/tests/engine.rs`, and their names start with the number.

| | Must have | State |
|---|---|---|
| 1 | Open, stop, reload, back, final address, redirects | Tested |
| 2 | Isolated script in a chosen frame | Tested, also in a frame from another site |
| 3 | Element positions, visibility, what is at a point | Partly. **Gap:** elements inside a frame can be found, but not clicked, because their positions count from the frame and nothing maps them to the page (`frame_positions` is false). A point inside a frame gives the frame, not the element in it. Visibility does not see an element that is covered by another; use "what is at a point" for that |
| 4 | Trusted mouse, keyboard, scroll and text | Partly. Tested for the page on screen: click, text, eight keys, vertical scroll. **Gap:** pages in the background give `Unsupported`. No drag, right click or key combinations yet |
| 5 | Screenshot of the view or an area, with a time limit | Tested |
| 6 | Events | Partly. Tested: navigation, dialog, new window and its closing, file chooser, download. **Gap:** no event when page content changes (`page_change_events` is false). A crash is tested too, and scripts that wait for the page get a `PageCrashed` error |
| 7 | Stop a navigation or form before data leaves | Partly. Tested with a form. **Gap:** `fetch` and other requests from scripts are not navigations, and WebKit does not show them to us. A block list can stop them, as it does for local addresses |
| 8 | Temporary and named sessions | Tested, also in the finished app |
| 9 | Stable page and frame identity | Tested. Every new document has a new number, and old numbers give an error |
| 10 | See and stop every request | Missing. `request_control` is `Navigations` |
| 11 | Request start and finish events | Missing. `request_log` is false |
| 12 | Exact network log | Missing. `request_log` is false |
| 13 | A hidden view that draws and accepts input | Partly. Pages in the background load and run scripts, but input gives `Unsupported` (`background_input` is false). Nobody has tested whether they still draw |

Other parts of the interface that return `Unsupported` now: saving downloads.

Another engine, for example Servo, may lack things that WebKit has. `Capabilities` and `Feature` therefore also have names for isolated scripts, frames from other sites, screenshots and trusted input.

## Private parts of WebKit

The product uses only public calls, with one exception. Each exception needs a decision, a fallback and a line here.

| What | Why | Fallback |
|---|---|---|
| The answer "allow without trying app link" for page navigations (`ALLOW_WITHOUT_APP` in `delegate.rs`) | With the public answer, a link can open another installed app instead of the page | The public answer, on every macOS version on which our tests have not run |

The tests show that pages, forms, redirects and new windows still load with it. **It is not tested that it stops app links**, because that would open another app. We know that only from reading WebKit's source. Tests use a few more private calls, for example to end the process of a page.

## Known limits for users

- Downloads are refused, and the window says which site sent the file. If a frame in a page sends one and the user did nothing just before, it is refused silently.
- Camera and microphone are always refused.
- Links to `mailto:` and other apps are refused.
- Frames with inline content (`srcdoc`, `data:`, `blob:`) are refused, because only `http`, `https` and `about:blank` may load. Some embedded parts of pages stay empty.
- A window that a page opens becomes a tab, also if the page asks for a small window. The two pages can talk to each other, as the HTML standard says, so "sign in with ..." buttons can work. This is tested with a local imitation, not with real sign-in services.
- A page can open one window for each click or key press. Without one, it must wait 5 seconds.
- Sites with a password box from the server (HTTP authentication) do not work.
- Full screen from a page is off, because a full-screen page could draw a false address bar.
- A public site cannot open pages, frames, windows or forms on this Mac or in the local network, also not through a redirect. The user can open every address.
  WebKit does not tell a redirect of the user's load from an attempt of the page on screen. So if the user opens a local address from a public page and that address redirects to another local one, as many routers do, a new page takes over the tab and loads what the user typed again. This happens once. The history of that tab is lost, but only in this case.
  Scripts, pictures and other parts of a page follow the same rule through a WebKit block list (`block.rs`). WebKit does not tell us what it blocked.
  **Gaps:** a public host name that leads to a private address is not noticed. Video call connections (WebRTC) do not follow the block list. A frame from a public site inside a local page has the rights of that page for scripts and pictures, and can be redirected to a local address.
- The buttons of a question from a page start to work after half a second, so that a double-click cannot answer a question that has just appeared. From the third question of a site on, there is a button that stops all further ones, until the user goes somewhere else.
- One page at a time can ask for files. The sheet names the site and closes when its page goes away.
- A page with an invalid certificate does not open, and there is no way around that.
- The browser does not restore tabs, and it has no history, bookmarks or printing yet.

## Which address is shown

The window names the document that is on screen, not a load that has only been asked for. WebKit's `WKWebView.URL` can already be the newer load at the moment an older one appears, so we do not use it for this.

1. When a new document appears (`Committed`), its address is unknown. The host label and the address bar are empty.
2. The engine asks the document for its address in our isolated world, where the page cannot change the answer. The answer is dropped if another document has appeared since.
3. `LoadFinished` waits for that answer, for 5 seconds at most.
4. If there is no answer after half a second, for example because the page is busy, the window says "Site not confirmed". A late answer still counts. In our test WebKit did not draw such a page before it answered.

"Not secure" is missing only if the address is `https` and WebKit says that everything in the page came encrypted. In our test WebKit refused or upgraded all other parts by itself.

An address that the user typed stays in the address bar while it loads, in gray. The host label next to it still names the page on screen. If the load is stopped, refused or turns out to be a file, the address bar shows the page on screen again. If the server cannot be reached, the typed address stays, so that "reload" tries it again.

A page can stop a load that the user started, or be too busy to let it begin. WebKit does not always report this, so we also wait 2 seconds for the load to begin. After the first time we start the load again. After the second time a new, empty page takes over the tab, and the history of that tab is lost. An address that a page opened in a new tab is not shown until it is on screen.

## Commands

| Command | What it does |
|---|---|
| `cargo run` | Runs a debug build |
| `./check` | All checks. Opens windows for a few minutes, and needs `cargo-deny` |
| `scripts/bundle.sh` | Builds `target/bundle/Queen Browser.app` |

The name and bundle identifier are set in `branding.env` only.

Settings are in `~/Library/Application Support/<bundle id>/settings.conf`. There is one so far:

```
# duckduckgo (default), startpage, mojeek, or an https address with {query} in it
search = duckduckgo
```
