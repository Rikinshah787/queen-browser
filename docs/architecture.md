# How the code is organised

## Crates

| Crate | What it holds | May use `unsafe` |
|---|---|---|
| `queen-engine` | The engine interface: traits and types, with no WebKit in it | No |
| `queen-engine-webkit` | That interface on top of the WebKit in macOS, and a few safe AppKit helpers | Yes, with a safety comment on each block |
| `queen-agent` | The assistant: its plan, its hands on the page, and the rules for what needs an OK | No |
| `queen-mac-model` | The language model of macOS, through a small piece of Swift | Yes, with a safety comment on each block |
| `queen-app` | Tabs, address bar, settings, window, `--headless` and `--mcp` | No |
| `queen-testkit` | A local web server and a runner for main-thread tests | No |

`shell.rs` makes all decisions. It knows only the `Engine` and `Window` traits. In `shell/`, `events.rs` says what pages change, `memory.rs` what outlives a page, and `view.rs` what the window shows. `library.rs` holds history and bookmarks. `window/` draws what the shell says and sends back what the user does. Only `window/`, `main.rs` and the test programs name `WebKitEngine`, because something must put the page on screen.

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
| 7 | Stop a navigation or form before data leaves | Partly. Tested with a form. **Gap:** `fetch` and other requests from scripts are not navigations, and WebKit does not show them to us. A block list can stop them, as it does for local addresses and trackers |
| 8 | Temporary and named sessions | Tested, also in the finished app |
| 9 | Stable page and frame identity | Tested. Every new document has a new number, and old numbers give an error |
| 10 | See and stop every request | Missing. `request_control` is `Navigations` |
| 11 | Request start and finish events | Missing. `request_log` is false |
| 12 | Exact network log | Missing. `request_log` is false |
| 13 | A hidden view that draws and accepts input | Partly. Pages in the background load and run scripts, but input gives `Unsupported` (`background_input` is false). Nobody has tested whether they still draw |

Finding text, zoom, the print panel and saving files that a page offers are tested too. With a zoom, all positions stay in CSS pixels. Other parts of the interface that return `Unsupported` now: `download`, which would save an address without a page that offers it.

Another engine, for example Servo, may lack things that WebKit has. `Capabilities` and `Feature` therefore also have names for isolated scripts, frames from other sites, screenshots and trusted input.

## Private parts of WebKit

The product uses only public calls, with these exceptions. Each one needs a decision, a fallback and a line here.

| What | Why | Fallback |
|---|---|---|
| The answer "allow without trying app link" for page navigations (`ALLOW_WITHOUT_APP` in `delegate.rs`) | With the public answer, a link can open another installed app instead of the page | The public answer, on every macOS version on which our tests have not run |
| The setting `peerConnectionEnabled` of `WKPreferences` (`allow_calls` in `page.rs`). We ask first if it is there | Video call connections (WebRTC) must be off everywhere. Our script `calls.js` takes them away, but WebKit runs no script in the first, empty document of a frame or window, and a page could take them from there | The script alone. It runs in every case |

About the first line: the tests show that pages, forms, redirects and new windows still load with it. **It is not tested that it stops app links**, because that would open another app. We know that only from reading WebKit's source. Tests use a few more private calls, for example to end the process of a page.

## Known limits for users

- A page can save one file for each click or key press. A load that the user starts in the browser itself can always lead to a file. Everything else is refused, and so are all files with `--temporary-session` and with `--headless`. If a frame in a page sends a file and the user did nothing just before, it is refused silently.
- A download cannot be stopped or paused. It goes on when its tab is closed, but not when the browser ends, and then a file that ends in `.part` can stay in the folder. "Save as" and the download items of the right-click menu are missing.
- A print button inside a page does nothing, because WebKit does not tell us about it. The browser's own print command works.
- Camera and microphone are always refused.
- Links to `mailto:` and other apps are refused.
- A link that the user opens in another program comes as a tab in front, or in the tab on screen if that one is still empty. It never opens in a private tab. Only `http` and `https` links are accepted (`native/links.rs`).
- Frames with inline content (`srcdoc`, `data:`, `blob:`) are refused, because only `http`, `https` and `about:blank` may load. Some embedded parts of pages stay empty.
- A window that a page opens becomes a tab, also if the page asks for a small window. The two pages can talk to each other, as the HTML standard says, so "sign in with ..." buttons can work. This is tested with a local imitation, not with real sign-in services.
- A page can open one window for each click or key press. Without one, it must wait 2 seconds.
- Sites with a password box from the server (HTTP authentication) do not work.
- A page can fill the screen after a click or key press of the user, for example with a video. A press by the assistant does not count. Such a page can draw everything, also a false address bar. So our own sign names the site for 4 seconds, in a small window above WebKit's (`full_screen.rs`), and again each time when the user types a letter. It names the page in the tab, also if a frame inside it fills the screen. Esc works even if the page is busy, and to come back the page needs another click. A question of the page, the file chooser, another tab and the shield end full screen, and there is none while the assistant works. `--headless` and `--mcp` do not have it.
- A public site cannot open pages, frames, windows or forms on this Mac or in the local network, also not through a redirect. The user can open every address.
  WebKit does not tell a redirect of the user's load from an attempt of the page on screen. So if the user opens a local address from a public page and that address redirects to another local one, as many routers do, a new page takes over the tab and loads what the user typed again. This happens once. The history of that tab is lost, but only in this case.
  Scripts, pictures and other parts of a page follow the same rule through a WebKit block list (`block.rs`). WebKit does not tell us what it blocked.
  **Gaps:** a public host name that leads to a private address is not noticed. On sites where the user allows video calls, those connections do not follow the block list. A frame from a public site inside a local page has the rights of that page for scripts and pictures, and can be redirected to a local address.
