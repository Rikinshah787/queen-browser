# 05 Bets 1 and 2: do they work?

Owner: privacy lead. Date: 2026-12-28. Research only, no product code. Tested on this Mac (macOS 27.3, system WebKit).

## Verdicts

| Bet | "Drop it if" in the project plan | What I measured | Verdict |
|---|---|---|---|
| **1. Win on real pages** | Data falls by less than 20% on the middle page | Data fell by **1.6%** on the middle page | **Drop** |
| **2. Two-layer shield** | It must decrypt pages, or it slows pages by more than 5% | It does not decrypt. Page slowdown is **not settled**: the rough local cost is small, but a timed page test is still needed | **Change** |

Bet 1 fails its own test by a wide margin. Blocking still did something useful: pages contacted about half as many hosts in total. That is a privacy result, not a data result.

Bet 2 works as a guard on outgoing connections. It does not work as first described, because the two layers hide things from each other.

---

## Bet 1: win on real pages

### Method

- The engine lead's 20 sites, logged out, in a fresh temporary session each time.
- (a) no blocking, (b) EasyList plus EasyPrivacy as one WebKit block list. Lists dated 29 December 2026 (UTC).
- Five rounds, one site at a time, with the order swapped each round: 200 loads.
- Each load was measured for a fixed 20 seconds, so faster pages got no advantage. First screen only, no scrolling or clicking.
- All traffic went through my own local proxy, which counted encrypted bytes, connections and host names. It did not decrypt.
- I compared screenshots from round 1 for all sites and from round 5 for six sites, then deleted them.
- "Site names" means the main part of a host name, such as `example.com`. One company can own several.
- No timing is reported.

### Rules that WebKit could not take

| | Count |
|---|---|
| Rules in both lists | 143,868 |
| Converted | 143,179 |
| **Not converted** | **689 (0.5%)** |
| WebKit rules produced | 143,325 (limit: 150,000) |

The largest groups lost were special hiding rules (293), hiding exceptions (167), script injections (46), advanced hiding (40) and "swap for a harmless copy" (39). Both lists fit into **one** WebKit list. That matters, because an exception in one list then also applies to the other. Only 4.5% of the space is left, so a third large list will not fit.

### Results

Median of valid loads, with lowest and highest in brackets. MB includes data sent and received.

| Site | Valid pairs | MB, no blocking | MB, blocking | Data saved | Connections | Hosts | Site names | Data from listed tracker hosts |
|---|---|---|---|---|---|---|---|---|
| youtube | 5 | 12.61 (4.96 to 12.79) | 12.18 (11.66 to 13.21) | 3% | 17 → 23 | 13 → 13 | 8 → 7 | 0.1% |
| wikipedia | 5 | 0.82 (0.82 to 0.82) | 0.75 (0.75 to 0.81) | 8% | 6 → 5 | 5 → 5 | 2 → 2 | 0.0% |
| amazon | 5 | 13.18 (11.63 to 13.94) | 14.24 (13.33 to 15.77) | **-8%** | 17 → 13 | 8 → 5 | 5 → 4 | 0.2% |
| reddit | 5 | 6.02 (4.00 to 11.76) | 3.63 (3.60 to 3.77) | **40%** | 24 → 15 | 20 → 12 | 9 → 7 | 3.9% |
| github | 5 | 2.01 (2.01 to 2.06) | 1.98 (1.98 to 1.98) | 1% | 6 → 5 | 4 → 3 | 3 → 3 | 1.4% |
| x | 5 | 2.43 (2.42 to 2.74) | 2.44 (2.41 to 2.72) | 0% | 13 → 11 | 9 → 7 | 5 → 4 | 0.0% |
| facebook | 5 | 9.53 (9.52 to 9.54) | 9.52 (9.51 to 9.52) | 0% | 6 → 4 | 4 → 3 | 3 → 3 | 0.0% |
| instagram | 5 | 2.84 (2.80 to 2.84) | 2.83 (2.82 to 2.83) | 0% | 5 → 5 | 3 → 3 | 3 → 3 | 0.0% |
| linkedin | 5 | 3.41 (2.38 to 3.45) | 3.33 (1.98 to 3.37) | 2% | 13 → 8 | 11 → 6 | 6 → 4 | 0.6% |
| bing | 5 | 1.69 (1.65 to 1.74) | 1.68 (1.64 to 1.71) | 0% | 5 → 5 | 4 → 4 | 1 → 1 | 0.0% |
| duckduckgo | 5 | 2.08 (2.06 to 2.09) | 2.04 (2.03 to 2.05) | 2% | 5 → 4 | 4 → 3 | 1 → 1 | 0.0% |
| bbc | 5 | 2.97 (2.96 to 3.02) | 2.89 (2.88 to 2.94) | 2% | 24 → 15 | 20 → 11 | 10 → 5 | 2.4% |
| apple | 5 | 8.64 (8.64 to 8.64) | 8.63 (8.63 to 8.63) | 0% | 2 → 1 | 2 → 1 | 1 → 1 | 0.0% |
| netflix | 5 | 5.25 (5.24 to 5.30) | 4.30 (4.26 to 4.34) | 18% | 53 → 27 | 28 → 10 | 20 → 7 | 11.0% |
| stackoverflow | 5 | 5.56 (5.26 to 5.63) | 2.02 (2.01 to 2.07) | **64%** | 73 → 10 | 64 → 9 | 41 → 9 | 30.3% |
| mdn | 5 | 0.64 (0.59 to 0.64) | 0.45 (0.45 to 0.45) | **29%** | 3 → 3 | 2 → 2 | 1 → 1 | 0.0% |
| hackernews | 5 | 0.02 (0.02 to 0.02) | 0.02 (0.02 to 0.02) | 0% | 1 → 1 | 1 → 1 | 1 → 1 | 0.0% |
| googlemaps | 5 | 6.94 (6.94 to 6.97) | 6.90 (6.90 to 7.13) | 1% | 12 → 9 | 9 → 7 | 3 → 2 | 0.2% |
| *nytimes* | *2* | *135.92 (130.92 to 140.92)* | *98.28 (84.13 to 112.42)* | *28%* | *83 → 19* | *65 → 15* | *30 → 5* | *2.1%* |
| *google* | *1* | *4.04* | *3.78* | *7%* | *24 → 14* | *19 → 11* | *10 → 5* | *1.5%* |

