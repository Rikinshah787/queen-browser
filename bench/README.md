# Browser benchmarks

Plain Node scripts that run browser benchmarks on macOS and save every raw number. No npm packages.

Needs: Node 22 or newer, git, and Xcode's command line tools.

## Quick start

```sh
cd bench
./fetch-suites.sh                                  # once: downloads the benchmark suites, about 730 MB
./final.sh                                         # the full proof run: takes over the screen for hours, see the file for lengths
./final.sh queen="/path/to/Queen Browser.app"      # the same, plus our app
node run.mjs speedometer --headed                  # one test only
node sources/fetch.mjs                             # recalculates the published numbers quoted in the report
```

Downloads and temporary profiles go to `bench/.work`. Set `BENCH_WORK=/some/folder` to put them elsewhere. Results are saved as JSON in `bench/results`.

## Tests

| Command | What it measures | Better |
|---|---|---|
| `speedometer` | Web app responsiveness, Speedometer 3.1 | Higher |
| `jetstream` | JavaScript and WebAssembly, JetStream 3.0 | Higher |
| `motionmark` | Graphics, MotionMark 1.3.3 | Higher |
| `startup` | Process start to first local page loaded, new profile | Lower |
| `memory` | Memory with one tiny page, and with 10 identical local tabs. Each browser treats background tabs as it does by default | Lower |
| `pageload` | Load time, data and requests for the sites in `urls.txt`, with a new profile for every page. Chrome, Brave and Edge only | Lower |

## How a run works

1. The browsers run in a new random order in every round. The seed is saved, so the order can be reproduced.
2. Before each run the Mac rests (`--rest`, 30 seconds by default). This matters because a MacBook Air has no fan.
3. The harness starts a separate instance with a temporary profile and one local address. Nothing controls the browser while it runs.
4. Every browser reports in the same way: the local server adds a small script to the suite's page, which starts the test and posts the score back. The suite is otherwise unchanged.
5. After five rounds, `--extra-rounds` adds more if some runs were not valid. An extra round always includes every browser.

**A run is valid only if** the Mac was on mains power, low power mode was off, macOS gave no heat warning, the screen was unlocked and the window visible all the time, and other programs used no more than 1 of the Mac's CPU cores on average (`--max-background`). The rule was fixed before the runs and never looks at the score. Failed and invalid runs stay in the file with the reason.

**The file says `FINAL` only if** every browser has at least 5 valid runs. Otherwise it says `PROVISIONAL`.

**A win is counted only if** the gap between the medians is larger than the wider of the two spreads (highest minus lowest). Otherwise it is a tie.

`headless.mjs` is separate and short: it reads pages without a window, one alone and then 100 with 4 open at once, and checks every answer. `node headless.mjs queen="/path/to/Queen Browser.app"`. It compares our `--headless` with Chrome and Brave, which are controlled in the usual way.

Other options: `--browsers`, `--runs 5`, `--tabs 10`, `--urls file`, `--seed`, `--label text`, `--wait-quiet 20` (wait up to 20 minutes for a quiet Mac before each run), and `--quick` (checks that the harness works; its scores are not results). Without `--headed`, Chrome and Brave run with no window and WebKit in a click-through one. That is useful while someone is using the Mac, but those runs are never valid.

## Testing our own app

`--browsers queen="/path/to/Queen Browser.app"` works for any app that does this:

| The app must | Why |
|---|---|
| Accept `--temporary-session --window-size=1440,900 URL...` | One tab per address, the first in front. `--app-args "..."` changes the options if ours end up different |
| Keep nothing from a temporary session, and share nothing with the normal one | Every run starts clean, and the tester's own data is never touched |
| Allow a second instance next to one that is already open | The harness starts the program inside the bundle directly |
| Load `http://127.0.0.1:PORT` | macOS blocks plain `http` in an app unless its Info.plist allows local addresses, and our HTTPS-first feature must allow it too |
| Quit on SIGTERM | The harness stops only the process it started |

`macos/main.swift` is a small app that already follows these rules, so the same path is tested in every run.

## What `webkit` is

Safari cannot be automated without changing a Safari setting, so the harness does not use Safari. `webkit` opens the benchmark in the WebKit that ships with macOS, the engine Safari uses. Call its results "system WebKit", never "Safari". It has no address bar, tab strip or ad blocking, so its `startup` and `memory` results are a lower limit for a WebKit browser, not a finished browser.

macOS starts WebKit's helper processes on an app's behalf. `macos/owner.c` asks macOS which app each helper belongs to, so that Safari or another WebKit app never counts towards a result.

It is also the control for our own app: the difference between the two is the cost of our own code.

## Known limits

- One Mac model. Other Macs may give a different order.
- `--headed` opens windows that must not be covered. A covered window makes the run invalid.
- Nothing runs while the screen is locked. `final.sh` keeps the display on, but do not lock the Mac or close the lid.
- Headless Brave with a new profile closes by itself about 32 seconds after launch, so `jetstream` needs `--headed` for Brave.
- `memory` uses simple local pages from one address. Real sites use more, and Chrome may share processes between tabs of one site.

## Other folders

- `sources/fetch.mjs` recalculates the published figures quoted in the report from public raw data.
- `leaderboard-vm/` runs the automation leaderboard and Speedometer for Servo inside an isolated Linux VM, without Chromium.
- `results/` holds the raw output of every session. Files from before 20:25 on 2026-12-28 (names up to `2026-12-29T04-06-47`, which are in UTC) were made with an earlier version of the harness: 3 to 5 runs on battery, a rotating order, and background load recorded only as the system's load average.

## Rules for a result we publish

1. Only a `FINAL` file counts. Never publish a provisional number as a result.
2. Give the median, the lowest and highest values, and the number of runs.
3. Compare browsers from the same session only.
4. State the versions, macOS version, Mac model and date. They are in the file.
5. Use default settings for every browser, including ours. If we turn something on for a test, users must have it on too.
6. Publish the losses with the wins.
7. Say if nobody outside the project has repeated the run yet.

## Safety

Each browser starts as a separate process with a new temporary profile, which is deleted afterwards. The harness only stops processes it started and does not read your own browser profiles. Result files contain the Mac's model and system version, but no names of running programs.

`pageload` visits the public sites listed in `urls.txt` from your connection.