- Only the page itself and frames of the same origin can ask something. Every other frame gets a no at once. The buttons of a question start to work after half a second, so that a double-click cannot answer a question that has just appeared. From the third question of a site on, there is a button that stops all further ones, until the user goes somewhere else.
- One page at a time can ask for files. The sheet names the site and closes when its page goes away.
- A page with an invalid certificate does not open, and there is no way around that.
- If a page of another site is on screen, a site gets no `SameSite=Strict` cookies for an address that the user types, and can look as if the user had logged out. A second load sends them. WebKit takes the page on screen as the one who asks. The public settings of a request do not change that.
- There is one window. After a restart, a tab comes back only with its last address, and only if the user has turned that on. "Reopen Closed Tab" does the same.
- Turning a protection off or on for a site counts from the next load of its pages, and also for its subdomains.

## Trackers and video calls

**Trackers.** The page of a site cannot load anything from the hosts in `lists/trackers.txt`, or from hosts below them (`trackers.rs`). The user can still open such a site itself. `lists/README.md` says where the names come from and which license they have.

- WebKit needs 1.2 seconds to compile the list on an Apple M5, and up to 445 MB of memory for that moment. This happens once for each new list, in the background, and the result (42 MB) stays in WebKit's own folder. It begins as soon as the window is there. A page that the user opens before it is done waits for it, so no page loads without the list. `--headless` and `--mcp` wait too. The next starts find it, and the smaller list for local addresses, in 2 milliseconds together. When many copies of the program start at once, some of them fail to compile, look again and take the list of another one.
- If the user turned the blocking off for a site, the list is taken off the page just before a document of that site arrives, and it is put back before the next one. The site in the tab counts, not a frame inside it.
- `PageState::blocked` names the trackers that the document itself wanted to show, for example scripts and pictures. WebKit does not say what it blocked, so our isolated script reports hosts from which an element could not load, and the engine looks them up in the list. Requests by scripts, like `fetch`, are blocked too, but they are not in the count.
- The panel of the shield can copy these names as a picture that users can share (`receipt.rs`). It is drawn on the Mac, goes only to the clipboard, and only after a click. The real number of trackers can be higher, because the picture has the same count.
- **Gaps:** only whole hosts are on the list. A tracker that shares its host with something useful gets through, for example Meta's `fbevents.js`. So does one that hides behind a name of the site itself. The lists also make exceptions for some sites, and we do not use them, so a part of a page can be missing until the user turns the blocking off there.

**Video calls.** With WebRTC, a site can see the real address of the Mac, also behind a VPN, and no block list stops these connections. They are off, except on the sites that the user chose. Two things do that: a private setting of WebKit (see above), and `calls.js`, which takes them away from every document before the page's own scripts run. A test tries 15 ways to get around that and watches for packets. Camera and microphone are still always refused, so on such a site a call works, but without the user's own sound and picture.

- If Apple removes the private setting, a page can again make a connection from the first, empty document of a frame.
- The setting belongs to a whole page with its windows, not to one document. So if the user allowed calls on a site, another page can use the first, empty document while it opens that site, in its own tab or in a new window. The same holds for the first moment after going back from that site.
- `WebTransport` also uses UDP, but it follows the block lists. We tested that with a local address.

## Which address is shown

The window names the document that is on screen, not a load that has only been asked for. WebKit's `WKWebView.URL` can already be the newer load at the moment an older one appears, so we do not use it for this.

