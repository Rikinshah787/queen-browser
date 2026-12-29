# Browser benchmarks: what we can beat, and how we will prove it

28 December 2026. Written by the benchmark lead for phase 0.

**How to read the numbers.** "Measured here" means I ran it tonight. "Sourced" means someone else published it, with a link. "Calculated" means arithmetic on one of those two. Anything I could not find or run says "not found" or "not measured".

**Every speed score measured here is provisional.** None meets the proof standard in the project plan, because the Mac was in use. Section 6 explains what is missing, and section 8 gives the one command that produces final numbers.

## 1. The short version

- **On engine speed, we should match Safari, not beat every browser.** Our browser uses the WebKit built into macOS, so Speedometer, JetStream and MotionMark mostly measure Apple's work.
- **Chrome wins Speedometer.** Safari is 6% behind it in Mozilla's lab.
- **Safari currently beats Chrome on JetStream 3 and MotionMark** in the same lab. We would share those results, not own them.
- **Privacy is our best chance of a clear win.** Brave passes 121 checks on PrivacyTests.org and Safari passes 61. Much of the gap is blocking, link cleaning and settings, which we can add without changing the engine.
- **Pages with many ads can load with fewer requests and less data than in Chrome and Safari.** Brave already does this, so expect a tie with Brave.
- **The automation leaderboard needs a separate tool.** Our browser cannot enter it: WebKit on the Mac does not run on Linux.
- **95.15 is not a fixed target.** The score depends on who else takes part. In our VM the same version of Blood Browser scored 100.

## 2. Win, tie or lose

### Our browser, built on macOS WebKit

| Rank | Benchmark | Verdict | Why |
|---:|---|---|---|
| 1 | PrivacyTests.org, against Chrome, Safari, Firefox and Brave | **Can lead** | Depends mostly on features we control. Mullvad and LibreWolf pass more, so we cannot claim first place overall |
| 2 | Requests and data on ad-heavy pages | **Can lead Chrome and Safari, tie Brave** | Comes from blocking. No gain on pages without ads |
| 3 | Startup | **Can lead, unproven** | A bare WebKit window starts faster than Chrome and Brave (section 6). Ours still has to add an interface |
| 4 | JetStream 3 | **Tie Safari, may lead Chrome** | Engine score. Test builds of both browsers are already faster, so the order can change |
| 5 | MotionMark | **Tie Safari, may lead Chrome** | Engine score. Not measured here |
| 6 | Web Platform Tests and Interop | **Tie Safari, lose to Chrome** | Engine score |
| 7 | Memory with many tabs | **May lead Chrome, tie Brave** | Bare WebKit used 20% less than Chrome with 10 simple tabs, and about the same as Brave. Provisional, and ours still has to add an interface |
| 8 | Speedometer 3.1 | **Tie Safari, lose to Chrome** | Engine score |
| 9 | Energy | **Unknown** | Not measured. It needs administrator access |
| 10 | Automation leaderboard | **Cannot enter** | Linux only |

### Servo, kept as an experiment

| Benchmark | Verdict | Why |
|---|---|---|
| Requests and data on ad-heavy pages | **Could lead Chrome and Safari** | Our code can stop requests, though the engine lead found that redirects to trackers got through |
| PrivacyTests.org | **Possible later** | The privacy lead found basic cookie protections missing (`04-privacy.md`) |
| Web Platform Tests | **Lose** | 74.2% per file, against 84.9% for Safari and 91.7% for Chrome |
| Speedometer 3.1 | **Lose clearly** | 12.3 against 32.4 for WebKit in the same VM: 38% of WebKit's score |
| JetStream 3, MotionMark | **Not found, not measured** | I found no current published score |
| Automation leaderboard | **Lose** | 70.8 against 100 in our VM |

## 3. Proposed targets

| Contest | Proposed target | Basis |
|---|---|---|
| Everyday speed, engine | In the same session on the same Mac, our median is **within 3% of system WebKit** on Speedometer 3.1, JetStream 3 and MotionMark. This proves that our own code costs almost nothing. **We do not promise to beat Chrome on Speedometer** | The 3% is my proposal. The test needs a spread below 3% to be able to show it |
| Everyday speed, real pages | On a fixed list of ad-funded sites, no more requests and data than Brave, and fewer than Chrome, with every page still working | Section 6 |
| Privacy | Pass at least **122** desktop checks on PrivacyTests.org with default settings, one more than Brave. This is the "beat Brave's 72%" target in the project plan: 121 of 168 is 72% | Sourced, 9 November 2026 |
| Automation | The separate tool finishes **above the newest Blood Browser in the same session**. Do not use "95.15" as the target | Section 7 |

