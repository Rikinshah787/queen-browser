# Automation leaderboard, run in an isolated Linux VM

Re-runs the third-party [browser-benchmark](https://github.com/Atharvsinh-codez/browser-benchmark) on arm64 so that we can compare engines, and later our own browser, on the same machine.

That repository has no license, so none of its code is stored here. `setup.sh` downloads it inside the VM at a fixed commit. Read it before running it, and run it only in a disposable VM: it starts several third-party browsers.

```sh
# from this folder, with a Lima VM named queen-bench (Ubuntu 24.04, arm64, 4 CPUs)
limactl shell --workdir / queen-bench bash -s < setup.sh
limactl shell --workdir / queen-bench bash -s < run.sh
limactl shell --workdir / queen-bench tar -C lb -cf - results | tar -xf -     # copies the raw data here
python3 score.py results/2026-12-28
```

Replace `lb` with the VM user's full home path (for example `/home/you.guest/lb`), and pass `score.py` the folder of one session. `results/2026-12-28` holds our first session.

`setup.sh` was assembled from the commands used for that session. It has been checked for syntax but not yet run from start to finish on a new VM.

`speedometer.mjs` runs Speedometer 3.1 in Servo, WebKit and Firefox. Copy it to `~/lb/repo` in the VM and run it there with `xvfb-run -a node speedometer.mjs ~/lb/Speedometer 3`, after cloning Speedometer's `release/3.1` branch to `~/lb/Speedometer`.

Scores depend on which browsers take part, so they cannot be compared with the published 95.15. Compare rows from one session only. Differences from the published setup: arm64 instead of x86-64, about 8 GB of RAM instead of 16, and only six of the eleven entrants.

## No Chromium

The project's rule is no Chromium, so `setup.sh` leaves out Chromium, Brave, Puppeteer and agent-browser, and Plasmate because the benchmark drives it through Puppeteer. Use the published figures for those five and label them "published, not measured by us". Our first session on 2026-12-28 was run before this rule and included Chromium and Brave; their rows have been removed from `results`. This does not change any other score, because neither was the fastest or the lightest entrant.
