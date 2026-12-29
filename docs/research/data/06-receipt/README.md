# Data and scripts for `06-privacy-receipt.md`

Mac only. No administrator rights needed. The tools use private macOS functions, for testing only and never in the browser.

```sh
export WORK=/path/to/a/new/folder      # outside the repository: raw logs contain network details
export HOSTS=/path/to/blocked-hosts    # one host name per line; leave empty to block nothing
./build.sh
./page.sh control https://example.com/ 8          # one load through the proxy
./pages.sh                                        # 5 sites, 3 loads each
python3 codes.py "$WORK/codes.json" stun.l.google.com stun1.l.google.com stun.cloudflare.com
python3 table.py "$WORK/raw" hosts.csv "$WORK/codes.json"
./idle.sh /path/to/queen-browser about:blank 600 blank
./webrtc/run.sh                                   # stays on this Mac
./cert/run.sh                                     # sends a few requests to example.com
```

| File | What it does |
|---|---|
| `hosts.csv` | **The results:** 15 loads, one row for each host |
| `watch.c`, `ours.c` | Lists TCP and UDP sockets of one app and its helpers. Cannot see HTTP/3 |
| `nettop_follow.py` | Follows the same programs with macOS's `nettop`. Sees HTTP/3, can miss short connections |
| `dnswatch.py`, `codes.py` | Name lookups made for one app, and the codes that macOS shows in place of names |
| `services.py`, `svcwatch.py` | Shared macOS services: byte counts and log message types only |
| `loader.swift` | Test page loader with the app's main WebKit settings |
| `proxy.patch` | Change to the bet 2 proxy: also records remote address and port |
| `webrtc/`, `cert/` | The WebRTC and certificate tests |

**Left out of `hosts.csv`:** addresses, times, process numbers and raw logs. No host name showed a location, so none was replaced.

**The block list is not included.** It has 96,438 names from EasyList and EasyPrivacy, which have their own licenses.