*Sites in italics had too few valid loads and are left out of the main result.*

| Summary across sites | 18 sites with 5 valid pairs | All 20 sites |
|---|---|---|
| **Data saved on the middle site** | **1.6%** | 2.2% |
| Middle half of sites | 0.2% to 10.5% | 0.2% to 15.5% |
| Fewer connections, middle site | 22% | 24% |
| Fewer hosts, middle site | 25% | 25% |
| Total of the hosts column | 211 → 105 | 295 → 131 |
| Total of the site names column | 123 → 65 | 162 → 75 |
| Sites saving 20% or more | 3 | 4 |

The answer is the same with either set of sites.

### Why it failed

On most of these pages, the weight is the site's own pictures, scripts and video. Listed tracker hosts carried **0.1%** of the data on the middle site. Blocking cannot save what is not there.

Amazon used more data with blocking. Its page content changed between visits, so this may be chance and not an effect of blocking.

This fits Brave's own published test: 4.4 MB against Chrome's 4.8 MB, about 8% less. See `02-benchmarks.md`.

### Failures and limits

- **New York Times:** refused 6 of 10 loads with a human check (403). It opened normally in rounds 4 and 5. I did not work around it.
- **Google Search:** refused 8 of 10 loads (429), from round 2 on.
- **I meant to stop loading both sites after the refusals, but I acted too late and all planned loads ran.** No extra loads were made.
- **Broken pages:** I saw none on the first screen. Removed adverts, donation banners and pop-ups were the only differences. I did not test buttons, video or signing in.
- One load (github, round 2) overlapped with a team benchmark. It does not change that site's figure.
- Logged-out pages from one US connection. BBC stayed behind its terms notice. Pages may carry more adverts elsewhere or after consent.

### What to do instead

Do not claim that we save data. The honest, measured claim is about **who gets contacted**.

A possible new bet: *"Fewer strangers per page."* On the 10 sites that contacted five or more site names, the total fell from 144 to 57. I found this by looking at the results afterwards, so it is **an idea, not proof**. It needs its own "drop it if" line first, then a test on **different** sites.

---

## Bet 2: two-layer shield

### Method

A small Rust proxy, listening only on 127.0.0.1. It reads the host name that WebKit asks for, checks it against a list, looks up aliases (CNAMEs), and passes encrypted data through untouched. My own test server used made-up `.test` names, its own small DNS server and a self-signed certificate that only my test program accepted. Nothing was installed and no system setting was changed.

### 1. Is the count exact?

The page asked for 50 trackers on 50 hosts, 50 allowed items, and one disguised tracker 5 times.

| How the proxy refuses | Refusals counted, 50 trackers | Disguised tracker, 5 requests |
|---|---|---|
| Normal "403 Forbidden" | **200** | **20** |
| Close the connection | 100 | 10 |
| Accept, then send a TLS "access denied" message | **50** | **5** |

WebKit silently tries each refused connection **four times** in all, so a simple counter would show four times the real number. The third method stops this.

- **No tracker request reached the server over HTTPS** in any blocking test, and all 50 allowed items did.
- **Exact per host:** right in all three repeats (51, 1 and 12 different hosts).
- **Not exact per request:** 50 requests to one host appeared as 21 to 23 connections, because WebKit combines them.

So we can honestly say "14 tracker hosts blocked", not "50 requests blocked".

### 2. The two layers hide things from each other

When WebKit's list blocks something, the proxy never sees it. With both layers on, the proxy counted **0** of the 50 trackers.

There is a second source. WebKit has an **internal** callback that names each blocked address. It is not in Apple's public headers.

- It reported 50 of 50 pictures correctly, with full addresses, including 50 on the same host.
- It **missed 3 of 11 kinds**: video, WebSocket and service worker. They were blocked but not reported.
- Apple could change or remove it at any time.