1. When a new document appears (`Committed`), its address is unknown. The address bar is empty.
2. The engine asks the document for its address in our isolated world, where the page cannot change the answer. The answer is dropped if another document has appeared since.
3. `LoadFinished` waits for that answer, for 5 seconds at most.
4. If there is no answer after half a second, for example because the page is busy, the window says "Site not confirmed". A late answer still counts. In our test WebKit did not draw such a page before it answered.

While nobody types, the address bar shows a sign, the host, and the rest of the address in gray:

- The sign is a lock, or a triangle with "Not secure". The lock is there only if the address is `https` and WebKit says that everything in the page came encrypted. In our test WebKit refused or upgraded all other parts by itself.
- If there is too little room, the start of the host is left out and not the end, because the end says who owns the site.
- An address that the user typed stays there while it loads, in gray and after an arrow: `site.example → https://other.example/`. The host before the arrow is the page on screen. If the load is stopped, refused or turns out to be a file, the address bar shows only the page on screen again. If the server cannot be reached, the typed address stays, so that "reload" tries it again.
- In a private tab, the mark "Private" stands before all this, also while the user types.

A page can stop a load that the user started, or be too busy to let it begin. WebKit does not always report this, so we also wait 2 seconds for the load to begin. After the first time we start the load again. After the second time a new, empty page takes over the tab, and the history of that tab is lost. An address that a page opened in a new tab is not shown until it is on screen.

Only an empty tab that the user opened shows our start view. A window that a page opened never does: the user could take it for a new tab, while the page can still change it.

The panel of the shield closes when another document appears. Otherwise a page could bring another site under a switch that the user is about to click. If the list of trackers is missing, or not ready yet, the panel and the start view say that trackers are not blocked, and the switch is off.

While the user types, the first row of the list says what Enter does: open an address, or search with the search engine of the user. The other rows are bookmarks and visited pages. Nothing that is typed leaves the Mac before Enter. The titles in the list come from pages, so the host has its own place there, and a long title cannot push it out.

## What is kept on the Mac

These files are in `~/Library/Application Support/<bundle id>/`. Only the user can read them, and nothing in them is ever sent. Cookies and site data are in WebKit's own folder.

| File | What is in it |
|---|---|
| `settings.conf` | The settings, see below. The browser changes only `allow_trackers` and `allow_calls`, and every other line stays as it is |
| `history` | Time, address and title of visited pages, for 90 days and for 20,000 pages at most. "Clear History…" empties it |
| `bookmarks` | The same for bookmarks |
| `tabs` | The addresses of the open tabs, only with `restore = yes` |

macOS keeps the size and the place of the window in the preferences of the app. A temporary session and `--window-size` neither use nor change them.

User names and passwords in addresses are left out. A temporary session (`--temporary-session`, or a second copy of the browser) neither reads nor writes `history`, `bookmarks` and `tabs`. It reads the settings, but does not change the file.

**Icons of sites.** After the first page of a site has loaded, a small script in that page loads its icon from the place that the page names (`icon.js`). No icon service takes part, so nobody else learns which sites are visited. This happens once for each site after a start, and never in a private tab. The process of the page opens the file and hands over 64 by 64 dots, so the browser never reads a picture file that comes from a site. Icons are only in memory.

**Private tabs** share one temporary session of the engine, which ends with the last of them. Then their cookies and site data are gone, and also what the assistant said about them. Windows that their pages open are private, too. Private tabs are not in the history, not in the `tabs` file, and "Reopen Closed Tab" does not know them. The list under the address bar shows no bookmarks and visited pages there, and the History menu no pages, because someone could look at the screen. Two things stay, because the user asks for them: files that were saved, and bookmarks. If the user turns off a protection in a private tab, that ends with the last private tab.

## Commands

| Command | What it does |
|---|---|
| `cargo run` | Runs a debug build |
| `./check` | All checks. Opens windows for a few minutes, and needs `cargo-deny` |
| `scripts/bundle.sh` | Builds `target/bundle/Queen Browser.app` |

The name and bundle identifier are set in `branding.env` only.

Settings are in `~/Library/Application Support/<bundle id>/settings.conf`:

```
# duckduckgo (default), startpage, mojeek, or an https address with {query} in it
search = duckduckgo

# yes: open the tabs of the last time again. The default is no
restore = no

# Sites with a protection turned off. The shield in the toolbar changes these two lines
allow_trackers = site.example other.example
allow_calls = site.example
```

`cargo run --release --example pictures -- FOLDER` takes pictures of the window, light and dark. The sites and trackers in them are invented, and the program paints the buttons of the window and one switch in the colours that they have when the window is in front.