### Can a WebKit browser reach 122?

Calculated from the site's table. Safari passes 61.

| Step | Checks gained at most | Running total |
|---|---:|---:|
| Clean tracking parameters from links | 23 | 84 |
| Block the listed trackers | 19 | 103 |
| Encrypted DNS in all tested setups | 8 | 111 |
| Send the Global Privacy Control signal | 2 | 113 |
| Match Brave on the settings fingerprinting checks | 5 | 118 |
| Close the remaining HTTPS and storage-separation gaps | 3 | 121 |

That only equals Brave. To pass it, we need more fingerprinting checks, or we must clear site data on exit. Clearing is worth up to 23 more checks, but signs people out of every site. **That is a product decision for the user.**

**The version 1.0 target of 90% looks very hard.** It means 152 of 168 checks. Everything above, plus clearing data on exit, gives 144. The rest would have to come from fingerprinting checks, and the engine lead found that Apple offers no public settings for canvas, audio or fonts.

**A conflict to settle.** The privacy lead advises looking like Safari, so that our users blend in with a large group. Passing more fingerprinting checks can mean reporting unusual values, which makes a small browser stand out. If the two disagree, real protection should win over the score.

## 4. Speed benchmarks

### What each one measures

| Benchmark | Measures | Run by | Can a browser on an existing engine change it? |
|---|---|---|---|
| [Speedometer 3.1](https://browserbench.org/Speedometer3.1/about.html) | Simulated clicks and edits in web apps, editors, charts and news pages | The main engine projects together | Barely. It can only lose points by adding overhead |
| [JetStream 3.0](https://browserbench.org/announcements/jetstream3) | JavaScript and WebAssembly. Released March 2026 | Same open governance | Barely |
| [MotionMark 1.3.3](https://browserbench.org/MotionMark/) | How complex a scene can be drawn at the target frame rate | WebKit project repository | Barely |
| Page load on real sites | Time, data and requests | No standard body found. Each tester picks sites | **Yes**, through blocking |
| Startup | Process start to first page | No standard test found | **Yes** |
| Memory with many tabs | Memory at a fixed point | No standard test found | **Yes**, through tab suspension and blocking |
| Energy | Power used for a fixed task | No standard test found | **Yes**, through blocking and less background work |

### Published scores

**Mozilla's Mac lab** is the best source I found, because it runs the same suites on several browsers all the time. These are medians of the last 14 days, up to 28 December 2026. Sourced: [Mozilla performance data](https://treeherder.mozilla.org/), recalculated by `bench/sources/fetch.mjs`.

| Browser | Speedometer 3 | JetStream 3 | MotionMark 1.3 | MotionMark HTML tests |
|---|---:|---:|---:|---:|
| Chrome | **61.2** | 437.6 | 10,849 | 1,391 |
| Safari | 57.3 | **456.7** | **11,793** | **2,840** |
| Firefox | 55.3 | 306.2 | 3,029 | 2,436 |
| Chromium test build | 62.9 | 507.3 | 10,963 | 1,354 |
| Safari Technology Preview | 59.0 | 531.0 | not found | not found |
| Brave, Edge | not found | not found | not found | not found |

All the gaps between Chrome and Safari are larger than the spread of either browser, so they pass our own rule for a win. Caution: Safari ran on macOS 27 and the others on macOS 15, and I could not confirm that the hardware is identical.

Other published scores:

| Claim | Who says so | Caution |
|---|---|---|
| Chrome: Speedometer 61, JetStream 3 469, on an M5 MacBook Pro, macOS 26.0.1 | [Google, 4 June 2026](https://blog.google/chromium/a-double-victory-for-web-speed-chrome-breaks-records-again-on-speedometer-31-and-jetstream-3/) | Tested by the maker |
| Servo: Speedometer 3.1 rose from 7.66 (version 0.6.0) to 11.84 (0.9.0) | [Servo, 11 December 2026](https://servo.org/blog/2026/12/11/servo-0.9.0-release/) | Tested by the maker on an unnamed laptop |
| Brave, Chrome and Edge cannot be told apart on JetStream 2.2 and are close on Speedometer 3.1. Brave is somewhat lower on MotionMark | [Brave, 2 September 2026](https://brave.com/blog/brave-outperforms-other-browsers/) | Tested by the maker. The scores are shown only as a chart |

### Real pages, memory and energy

Brave tested 50 popular sites, 10 times each, in random order, on an M2 Mac mini. These are averages per page load. Sourced: [Brave](https://brave.com/blog/brave-outperforms-other-browsers/). Brave is the maker, and Safari was not included.

| Browser | Full load | Main content visible | Energy | Memory | Data received |
|---|---:|---:|---:|---:|---:|
| Brave | 4.4 s | 2.4 s | 31.1 mWh | 1,200 MB | 4.4 MB |
| Chrome | 5.1 s | 2.4 s | 32.5 mWh | 1,750 MB | 4.8 MB |
| Firefox | 5.3 s | 2.5 s | 36.1 mWh | 1,650 MB | 6.3 MB |
| Edge | 6.0 s | 2.5 s | 35.3 mWh | 1,620 MB | 6.8 MB |

The main content appeared at the same time in Brave and Chrome. **Blocking made pages finish sooner, not appear sooner.** We should not claim more than that.

**Energy, Safari against Chrome:** no solid evidence found. One [tester's 2024 result](https://birchtree.me/blog/everyone-says-chrome-devastates-mac-battery-life-but-does-it-i-tested-for-36-hours-to-find-out/) put them almost level, but I saw it only in a search summary.

## 5. Privacy and compatibility

### PrivacyTests.org

Automated, open-source checks of each browser with default settings. The author has worked for Tor, Mozilla and Brave, and [says the project is independent](https://privacytests.org/about). Sourced: [results of 9 November 2026](https://privacytests.org/). The site gives no total score, so these totals are my count, repeated by `bench/sources/fetch.mjs`.

| Browser | Passed | Failed | Fingerprinting checks passed, of 24 |
|---|---:|---:|---:|
| Mullvad Browser | 152 | 6 | 21 |
| LibreWolf | 146 | 16 | 20 |
| Tor Browser | 126 | 29 | 21 |
| **Brave** | **121** | 47 | 14 |
| DuckDuckGo | 79 | 79 | 8 |
| Firefox | 71 | 97 | 16 |
| Vivaldi | 66 | 102 | 3 |
| **Safari** | **61** | 97 | 9 |
| Ungoogled Chromium | 47 | 118 | 2 |
| Edge | 43 | 125 | 2 |
| **Chrome** | **30** | 138 | 2 |
| Opera | 26 | 142 | 3 |

- The checks are not equally important. For example, 23 of them are single link parameters. A total is a rough guide, not a measure of safety.
- A [news report of 12 November](https://piunikaweb.com/2026/11/12/browser-fingerprinting-protection-tests-privacytests/) gives slightly different fingerprinting counts: LibreWolf 21, Firefox 14, Brave 13, Safari 11. I used the live table.
- The site owner decides which browsers are listed. We can run the open-source tests ourselves, but they need work to drive a new browser.

### Other privacy tests

| Test | What it checks | Who leads | Use for us |
|---|---|---|---|
| [EFF Cover Your Tracks](https://coveryourtracks.eff.org/about) | Whether simulated trackers load, and how unusual the browser looks among recent visitors | I found no official ranking | Check each release. Do not advertise the result: "randomized" can sound better than it is |
| [Mozilla fingerprinting study](https://blog.mozilla.org/security/2026/11/10/open-research-stronger-privacy-making-firefox-users-harder-to-fingerprint/) | How recognizable real users are, from about 25 million Firefox users | It measures Firefox only | The strongest method I found |

I found no independent 2026 study that ranks Chrome, Safari, Brave and Firefox together on fingerprinting.

### Compatibility

| Browser | Web Platform Tests, average per file | All sub-tests passed | Interop 2026, released versions |
|---|---:|---:|---:|
| Chrome 159 | 91.7% | 97.2% | 98.9 |
| Edge 159 | 91.5% | 97.1% | 99.0 |
| Firefox 162 | 86.6% | 95.4% | 100.0 |
| Ladybird | 85.3% | 97.0% | not included |
| **Safari 27.3** | **84.9%** | 94.8% | 99.6 |
| **Servo 0.9** | **74.2%** | 90.9% | not included |

Sourced: [wpt.fyi](https://wpt.fyi/) runs of 18 to 29 December 2026, over the 129,028 test files that all six ran, and [Interop data](https://github.com/web-platform-tests/results-analysis) of 17 December 2026. Our script recalculates both. The Interop figure is my plain average of its 20 areas and may differ slightly from the official page.

Interop no longer separates browsers: all score 98.9 or more. Neither test proves that everyday sites work, so we also need our own list of real sites.

## 6. Measured on this Mac

**All of this is provisional.** The Mac was being used, so other programs took 1 to 4 processor cores in most runs, and Chrome and Brave ran without a visible window. The proof rules allow neither.

**Setup:** MacBook Air with Apple M5, 10 cores, 24 GB, no fan, macOS 27.3. Chrome 159.0.8154.113, Brave 159.1.101.68, and the WebKit of Safari 27.3. New temporary profiles. The user's own browsers stayed open and untouched.

**"System WebKit" is not Safari.** Automating Safari needs a Safari setting changed, so **Safari itself was not measured**. I wrote a small app that opens pages in the WebKit built into macOS, the engine that Safari uses. It has no address bar, tab strip or blocking, so its startup and memory show the least that a WebKit browser can use.

### On mains power

28 December 2026, 20:31 to 21:40, random order. Middle value, with lowest and highest in brackets. "Compared" uses our rule: a win only if the gap is larger than the wider spread.

| Test | Chrome | Brave | System WebKit | Runs each | Compared |
|---|---:|---:|---:|---:|---|
| Speedometer 3.1, higher is better | 63.1 (62.8 to 64.8) | 60.5 (57.7 to 61.9) | 55.7 (52.4 to 57.7) | 4 | Chrome beats WebKit. The other pairs tie |
| Start to first page, ms, lower is better | 443 (392 to 514) | 435 (402 to 675) | 257 (236 to 300) | 5 | WebKit beats Chrome. The other pairs tie |
| Memory with one tiny page, MiB, lower is better | 248 (245 to 249) | 172 (170 to 180) | 58 (57 to 63) | 5 | WebKit beats both. Brave beats Chrome |
| Memory with 10 simple tabs, MiB, lower is better | 783 (748 to 801) | 611 (608 to 613) | 628 (591 to 639) | 5 | WebKit and Brave tie. Both beat Chrome |

- **Speedometer had five runs each, and I left out one per browser.** Software builds were using 3.9 to 6.9 cores during those three runs. They scored 50.2 (Chrome), 50.9 (Brave) and 21.5 (WebKit), and stay in the raw file with the reason. I chose this cut after seeing the results, so it is weaker than the fixed rule we now use.
- **The display was off for part of the startup and memory sessions,** so macOS reported the WebKit window as hidden in 3 of 5 runs of each. The memory figures barely changed. The harness now refuses to run when the screen is locked.
- **An earlier memory session gave wrong WebKit figures.** The harness also counted WebKit processes belonging to other apps under test. I fixed that, repeated the whole session, and marked the old file.
- The engine lead's figure of 53.7 ± 13 for WebKit agrees with mine. The new spread is much narrower.

### On battery, earlier the same evening

Fewer other programs were busy, so the Speedometer scores are higher. The order was rotated, not random.

| Test | Chrome | Brave | System WebKit | Runs each |
|---|---:|---:|---:|---:|
| Speedometer 3.1 | 65.9 (65.8 to 66.3) | 62.4 (62.3 to 63.1) | 59.8 (58.5 to 60.8) | 3 |
| JetStream 3.0 | 464.6 | not measured | 481.5 | **1 only** |
| Start to first page, ms | 334 (314 to 645) | 369 (303 to 489) | 152 (147 to 342) | 5 |

**There is no usable JetStream baseline yet.** The single clean runs agree with Mozilla's lab on who leads, and show no more than that. A later Chrome run (431.8) overlapped with a build and a test suite. It is marked as disturbed and not used.

### Four real pages, Chrome against Brave

Three visits each on battery, with an empty cache. Request and data counts are more reliable than the load times.

| Page | Requests, Chrome to Brave | Data in kB, Chrome to Brave | Load time in ms, Chrome to Brave |
|---|---|---|---|
| Independent (news) | 247–257 to **72** | 4,333–4,677 to **1,614** | Chrome finished 1 of 3 loads within 12 s, in 6,038. Brave: 1,211 |
| Guardian (news) | 123 to 121 | 1,347 to 1,611 | 436 to 395 |
| CNN (news) | 181 to 189 | 19,693 to 19,268 | 1,299 to 1,296 |
| Wikipedia (no ads) | 53 to 53 | 539 to 540 | 159 to 220 |

Blocking helped a great deal on one site and hardly at all on two. I did not click any consent notices, and some sites may load ads only after consent. Four pages are too few for a public claim.

### Our own first build

The harness opened the current Queen Browser build by its path and completed quick checks of startup, Speedometer and memory, with no changes to the harness. Those checks are too short to give scores, so none are quoted.

**Not measured:** Safari itself, energy, a valid MotionMark score, JetStream in Brave, Firefox and Edge (neither is installed), and any result that meets the proof rules.

## 7. The automation leaderboard

Source: [browser-benchmark](https://github.com/Atharvsinh-codez/browser-benchmark), published 26 December 2026. It measures controlling a browser from a program, not browsing by a person.

### Does the scoring match the README?

**Yes.** I read the code and recalculated all 11 scores from the raw data without the author's scorer. Every score matched.

| Part | Points | Rule |
|---|---:|---|
| Six tasks | 60 | 10 points each, times the share of checks passed |
| Speed | 25 | Pages per second with four workers, divided by the fastest entrant's |
| Memory | 15 | The lowest entrant's memory, divided by yours |

The [51-browser follow-up](https://github.com/Atharvsinh-codez/browser-benchmark/tree/main/field) uses a different formula: 40 points for correct data, 20 for images, 20 for task time and 20 for throughput. Memory is not scored, and results are capped at 99.98. Its code matches its description. Blood Browser came first with 99.98, but timed out on a separate 3D graphics test. The two studies' scores cannot be compared.

### Weaknesses as a target

1. **40 of 100 points depend on who else is entered.** Remove Lightpanda, and Blood Browser goes from 95.15 to 100 with no change to itself. Remove Blood Browser, Lightpanda, Obscura and Plasmate, and Chromium goes to 99.73.
2. **The tasks are small and local.** There are no real sites, logins, bot checks or privacy tests. The click test calls `click()` from a script, not a real mouse click.
3. **Memory is one reading after one task, not the peak.**
4. **The controlling program affects results.** The same Chromium took 494 ms on the data-fetching task through one tool and 108 ms through another.
5. **One author, one machine, one day, and no license.** I found no stated link between the author and Blood Browser, and did not investigate further.

### What a separate tool needs to pass 95.15

Our Mac browser cannot take part, so this is for the separate Rust tool planned after the Mac release. All figures are calculated from the published results, on the author's machine: four AMD EPYC processors and about 16 GB of memory.

**All 60 correctness points are needed first.** Then:

| Memory of the tool | Pages per second to finish above Blood Browser |
|---:|---:|
| 30 MiB | more than 81 |
| 50 MiB | more than 112 |
| **66.4 MiB, the same as Blood Browser** | **more than 137** |
| 80 MiB | more than 155 |
| 98 MiB | more than 170, faster than every current entrant |
| 150 MiB | more than 206 |
| 350 MiB | more than 267 |

- **A sensible design target is 60 MiB or less and at least 170 pages per second.** That would beat Blood Browser's published result on both parts, and equal the fastest entrant, Lightpanda.
- Finishing first and scoring over 95.15 are different things. Above about 98 MiB, a score over 95.15 is impossible, although a very fast tool could still rank first. A very light tool could rank first with less than 95.15, because it would lower Blood Browser's score too.
- Blood Browser went from version 0.1.1 to 0.1.12 since that test, so the target moves.

### Our run in the VM

Measured here on 28 December 2026: three passes in the isolated Linux VM, with the Mac on battery, so provisional.

| Engine | Score, middle of three passes | Checks, of 60 | Pages per second | Memory, MiB |
|---|---:|---:|---:|---:|
| Blood Browser 0.1.1 | **100.00** (95.52 to 100) | 60 | **425** (322 to 429) | **64.5** |
| Obscura 0.2.9 | 88.74 | 60 | 266 | 75.4 |
| Lightpanda 1.0.11 | 78.27 | 40 | 399 | 67.3 |
| Servo 0.9.0 | 70.82 | 60 | 149 | 477.6 |
| WebKit 27.2, Linux build | 70.22 | 60 | 135 | 446.9 |
| Firefox | 67.65 | 60 | 97 | 521.2 |

**Published, not measured by us:** Chromium 73.0, Puppeteer 71.7, agent-browser 71.6, Brave 68.1, Plasmate 48.1.

- **Our scores and the published ones cannot be compared.** Our VM is arm64 with 8 GB of memory, and fewer entrants took part.
- In this VM, a tool as light as Blood Browser would need more than 425 pages per second. Servo would need 884 at its current memory, about six times what it reached.
- I had run Chromium and Brave in the VM before the "No Chromium" rule reached it. They are now removed, along with their results. No other score changes, because neither was the fastest or the lightest.
- **Speedometer 3.1 in the same VM:** Servo 12.3 (12.0 to 14.7), WebKit 32.4 (32.3 to 33.8), three runs each.

### Do independent tests agree?

They agree on low memory. They agree much less on speed once real websites are involved.

| Test | Result | Agrees? |
|---|---|---|
| [Jacar](https://jacar.es/en/lightpanda-vs-obscura-headless-browser-benchmark/), tested 28 September 2026, 50 local pages, 8 sessions | Lightpanda 276 pages per second, Obscura 196, Chrome 49.6. Memory 160, 132 and 1,038 MiB. **Chrome passed 17 of 17 function tests, the other two 10 each** | On speed and memory, yes. On correctness, no |
| Jacar, five real pages | Obscura was slowest on all five. Lightpanda matched or beat Chrome on four | Not for Obscura |
| [GoLogin](https://gologin.com/blog/lightpanda-review/), 30 public pages one at a time | Lightpanda 43 s, light Chromium 59 s, Chrome 76 s. Memory 159, 511 and 1,259 MB | Partly |
| [GoLogin](https://gologin.com/blog/obscura-review/), 30 pages, another test | Obscura 90 s, or 52 s without drawing. Light Chromium 41 s, Lightpanda 36 s | Not for Obscura |
| [Bright Data](https://brightdata.com/blog/comparison/lightpanda-vs-playwright-and-headless-chrome), 16 public pages | Neither Lightpanda nor Chromium was consistently faster. Memory 286 against 559 MB | Memory only |
| [Lightpanda](https://lightpanda.io/blog/posts/from-local-to-real-world-benchmarks), the maker, 933 demo pages | 4.81 s and 123 MB, against 46.70 s and 2.0 GB for Chrome | Yes, on its own demo site |

GoLogin and Bright Data sell browser services. I found no independent test of Blood Browser. Its [own page](https://github.com/context-dot-dev/blood-browser) says that its lead shrinks on heavy sites and that Chrome wins some. I could not find the "Gainflow" test in four searches.

### Can it run on macOS?

**The published benchmark cannot.** It reads memory from Linux system files and needs a Linux virtual display.

**A Mac version of the same idea is possible, as a separate contest.** The six tasks are ordinary browser work: read a page, extract data, fetch, click, take a picture and draw 24 changes. WebKit's Linux build passed all of them. Blood Browser, Lightpanda and Obscura all publish builds for Apple Silicon Macs ([Blood](https://www.npmjs.com/package/@context-dot-dev/blood-browser), [Lightpanda](https://www.npmjs.com/package/@lightpanda/browser), [Obscura](https://github.com/h4ckf0r0day/obscura/releases)). We would need to:

1. Write our own tasks, because that repository has no license.
2. Measure memory the way Activity Monitor does, for every process of each browser.
3. Give our app a way to be controlled in the background.
4. Decide whether to allow third-party browsers on this Mac. So far they run only in the VM.

**Expect to lose it.** WebKit needed about seven times Blood Browser's memory in the VM. It would still be useful for tracking our background agent mode from version to version.

## 8. How we will prove it

The tools are in `bench/`, with instructions in `bench/README.md`. One command does the full run:

```sh
bench/final.sh                                       # Chrome, Brave and system WebKit
bench/final.sh queen="/path/to/Queen Browser.app"    # the same, plus our app
```

It follows the proof rules in the project plan. A result file says `FINAL` only when every browser has at least five valid runs. **A win is counted only when the gap between the medians is larger than the wider spread.**

### How long the full run takes

Calculated from tonight's run lengths, for four browsers and five runs each:

| Test | Time |
|---|---:|
| Speedometer | 23 min |
| Startup | 5 min |
| Memory | 19 min |
| JetStream | 39 min |
| MotionMark | 2 h 9 min |
| **Total** | **about 3 h 35 min** |

Invalid runs are repeated, for up to three extra rounds per test. At worst that makes about 5 h 45 min, plus time spent waiting for the Mac to become quiet. It fits in one night.

**To split it, split by test and never by browser.** Scores are only compared within one test, so each test can be its own session as long as all four browsers are in it. Part 1 is everything except MotionMark (about 1 h 25 min). Part 2 is MotionMark (about 2 h 10 min). `final.sh` shows both commands. Use the same copy of our app for both parts.

### What a critic would attack

| Objection | Status |
|---|---|
| "The order favoured one browser, or the Mac got hot." This MacBook Air has no fan | **Fixed.** New random order every round with a saved seed, a rest before each run, and a heat warning makes a run invalid |
| "The memory figure included other apps" | **Fixed.** macOS tells the harness which app each WebKit helper belongs to. System WebKit's spread fell from 84% to 8% |
| "Something else was running" | **Fixed.** The harness measures the CPU cores used by other programs during each run. More than one makes the run invalid. I tested the meter with a known load: it was right to within about 0.7 of a core |
| "The screen was off" | **Fixed.** Browsers stop drawing then, and Speedometer never finishes. `final.sh` keeps the display on, and the harness refuses to run when the screen is locked |
| "You picked the good runs" | **Fixed.** The validity rule was set before the runs and never looks at the score. Bad runs stay in the file with the reason |
| "Each browser was tested in a different way" | **Fixed.** Every browser opens the same local page, which starts the test and sends back the score. Nothing controls the browser during a run |
| "Windowless Chrome is not what people use" | **Ready, not yet run.** `final.sh` uses normal visible windows and rejects a run if the window gets covered |
| "You changed the benchmark" | **Disclosed.** Our server adds a small script at the end of the page to start the test and report the score. The suites are fixed at exact versions |
| "That is not Safari" | **Open.** It is the same engine in a bare window. Testing Safari itself needs the user's agreement |
| "The maker ran the test" | **Open.** Someone who did not write the code must repeat it |
| "One Mac is not enough" | **Open.** A second Mac model would help, ideally one with a fan |
| "The windows differ in size" | **Disclosed.** Each browser gets the same window, but its own bars leave a different height for the page: 707 to 819 pixels in our checks. The page size is saved with every run |
| "Four websites prove nothing" | **Open.** We need at least 20 sites, chosen before testing, for any page-loading claim |
| "Identical local tabs are not real browsing" | **Open.** Add a set of saved real pages for the memory test |

## 9. Status and what is left

| Phase 0 task | Status | Evidence |
|---|---|---|
| List the scores to beat and take baselines | **The written check is met. Final baselines are not done** | Every number here is marked measured, sourced or calculated. No local speed result is final yet |
| Work out what it takes to pass 95.15 | **Met** | Section 7. `node bench/sources/fetch.mjs leaderboard` recalculates it |

**Needed from the user:**

1. **A quiet Mac for one night**, at a time they choose. Keep it plugged in with the lid open and the screen unlocked, close other apps including Chrome and Brave, and stop all builds. Then run `bench/final.sh`. Test windows will cover the screen.
2. **Safari, if they agree:** turn on "Allow remote automation" in Safari's developer settings. We would then need to add Safari to the harness.
3. **Energy, if they agree:** one command with administrator access.

**Not tested in the tools:** `final.sh` as a whole, Brave's JetStream run in a visible window, and MotionMark in a visible window. The VM setup script has not been run from start to finish on a new VM.