### 3. What can go around the proxy?

| Traffic | Result |
|---|---|
| Pictures, scripts, frames, video, WebSockets, workers, **service workers**, beacons, preconnect | All went through the proxy |
| Name lookups | None by WebKit's network process in my tests, including `dns-prefetch`, except for WebRTC |
| **WebRTC** | **Goes around it.** Test messages reached my server directly, and its server name was looked up by the system |
| **Addresses on this Mac** (`127.0.0.1` and its own network address) | **Go around it** |
| HTTP/3 (QUIC) | **Corrected by `06-privacy-receipt.md`:** WebKit does use HTTP/3 when there is no proxy, and did not on the same test site with the proxy on. The tool used here (`lsof`) was not checked for HTTP/3, so its "no UDP connection on 19 of 20 real sites" is not proof |
| LinkedIn's logged-out page | Opened UDP sockets, with and without blocking. **Corrected by `06-privacy-receipt.md`:** the cause is WebRTC |
| Proxy switched off | WebKit showed an error and did **not** connect directly. This is the safe behaviour |
| Apple's own services, such as the Safe Browsing service | **Not settled.** It runs as a separate shared process, and I could not link its traffic to our pages without administrator rights. **Update:** partly settled in section 4 of `06-privacy-receipt.md` |

Removing WebRTC with a page script stopped that leak: 0 messages and 0 UDP sockets. It would also break video calls, so it needs a per-site choice.

### 4. Can another program misuse it?

Yes, if it has no password. With a random password for each launch:

| Attempt | Result |
|---|---|
| No password | Refused (407) |
| Wrong password | Refused (407) |
| Right password | Works |

WebKit accepts the password through Apple's public proxy setting. In the product, keep it in memory only, never in a file, log, command line or environment variable. The proxy must also refuse names that point to private addresses. I tested that with one such name, and nothing reached the server.

A useful extra: a different user name for each session lets the proxy tell **sessions** apart.

### 5. Does it change what sites can detect?

- The opening TLS message was the same with and without the proxy: ciphers, extensions, groups, signatures and protocols.
- Request headers were the same. No proxy header was added.
- The IP address stays the same. This does **not** hide the user.
- A site could notice that we never use HTTP/3, or that WebRTC is missing. I did not test how easily.

### 6. What it can never see without decrypting

- The full address, only the host name. **70% of the blocks** that WebKit reported on the real sites could not have been made from the name alone.
- Which page or tab asked, unless each has its own session.
- What was sent. It cannot tell a picture from tracking data on the same host.
- Tracking done by the site itself, for example on `facebook.com`.

### 7. Disguised trackers

It caught the disguised tracker on my test domain every time. On the real sites I looked up all 117 hosts still contacted with blocking on, and **0** had an alias on our lists. The feature works, but these 20 sites did not need it. An alias check also misses trackers that use a plain address record.

### 8. Overhead: provisional

Rough, on a busy Mac, within this Mac only, using `curl`:

- About **0.3 to 0.4 ms** extra for each new connection.
- No measurable loss on a 200 MB download.

This suggests far less than 5%, but **it does not prove it**. It leaves out losing HTTP/3, and WebKit's extra password step for many connections. The benchmark lead should time real pages before we call the 5% test passed.

### What to build differently

1. **Split the work instead of doubling it.** Of the 143,868 rules, 96,451 need only a host name. Put those in the Rust proxy, where we get exact host counts. Leave the other 47,417 to WebKit. This also frees about two thirds of WebKit's limited rule space. **Not tested yet.** Risk: the lists contain 1,620 exceptions, and the proxy must respect them or it will block too much.
2. **Refuse with the TLS message**, not with "403".
3. **Show hosts, not requests:** "9 tracker hosts blocked".
4. **Turn WebRTC off by default**, and ask per site.
5. **Use the internal callback only as an extra**, with an "at least" label. Never depend on it.
6. **Use the proxy's list of contacted hosts for bet 3.** It is an exact record of web destinations, apart from the WebRTC and local gaps above. Apple's own traffic is the open question for that bet.

---

## Correction to the earlier privacy report

`04-privacy.md` said I had not seen the `Sec-GPC` header. Over HTTPS it **is** sent, on the page, a frame, a picture and a script request. I have corrected that report.

## Raw data and scripts

These files are not published yet, because some logged addresses can show where the tester was. Until a cleaned copy is here, treat the numbers in this report as unproven.

| Item | Where |
|---|---|
| Traffic log for bet 1 | `data/b1.jsonl`, and one file for each load in `data/b1/` |
| Bet 1 results as data | `data/b1-final.json` |
| Traffic logs for bet 2 | `data/b2.jsonl`, `data/b2open.jsonl` |
| Proxy | `shield/src/main.rs` |
| WebKit test program | `harness/h.swift` |
| Test server | `testsrv/srv.mjs` (needs a new test key; I deleted mine) |
| Run and analysis scripts | `bet1.sh`, `final.py`, `why.py`, `sum.py` |
| Block lists used | `lists/` |

Screenshots and system logs were deleted, because some showed the network address or location.
