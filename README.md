# Queen Browser

**A private web browser for Mac, with an AI assistant that runs on the Mac itself.** Open source, written in Rust, and built on the WebKit engine that comes with macOS. No Chromium, no account, no cloud.

### [Get it](#get-it) · [Benchmarks](#benchmarks) · [Website](https://rikinshah787.github.io/queen-browser/)

[![The assistant has filled in a booking and asks before it presses "Pay $412"](docs/assistant.png)](https://rikinshah787.github.io/queen-browser/film.mp4)

*A real run on a test page. [Watch it from the start](https://rikinshah787.github.io/queen-browser/film.mp4) (17 seconds, no sound).*

> [!WARNING]
> This is an early version. Try it, test it, break it. Do not log in to accounts or type anything private in it yet.

## What it does

**An assistant that stays on your Mac.** Press Command-J and say what you want: "Find the cheapest direct flight to Tokyo and start the booking". It reads pages, follows links, compares and fills in forms. It uses the language model of macOS, so it sends no page to an AI company.

**It asks before it acts.** When a button pays, orders, sends, deletes or signs in, it stops and asks you, every time. It never types passwords, codes or card numbers. These rules are [plain Rust code](crates/queen-agent/src/rules.rs), not a request to the model. They go by the words on the page, so a page that lies about its buttons can still get something past them. [How it works, and its limits](docs/assistant.md)

**Less tracking.** It blocks 101,801 known tracking hosts and shows which of them a page wanted to load. One click copies that as a picture, if you want to share it. It also keeps websites out of your home network, and turns off video call connections, which can show your real address, until you allow them on a site. Some things [still get through](docs/architecture.md).

**Made for your AI tools, too.** Claude Code and other tools can [use the browser](docs/mcp.md) with the same rules. Scripts can read pages [without a window](docs/launch-options.md).

**And what a browser needs:** private tabs, bookmarks, history that stays on your Mac, suggestions while you type, search in the page, full screen, zoom, print, downloads. It can be your default browser.

## Get it

You need a Mac with macOS 27 or later.

**Download** (1.9 MB). GitHub builds this app from the code in this repository. Apple has not checked it, because we have no developer account yet.

```sh
curl -LO https://github.com/Rikinshah787/queen-browser/releases/download/v0.3.0/Queen-Browser.zip
ditto -xk Queen-Browser.zip . && open "Queen Browser.app"
```

To open links from other apps in it, move the app to your Applications folder first. Then choose Queen Browser → Set as Default Browser…

**Or build it yourself** with the Xcode Command Line Tools and [Rust](https://rustup.rs) 1.100 or later:

```sh
git clone https://github.com/Rikinshah787/queen-browser.git
cd queen-browser
scripts/bundle.sh
open "target/bundle/Queen Browser.app"
```

The app has only 3 MB, because the engine is already a part of macOS.

## Benchmarks

| | Queen | System WebKit | Brave | Chrome | |
|---|---|---|---|---|---|
| Start and show a page, ms, lower is better | **255** | 230 | 373 | 343 | Beats Chrome. Tie with System WebKit and Brave |
| Memory with one page, MiB, lower is better | **98** | 85.5 | 186 | 279 | Beats Brave and Chrome. Loses to System WebKit |
| Memory with ten tabs, MiB, lower is better | **841** | 819 | 622 | 840 | Tie with Chrome. Loses to System WebKit and Brave |
| Read 1 page without a window, ms, lower is better | **192** | – | 340 | 319 | Beats Brave and Chrome |
| Read 100 pages without a window, ms, lower is better | **666** | – | 1,005 | 900 | Beats Brave and Chrome |
| Speedometer 3.1, web apps, points, higher is better | **55.8** | 56.2 | 59.7 | 63.1 | Tie with System WebKit. Loses to Brave and Chrome |
| JetStream 3.0, heavy scripts, points, higher is better | **487** | 482 | 469 | 469 | Beats Brave and Chrome. Tie with System WebKit |

Measured on one Mac (Apple M5, 24 GB, macOS 27.3) with Chrome 159, Brave 159 and Queen 0.2.0 (the start and reading without a window: 0.3.0). Middle value of at least 5 valid runs in random order. "System WebKit" is an empty window with the engine of macOS, not Safari. A gap that is not larger than the spread of the runs counts as a tie.

We measured this ourselves, and nobody outside the project has repeated it yet. Please do: here are the [script](bench/README.md) and the [raw data](bench/results), also for the tests that we lose.

## What is missing

- **Not there yet:** extensions, sync, saved passwords, a settings window, the [privacy receipt](docs/research/06-privacy-receipt.md) that we want to build next.
- **Ads on YouTube** still appear. They come from the same servers as the videos, and version 0.3.0 can only block whole servers. The same goes for other sites that send their ads themselves. We are working on it.
- **The assistant is small.** It did all 22 tasks that we built it with, and 6 of 10 [new tasks on real websites](docs/research/data/07-assistant/README.md). It can misread a page, so read what it asks you.
- **Security:** we know some gaps and list them in [docs/architecture.md](docs/architecture.md). Nobody outside the project has reviewed the code yet.

## Who made this?

One person gives the direction, and a team of AI agents writes most of the code, the tests and this page. So don't believe it because it sounds good. Run the tests, repeat the benchmarks, and [tell us what broke](https://github.com/Rikinshah787/queen-browser/issues/new). Report security problems [in private](SECURITY.md).

To change the code, read [CONTRIBUTING.md](CONTRIBUTING.md) and [how the code is organised](docs/architecture.md). The reasons behind our choices are in [docs/research](docs/research) and [docs/decisions](docs/decisions).

## License

[MPL-2.0](LICENSE). If you share a changed version of our files, share those changes too. The [tracker list](lists/README.md) comes from EasyList and EasyPrivacy and has its own license.
