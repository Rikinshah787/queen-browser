# 06 Bet 3: can a browser prove its privacy?

Owner: proof lead. Date: 2026-12-28. Research only, no product code. macOS 27.3, system WebKit.

Each statement is marked **[M]** measured here, **[S]** sourced, or **[I]** inferred.

## Verdict: change

**The bet as written fails its own first test. A narrower bet works.**

| Question | Answer |
|---|---|
| Does Apple's own traffic make an honest receipt impossible? (the "drop it if" line) | **No, for web traffic.** Apple's traffic comes from separate system programs, so we can name it and leave it out openly [M] |
| Can the receipt show "every place your data went"? | **No.** In control tests, a page led macOS to contact outside servers, and our layer saw none of it [M] |
| Did the outside view "match the receipt exactly"? (the first test) | **No, on 2 of 5 sites, in every load.** WebRTC went around the proxy on Stack Overflow and LinkedIn. All 140 connections in the proxy's record matched the outside view [M] |
| Is it new? | **Only in combination.** Local receipts for each site, signed AI receipts and outside monitors all exist already [S] |

**What to change**

1. Promise a record of **web traffic that passed through our layer**, not of everything.
2. Give one receipt for each **private session or agent task**, not for each page.
3. Always print a second list: "made by macOS, not visible to us".
4. Turn WebRTC off by default. If the user allows it, mark the receipt "incomplete".
5. Describe the check as "**compare it yourself, on your Mac, while it happens**". Nobody can check afterwards that a receipt was complete.

---

## Method

**App tested.** A copy of the bundled app, version 0.1.0, built 2026-12-28. SHA-256 of the program: `a02f9473ad180206907dde8d88976b6bde5aa53317edb44273cd299ac1356cf7`.

**The app has no proxy yet.** So the idle tests used the real app. The page tests used a small test program with the app's main WebKit settings (temporary session, same browser name, phishing warning at its default) plus the proxy prototype from bet 2. I changed a copy of that proxy to also record the remote address and port.

**Outside observers.** None needed administrator rights.

| Observer | What it sees | Tested on 10 very short connections |
|---|---|---|
| Event watcher (my test tool, private macOS interface, never for the product) | Ordinary TCP and UDP sockets. **Not HTTP/3 (QUIC)**, and not system services of other user accounts | Caught 10 of 10, twice |
| `nettop` (part of macOS) | All of the above, plus HTTP/3 and system services | Caught **1 of 10** at one look per second. In the page test I looked about 9 times a second |
| `lsof` (part of macOS) | Open sockets | Caught **1 of 10** |
| `log stream` (part of macOS) | Which program asked for a name lookup, and for which app. Names are hidden | Not tested this way |

**Keeping other traffic apart.** Other browsers and team tests ran on the same Mac. macOS records which app each WebKit helper belongs to, and I used that record to keep only the helpers of the app under test. Rows for other programs were dropped in memory and never saved. **Shared macOS services cannot be split this way.** Their traffic may come from any program, so I report it separately and never count it as ours.

**First attempt.** One earlier load per site used only the event watcher, which cannot see HTTP/3. It led to the same conclusions. The figures below come from 15 new loads with both tools. A control on `example.com` confirmed that `nettop` sees HTTP/3: it was used without the proxy, and not with it [M].

---

## 1. Which programs make connections for us?

| Program | Contacts the network? | Can it be tied to our app? |
|---|---|---|
| Our app | No connection seen [M] | Yes, by process number |
| WebKit networking helper | **Yes, all page traffic**, and WebRTC too [M] | **Yes** [M] |
| WebKit page and graphics helpers | None seen [M] | Yes [M] |
| AutoFill, audio and similar helpers | None seen [M] | Yes [M] |
| `mDNSResponder` (name lookups) | Yes, for the whole Mac [M] | **Each lookup, yes:** the log names both the helper and our app. **Its network traffic, no** [M] |
| Safe Browsing service (phishing check) | Yes, to Apple [M] | **No.** One shared copy was running, outside our app [M] |
| `trustd` (certificate checks) | Yes, including to a host named **in a site's certificate** [M] | **Not with these tools** [M] |
| `syspolicyd` (program checks), `apsd` (push), `nsurlsessiond` (background downloads) | Yes, to Apple [M] | **Not with these tools** [M] |

**Tying helpers to the app needs no private function.** This command is part of macOS and worked without administrator rights [M]:

```sh
launchctl print pid/<APP_PID>     # the "services" list gives the process number of each WebKit helper
```

