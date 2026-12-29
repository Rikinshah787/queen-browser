# Queen Browser

**A private web browser for Mac that has to prove it.** Open source, written in Rust, and built on the WebKit engine that comes with macOS. No Chromium.

### [Build it on your Mac ↓](#build-it) · [Website](https://rikinshah787.github.io/queen-browser/)

> [!WARNING]
> This is an early version for developers. Known security problems are still being fixed. Do not log in to accounts or type anything private in it yet.

![Queen Browser on a Mac, showing its own website](docs/screenshot.png)

## Why another browser?

Most browsers ask you to trust their privacy promises. We want you to be able to check ours.

The plan is a **privacy receipt**. For each private session, it will list every web host that the browser's network layer contacted or blocked, say what it cannot see, and come with a script to compare the list with what macOS itself reports. It is not built yet.

We tested the idea before building it. In 15 page loads, all 140 connections in our record matched the outside view, but two of the five sites also went around it. [The report](docs/research/06-privacy-receipt.md) shows what works, what does not, and what a receipt can never see.

## Build it

You need macOS 27 or later, the Xcode Command Line Tools and [Rust](https://rustup.rs) 1.100 or later.

```sh
git clone https://github.com/Rikinshah787/queen-browser.git
cd queen-browser
scripts/bundle.sh
open "target/bundle/Queen Browser.app"
```

The app is about 1 MB, because the engine is already part of macOS.

## Status

| Part | State |
|---|---|
| Window, tabs, address bar, shortcuts, page dialogs | Works |
| Temporary sessions, with `--temporary-session` | Works |
| Security review fixes | In progress |
| Benchmarks of our own build | Next |
| Headless mode for scripts and AI agents | Works |
| Websites cannot reach your home network | Works for pages, frames, scripts and pictures. [Known gaps](docs/architecture.md) |
| Opt-out signal (GPC) for sites that sell data | On, for encrypted sites |
| Tracker blocking | Planned |
| Privacy receipt | Idea tested, not built |
| AI agent that asks before it acts | Planned |
| Downloads, history, bookmarks | Not yet |
| Signed download | Planned for the first release |

We make no speed or privacy claims yet. When we do, the script and the raw data will be in this repository, and so will the tests that we lose.

## Is it headless?

Both. It is a normal Mac app with a window. The same program also reads pages without one, for scripts and AI agents:

```sh
QUEEN="target/bundle/Queen Browser.app/Contents/MacOS/queen-browser"
"$QUEEN" --headless https://example.com
"$QUEEN" --headless --script='return [...document.links].map(a => a.href)' --pictures=shots https://example.com
```

Each address gives one line of JSON. It opens no port, keeps nothing on disk about the pages, and has the same protections as the window. It needs a Mac where someone is logged in. All options are in [docs/launch-options.md](docs/launch-options.md).

## Help us

**The most useful thing you can do is try to break it.** Build it, then [report what went wrong](https://github.com/Rikinshah787/queen-browser/issues/new). Report security problems [in private](SECURITY.md).

To change the code, read [CONTRIBUTING.md](CONTRIBUTING.md) and [how the code is organised](docs/architecture.md). The reasons behind our choices are in [docs/research](docs/research) and [docs/decisions](docs/decisions).

## License

[MPL-2.0](LICENSE). You can use it anywhere. If you share a changed version of our files, share those changes too.