It listed the same WebKit helpers as `owner.c`. macOS also names the helper "Queen Browser Networking" in its own list of running apps [M].

---

## 2. Idle test

The real app, temporary session, on `about:blank` and then on a local page with no outside links.

| | `about:blank` | Local page |
|---|---|---|
| Time watched, two runs | 22.8 minutes | 22.8 minutes |
| Of that, with a tool that sees HTTP/3 | 10.5 minutes | 10.5 minutes |
| Connections by our app and helpers | **0** | 3 in each run, all to the local page, all at the start. 878 bytes received and 1,391 sent in total each time |
| Name lookups for our app | **0** | **0** |

All measured [M]. **Our app was silent when idle.**

**Shared macOS services in the second run (21 minutes, whole Mac, not tied to us)** [M]:

| Service | Connections | To |
|---|---|---|
| `syspolicyd` (program checks) | 8 | Apple |
| `trustd` (certificate checks) | 11 | Other hosts |
| `mDNSResponder` (lookups) | 6 outside this network | 1 Apple, 5 other |
| `apsd` (push), `nsurlsessiond` (background downloads), Safe Browsing | 1 each | Apple |

At least some of the `trustd` and `syspolicyd` traffic came from my own tests: I ran the certificate test during this run, and built new test programs. This table shows the limit well: **without administrator rights, nobody can say which part was for our app.**

---

## 3. Page test

Three loads each, logged out, 25 seconds, first screen only, with 96,438 blocked host names in the proxy. No site refused. Every host is in [`hosts.csv`](data/06-receipt/hosts.csv).

| Site | Hosts contacted (receipt) | Connections in 3 loads: receipt / outside | Hosts blocked | Seen outside but **not** in the receipt |
|---|---|---|---|---|
| Wikipedia | 2 | 6 / 6 | 0 | Nothing |
| BBC | 9 | 36 / 36 | 9 | Nothing |
| The Guardian | 11 | 39 / 39 | 1 | Nothing |
| Stack Overflow | 9 | 30 / 30 | 3 | **WebRTC, all 3 loads:** 3 names looked up, 68 to 86 UDP sockets |
| LinkedIn | 7 or 8 | 29 / 29 | 2 or 3 | **WebRTC, all 3 loads:** 1 name looked up, 82 to 148 UDP sockets |
| **Total** | | **140 / 140** | | |

In all 15 loads, WebKit made **0** HTTP/3 connections, **0** direct TCP connections and **0** other lookups [M]. The proxy made no outgoing connection that it did not record [M]. `nettop` alone saw 139 of the 140.

### Every difference, explained

| Difference | Cause |
|---|---|
| **WebRTC lookups** | Both pages looked up Google's `stun.l.google.com`. Stack Overflow also looked up `stun1.l.google.com` and `stun.cloudflare.com` [M]. Such servers tell a page the user's internet address [I]. macOS counted **no bytes** on these sockets, so I can prove the lookups, but not that a message was sent [M] |
| **Sockets pointing at 8.8.8.8** | 0 bytes. My own WebRTC page produced the same pattern [M]. WebRTC probably opens them to learn which network is in use [I] |
| **Temporary names registered for the local network** | WebRTC again: 2 to 4 in each load of these two pages [M] |
| **Bytes** | The outside count was the same or slightly higher, by at most 0.22% per load [M]. Probably data still in transit when a connection closed [I] |
| **Failed hosts** | The Guardian asked for `phar.gu-web.net` in every load, and LinkedIn for `ponf.linkedin.com` in one. Both were looked up but not reached [M]. The receipt must list "looked up, not contacted" |
| **Blocked hosts** | Not looked up and not contacted: in every load, the number of names looked up by the proxy equals contacted plus failed hosts [M] |

### Reading hidden names

macOS hides names in its log but gives each one a code. The same name gave the same code each time I tried, over about 40 minutes. So a checker can look up a list of suspected names and compare codes. That is how I identified the servers above [M]. I did not test whether the codes stay the same after a restart.

### Three more limits of a receipt

- **It cannot say which page asked.** The proxy sees a host and a session, not a tab or page [M, bet 2].
- **It can miss a repeat visit.** Several requests in one page used **one** connection, so they made one entry [M]. A second page that reuses an open connection would add no entry [I].
- **It knows hosts, not content.** "Contacted `www.google.com`" does not say what was sent [M, bet 2].

---

## 4. What can the receipt never see?

### Gaps shown in control tests

**Phishing check.** I opened Google's public test page for phishing warnings through the proxy, once with each setting.

| Setting | Result [M] |
|---|---|
| On (the default, and what our app uses) | The shared service connected to an Apple address: about 3.6 KB sent, 6.8 KB received. **Not in the receipt** |
| Off (public setting `isFraudulentWebsiteWarningEnabled`) | No check in the log, and no new traffic |

On the five ordinary sites, the service logged **0** network requests in all 15 loads [M]. Apple says Safari "may send information calculated from the website address to Google Safe Browsing and Apple", and never the actual address [S: [Apple](https://www.apple.com/legal/privacy/data/en/safari/)].

**Certificate check: any site can cause this, and we cannot stop it.** A certificate can name a host where missing parts can be fetched. I made a throwaway certificate that names `example.com`, a harmless test domain, and served it from this Mac. Nothing was installed or trusted.

| Setup | Did `trustd` contact the host named in the certificate? [M] |
|---|---|
| WebKit, normal | **Yes, 4 of 4** (2 requests each) |
| WebKit, and our app does its own check with Apple's public setting `SecTrustSetNetworkFetchAllowed` off | **Yes, 4 of 4** (1 request each) |
| WebKit, and our app refuses at once | **Yes, 3 of 3** (1 request each) |
| Our own check, without WebKit, setting on | Yes, 3 of 3 |
| Our own check, without WebKit, setting off | **No, 0 of 3** |

So the setting works, but **WebKit checks the certificate before it asks us**. The answer is clear: this public setting does not close the gap. I found no other public one.

- **It is not in the receipt.** I also saw it through the proxy on a public test site with an incomplete certificate: `trustd` contacted the host that the certificate named, and the proxy did not see it [M, one run].
- **A hostile site could use it** to make the Mac contact a host that our receipt does not list [I]. The request is small, but the site chooses the name and path.
- macOS refuses to do this for addresses on the local network [M].
- On the five ordinary sites, `trustd` logged one request in 15 loads. I cannot say which program caused it [M].

### Can WebRTC be turned off safely?

I tried to get WebRTC back in 13 ways: the page itself, its older name, ten kinds of frame (including empty, sandboxed, `blob:`, `data:` and from another site) and a pop-up window. I also tried three kinds of worker. A local server counted what got out [M].

| Method | Ways that still worked | Cost |
|---|---|---|
| Nothing | 11 | |
| **Script that removes it**, in every frame | **0** | Video calls fail |
| Apple's Lockdown setting for one page (public) | **0** | Video calls fail, and service workers failed too. It also turns off other features and slows scripts [S: Apple's headers, in part] |

- **Added on 2026-12-29: the script alone is not enough.** WebKit runs no script in the first, empty document of a frame that has an address. With `f.src = '/x'` set before the frame is added, a page can take `RTCPeerConnection` from there at once, and packets get out [M]. My 13 ways did not include this: way 11 set the address later. The product now also turns off a private setting of WebKit, and tests this way too. See "Private parts of WebKit" in `docs/architecture.md`. A pop-up shares this setting with the page that opened it: when I gave a pop-up for `about:blank` its own settings object, WebKit crashed the whole browser [M].
- **Workers** never had WebRTC, even with no protection [M]. So the worker route does not exist today.
- **Not tested:** a pop-up that opens after a click (pop-ups without a click were blocked), and future WebKit versions. The test must run again after each macOS update.
- **What a user would lose:** calls in the browser. My test call worked normally and failed with an error under every method [M]. Services such as Google Meet, and some screen sharing and live video, need WebRTC [I]. A site can also notice that it is missing [I].
- **Recommendation:** use the script, with an "allow calls on this site" button. While it is on, the receipt says "incomplete".

### Every connection type

| Connection | Seen by us | Seen from outside | What we can do |
|---|---|---|---|
| Page traffic over HTTPS | **Yes**, by host | Yes | Record it |
| Lookups for that traffic | **Yes**, our proxy makes them | Yes | Record it |
| Blocked hosts | **Yes** | Nothing to see | Record it. If WebKit's own list blocks first, we see nothing [M, bet 2] |
| HTTP/3 (QUIC) | Not used with the proxy [M, 15 loads] | `nettop` only | Use the proxy. Our app uses HTTP/3 today, because it has none [M] |
| WebRTC: traffic, lookups, local names | **No** [M] | Yes | A page script stopped it in every case I tried [M]. If a user allows it, mark the receipt "incomplete" |
| Addresses on this Mac | **No** [M] | Yes | Block them for web pages, or list them as not covered |
| Phishing check | **No** [M] | Traffic yes, but not whose | Public off switch, or list it |
| Phishing list updates | **No** [I] | Same [I] | List it |
| Certificate checks | **No** [M] | Traffic yes, but not whose | **Cannot be stopped with the public setting I tested** [M]. List it |
| How a lookup leaves the Mac | **No** | Yes, mixed with other programs | Later: our own encrypted lookups |
| Program checks, push, background downloads | **No** | Traffic yes, but not whose | List them |
| iCloud Private Relay, AirPlay, passkeys, Look Up, Translate, protected video | Not tested | Not tested | List as "not tested" until each one is |
| What a server does with the data, including an AI provider's own web searches | **No** [I] | **No** [I] | Say so on the receipt |

---

## 5. What could an independent person run?

**First, the limit.** A receipt is our own statement. A signature could show that it was not changed later. It would **not** show that it was complete [I]. The check works only for someone watching the same Mac at the same time.

### Without administrator rights [M]

```sh
APP=$(pgrep -nx queen-browser)
launchctl print pid/$APP                          # find the helper process numbers
nettop -n -x -L 0 -s 1 -J bytes_in,bytes_out -p $APP -p <HELPER_PID>
/usr/bin/log stream --info --debug --process mDNSResponder --predicate 'eventMessage CONTAINS "client pid: <HELPER_PID> "'
```

- **Good for:** remote addresses, bytes, HTTP/3, WebRTC, and which app asked for a lookup.
- **Weak on:** short connections, host names, and shared macOS services.
- I ran these from an administrator account, without using administrator rights. I did not test a standard account.

### With administrator rights (not run)

```sh
sudo tcpdump -i pktap,all -n -k NP -w ~/queen-check.pcapng \
  -Q "pid = <APP_PID> or epid = <APP_PID> or proc = trustd or proc = mDNSResponder"
```

**What it would add:** every packet, so nothing short is missed, and whether macOS marks any `trustd` or lookup traffic as made *for our app* (`epid`, the "effective" process). If it does, more of section 4 can be tied to us. **Warning:** it also records traffic made for the user's other programs, so use a spare Mac.

A stronger check watches the traffic from a second machine, such as a router, while the Mac runs nothing else [I].

---

## 6. Has anyone done this already?

**Much of it, yes.** I found no browser that combines all the parts, but I ran only about ten searches. **Do not say "first".**

| Product | What it already does | What it lacks compared with our idea |
|---|---|---|
| [Site Receipt](https://addons.mozilla.org/en-US/firefox/addon/site-receipt/), Firefox add-on | "A private, local receipt for every website": request counts, trackers, cookies, a grade, export. **It uses our word** | Its page describes no list of hosts and no outside check. It listed no users or reviews |
| [Domain Dump](https://chromewebstore.google.com/detail/domain-dump/nifdcpncfhemedeabagcfoikhhkgndcn), Chrome add-on | Lists every host a tab contacts, with export. Open source | No outside check described. It separates tabs, which **our proxy cannot** |
| [Pipelock](https://github.com/luckyPipewrench/pipelock), for AI agents | **Closest to our agent idea.** A proxy that signs a receipt for its decisions, with an offline checker and a stated limit: nothing outside its boundary. Open source | It guards agents and is not an everyday browser. On signed agent receipts it is **ahead of us** |
| [BrowserOS neo](https://docs.browseros.com/neo/audit-and-replay) | Local record and replay of every AI step in the browser | Its page describes actions, not hosts contacted |
| [Apple App Privacy Report](https://support.apple.com/en-us/102188) | Hosts contacted by each app and website over 7 days, with [export](https://developer.apple.com/documentation/network/inspecting-app-activity-data). The system makes it, not the app, so it is **stronger evidence than ours** [I] | The network part is for iPhone and iPad only. It leaves out private browsing |
| [Little Snitch](https://help.obdev.at/littlesnitch6/lsm-overview) | Shows each program, its helpers, hosts, bytes and up to a year of history on a Mac | Not tied to a private session or AI task. A good **outside checker for us** [I] |
| [Lockdown](https://apps.apple.com/app/lockdown-privacy/id1469783711) | Open-source blocker that shows what it blocked | From search results only. I did not test it |
| [Orion](https://www.infoq.com/news/2025/12/orion-ai-proof-privacy-browser), WebKit browser for Mac | Claims no telemetry and invites people to check with network tools | I found no built-in record |
| [A 2026 proposal](https://dev.to/kleinner/your-browser-engine-doesnt-need-the-cloud-cryptographic-audit-ledgers-for-autonomous-browser-md8) | A signed log of browser agent actions | I did not check that it works |

I read product pages. I did not install or test any of these.

**How ours would differ:** an everyday Mac browser with a receipt for each session and agent task, a clear list of what it cannot see, and a script that compares the receipt with macOS's own tools. The new part would be **the repeatable comparison**, not the receipt.

---

## What we may and may not say

**The sentence to print on a receipt:**

> "This lists every web host that Queen Browser's network layer contacted or blocked in this session. It does not list connections that macOS makes itself, and some of those can be caused by a page: see 'Not visible to us' below."

**Print this list under it, every time:**

> **Not visible to us**
> - Apple's phishing check (on / off)
> - Certificate checks by macOS, which can contact a host that a site chooses
> - How name lookups travel after they leave the browser
> - Program checks, push messages and background downloads by macOS
> - Direct connections for calls, if you allowed them (this receipt is then **incomplete**)
> - Addresses on this Mac
> - What each host did with the data
> - Not tested yet: Private Relay, AirPlay, passkeys, Look Up, Translate, protected video

**For the website, once the first version passes its test:**

> "For each private session, Queen Browser lists every web host that its network layer contacted or blocked, says what it cannot see, and gives you a script to compare the list with what macOS itself reports."

Add "or AI task" only after the agent exists and passes the same test.

**We must not say:**

- "Every place your data went", "everything that left your Mac" or "nothing else was contacted"
- "Proves your privacy" or "anyone can verify it"
- "For each page", unless each page has its own session
- "Exactly what was sent": we see hosts and bytes, not content
- "The first browser to do this"
- "Apple is never contacted"
- "No hidden host can be contacted": certificate checks can do it

## Smallest first version

**One receipt for one private session**, later used for one agent task. Each has its own proxy password, so entries cannot mix.

1. All web traffic goes through the proxy. If the proxy stops, loading stops.
2. WebRTC is off. Turning it on marks the receipt "incomplete".
3. Three lists: **contacted** (host, connections, bytes), **blocked**, and **not visible to us** (fixed text, including whether the phishing check is on).
4. Connections made by our own Rust code, such as list updates and calls to an AI model, go in the same lists.
5. `check-receipt`, a script that uses only macOS tools and prints "match" or each difference.

**Test**, with the site list written down before starting:

| Part | Pass | Fail |
|---|---|---|
| 20 ordinary sites, 3 loads each, with `nettop` and the lookup log running throughout | Every remote address and lookup by our app and its helpers is in the receipt, and every contacted host in the receipt is seen outside | **One** unexplained entry |
| Idle for 60 minutes | No connection by our app or its helpers that is missing from the receipt | One or more |
| Four planted leaks: WebRTC, HTTP/3, a direct connection from our app, a phishing check | The script reports the first three. The receipt names the fourth as not visible | Any leak passes silently |
| One run with `tcpdump`, by someone outside the team | Same result | A connection that the script missed |

**Drop the bet if** the first row still fails with WebRTC off, or if we are not willing to print the "Not visible to us" list on every receipt.

**Phishing check:** keep it on, and list it as not visible. It protects people. Turning it off only to make the receipt look cleaner would be the wrong trade.

## Still unknown

- Whether an administrator capture finds anything that these tools missed
- Whether a real product build behaves like my test program. The app has no proxy yet
- Pages that people sign in to, scroll or click. I tested only the first screen
- Whether a hostile site can send useful information through a certificate check, and how much
- Private Relay, push, passkeys, AirPlay, protected video, downloads, and first launch of a downloaded app
- WebRTC in a pop-up that opens after a click
- **The AI agent: not tested.** It does not exist yet

## Corrections made in `05-bets-1-and-2.md`

- LinkedIn's UDP sockets **are** WebRTC: the page looked up a WebRTC server, and the sockets match my WebRTC control.
- "No sign of HTTP/3" is true only **with** the proxy. Without it, both the test program and our app used HTTP/3 on `example.com`.
- "Apple's own services: not settled" is now partly settled. See section 4.

## Raw data and scripts

In [`data/06-receipt/`](data/06-receipt/README.md): the cleaned table for all 15 loads and the scripts that made it. I rebuilt the tools from that folder and ran each test script, some in a shorter form. I did not repeat all 15 loads with the cleaned copies.

The raw logs are not published, because they contain network details. So other people can repeat the test, but they cannot audit my raw logs.
