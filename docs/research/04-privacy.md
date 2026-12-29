# 04 Privacy: what really protects people

Owner: privacy lead. Date: 2026-12-28. Phase 0, research only. macOS first.

**How to read this.** Each claim has a source link beside it. Evidence labels:

- **Strong**: peer-reviewed, an official regulator or vendor page about its own product, or something I checked directly.
- **Medium**: one study, a workshop paper, a preprint, or good secondary reporting.
- **Weak**: press, allegations, old data, or a source I could not open myself.

"Our decision" means a recommendation, not a fact.

## 1. Facts first

### 1.1 Chrome and old-style (Manifest V2) extensions

The user is right. It is finished, not just planned.

- Chrome 138 was the last version that could run Manifest V2 extensions. Google's page says they are "disabled everywhere" as of 24 July 2025, and that they stop working for anyone on Chrome 139 or later. [Google timeline](https://developer.chrome.com/docs/extensions/develop/migrate/mv2-deprecation-timeline) **Strong**
- Google removed all remaining Manifest V2 extensions from the Chrome Web Store on 31 August 2026. [Same page](https://developer.chrome.com/docs/extensions/develop/migrate/mv2-deprecation-timeline) **Strong**
- The full uBlock Origin is a Manifest V2 extension, so it no longer works in current Chrome. [Report](https://www.ghacks.net/2026/06/16/google-to-end-manifest-v2-support-in-chrome-disabling-ublock-origin-and-other-ad-blockers/) **Medium**

- Fairness note: a 2025 study found **no significant loss** in blocking for the newer (Manifest V3) versions of four popular blockers. So we must not claim that ad blocking in Chrome is dead. [Study](https://arxiv.org/abs/2503.01000) **Medium**

What this means for us: put blocking inside the browser, so no extension store can remove it.

### 1.2 Third-party cookies and Privacy Sandbox

- Chrome did **not** remove third-party cookies. Google said in April 2025 that it would keep its current approach, where the user must turn them off. [Google](https://privacysandbox.google.com/blog/privacy-sandbox-next-steps) **Strong**
- On 17 October 2025 Google retired most of Privacy Sandbox: Topics, Protected Audience, Attribution Reporting, IP Protection, Private Aggregation, Related Website Sets and others. [Google](https://privacysandbox.google.com/blog/update-on-plans-for-privacy-sandbox-technologies) **Strong**
- Google's status page now lists these as removed from Chrome. [Status](https://privacysandbox.google.com/overview/status) **Strong**
- In the 9 November 2026 PrivacyTests run, Chrome 157 passed 0 of 19 tracking-cookie tests with default settings. [PrivacyTests](https://privacytests.org/) **Strong** (my count from the page)

### 1.3 Do flight prices rise because of tracking?

**Short answer: the popular claim is not proven, and we must not advertise it.** No study I found shows that airlines raise a fare because you searched twice or kept their cookies. But "it is a complete myth" is also too strong. One peer-reviewed study found small price differences linked to browsing history on a travel comparison site.

**The wider worry is real.** Shops can use personal data to set prices, and lawmakers are acting on it. But the same report says it is "unclear how widely" businesses do this. It uses airlines as an example of prices that change with demand as departure approaches, not of prices based on tracking. [PBS/AP, 19 October 2026](https://www.pbs.org/newshour/economy/consumer-concerns-grow-as-retailers-adopt-ai-assisted-pricing-tools) **Medium**

**Evidence against the claim**

| Study | What it found | Strength |
|---|---|---|
| Vissers and others, 2014 | 25 airlines, three weeks, dozens of user profiles, two countries. No systematic price discrimination. Tested airline sites only, not comparison sites. [Paper](https://lirias.kuleuven.be/retrieve/273704) | Medium: workshop paper, 12 years old |
| Hortaçsu and others, 2024 | Inside data from a large US airline. Fares come from a small set of preset prices per flight, often far apart. That explains sudden jumps. [Summary by the authors' university](https://newsroom.haas.berkeley.edu/research/why-the-hunt-for-the-cheapest-plane-ticket-is-a-waste-of-your-time/), [paper](https://cowles.yale.edu/sites/default/files/2023-07/d2312r4.pdf) | Strong on how fares are set, for one airline |
| Consumer Reports, 2016 | 372 paired searches. Where prices differed, the **clean** browser was dearer 59% of the time. The author could not explain why. [Time](https://time.com/4899508/flight-search-history-price/) | Weak: small, and prices move between searches |
| European Commission, 2018 | Shopping test on 160 sites, including airline tickets. Differences in 6% of matched cases, median under 1.6%. [Study page](https://commission.europa.eu/publications/consumer-market-study-online-market-segmentation-through-personalised-pricing-offers-european-union_en) | Weak here: the page refused to load, so these figures come from a search extract |

**Evidence that partly supports the user**

- Karan and others, 2023, tested Kayak with nine browsing profiles. The profile with no history almost always got the best flight price. Some other profiles were up to 90% more likely to see a worse price. The largest expected loss was about **$6 on an average fare of $270**. [Paper](https://nainasb.github.io/assets/pdf/Browsing.pdf), [DOI](https://doi.org/10.1145/3593013.3594038) **Medium**: peer-reviewed, but one site and 2021 data. It tested general browsing history, not repeated searches for one flight.
- The same study found the opposite for hotels: the clean profile was not the best one there.
- For hotels, location changed prices at some sites, but within a small range. Device fingerprints did not change prices in a systematic way. [Hupperich and others](https://arxiv.org/pdf/1712.03031) **Medium**
- Orbitz and Cheaptickets gave signed-in members **lower** hotel prices. [Hannak and others, 2014](https://khoury.northeastern.edu/home/ancsaaa/files/imc151.pdf) **Strong, but old**. So private browsing can also cost you a discount.

**What is unsettled in 2026**

- JetBlue's official account told a customer on 18 April 2026 to clear cookies after a $230 jump, then deleted the post. JetBlue says it was a mistake and that it would not have changed the fare. Two lawsuits claim that JetBlue used tracking data for pricing. I found no ruling. [Report](https://www.travelerstoday.com/articles/60335/20260704/jetblue-surveillance-pricing-lawsuit-new-jersey-bans-practice-this-week.htm), [complaint](https://truthinadvertising.org/wp-content/uploads/2026/05/Phillips-v-JetBlue-complaint.pdf) **Weak: allegations**
- Delta told Congress in September 2026 that no fare uses personal data. [Report](https://www.travelerstoday.com/articles/61006/20260919/delta-denies-airline-surveillance-pricing-formal-response-congressional-inquiry.htm) Georgetown Law says Delta has not explained which data it does use. [Analysis](https://www.law.georgetown.edu/tech-institute/research-insights/insights/tech-brief-airplane-response-2/) **Medium**
- The US Federal Trade Commission found that pricing firms can use location, browsing and cart behaviour. Its published examples were hypothetical and its press release does not mention airlines. [FTC](https://www.ftc.gov/news-events/news/press-releases/2025/01/ftc-surveillance-pricing-study-indicates-wide-range-personal-data-used-set-individualized-consumer) **Strong for "can", not for "does"**
- Maryland, Connecticut and New Jersey passed limits on personalised pricing in 2026, mainly for groceries and similar goods, not flights. [Sidley](https://datamatters.sidley.com/2026/10/27/from-disclosures-to-prohibitions-the-new-legal-landscape-on-the-use-of-consumer-data-for-personalized-pricing/) **Medium**

**What we may say:** "Compare a price in a clean session, with no cookies or history, beside your normal session."

**What we may not say:** "Stops airlines raising your fare", "saves you money on flights", or anything similar.

**Useful feature: Price Check.** The user presses a button. We open the same page in two separate clean sessions at the same moment, plus the normal one, and show the prices side by side with the time and currency. Two clean sessions matter: if they disagree with each other, the difference is normal price movement, not tracking. We should say that signing in may give a lower price. We must not claim a cause.

## 2. Threat model

The "best today" column uses the 9 November 2026 [PrivacyTests](https://privacytests.org/) results, default settings, plus vendor documentation. The site's author used to work for Tor, Mozilla and Brave, [and says so](https://privacytests.org/about.html).

| Threat | How common | Best known defense | Best today | Breakage risk |
|---|---|---|---|---|
| Third-party trackers | 75% of desktop pages have at least one; Google is on 61%. [Web Almanac 2025](https://almanac.httparchive.org/en/2025/privacy) **Strong** | Block the request before it leaves | Brave, LibreWolf, Mullvad, Vivaldi: 19 of 19 | Low to medium. Needs a per-site off switch |
| Third-party cookies | About 60% of all cookies. [Web Almanac](https://almanac.httparchive.org/en/2025/cookies) **Strong** | Block them, and give each site its own separate storage | Brave, Firefox, Safari, Mullvad, Tor | Low. Some embedded sign-ins break |
| Bounce tracking (a hidden stop between two sites) | 11.6% of 50,000 sites used a top redirector in 2020. [Koop and others](https://petsymposium.org/popets/2020/popets-2020-0079.php) **Strong, old** | Skip the stop when the real address is visible; otherwise use throwaway storage | Brave, which uses [skipping](https://brave.com/privacy-updates/11-debouncing/) and [throwaway storage](https://brave.com/privacy-updates/16-unlinkable-bouncing/) | Medium. Can break sign-in redirects |
| Link decoration (IDs added to links) | IDs passed in 8.11% of crawled paths. [Randall and others](https://arxiv.org/pdf/2203.10188) **Strong** | Remove known tracking parameters | Brave, LibreWolf, Mullvad: 23 of 23 | Low with a careful list |
| CNAME cloaking (a tracker posing as part of the site) | 9.98% of the top 10,000 sites. [Dimova and others, 2021](https://arxiv.org/pdf/2102.09301) **Strong, old** | Look up the real host name and check it against the lists | [Brave](https://brave.com/privacy-updates/6-cname-trickery/). Safari instead [limits those cookies to 7 days](https://webkit.org/blog/11338/cname-cloaking-and-bounce-tracking-defense/) | Low |
| Fingerprinting | Canvas fingerprinting on 12.7% of the top 20,000 sites. [Luo and others, 2025](https://www.sysnet.ucsd.edu/~voelker/pubs/canvas-imc25.pdf) **Strong**. Evidence that it is used for ad tracking: [Liu and others](https://arxiv.org/pdf/2409.15656) **Medium** | See section 3 | Tor and Mullvad | Medium to high |
| IP address | 87% of 2,230 volunteers kept one address for over a month. [Mishra and others](https://hal.archives-ouvertes.fr/hal-02435622) **Strong** | Relay, VPN or Tor. A browser alone cannot hide it | Tor | High. Blocks and captchas |
| DNS (site name lookups) | US regulators found some internet providers use browsing data for ads. [FTC 2021](https://www.ftc.gov/news-events/press-releases/2021/10/ftc-staff-report-finds-many-internet-service-providers-collect) **Strong** | Encrypted DNS, plus Encrypted Client Hello | Mullvad and Tor: 11 of 11 DNS tests | Low to medium. Office networks and hotel sign-in pages |
| Sign-in tracking (hashed email IDs) | IDs seen in ad requests from 83.76% of studied ad-bidding sites in May 2025. [Study](https://arxiv.org/abs/2609.02069) **Medium**. Not 83.76% of the whole web | Separate sessions, email aliases, blocking the scripts | No browser solves it | Low |
| Email taken before you press Submit | 2,950 of 100,000 sites from the US. [Leaky Forms](https://www.usenix.org/system/files/sec22-senol.pdf) **Strong** | Block the tracker script | Blocking browsers | Low |
| Server-side tracking | At least 4.0% of the top 10,000 sites send Google Analytics this way. [SST-Guard](https://arxiv.org/abs/2604.27497) **Medium: preprint** | Partly detectable by the shape of the request | None fully | High if aggressive |
| The browser itself reporting home | In 2020 Brave sent no lasting identifiers; Edge and Yandex sent persistent ones. [Leith](https://www.sophos.com/en-us/blog/brave-beats-other-browsers-in-privacy-study) **Medium, old** | Send nothing; publish every connection | Brave in that study | None |

Encrypted Client Hello has limits: 99.99% of working setups are run by one company, Cloudflare. [2026 study](https://dl.ifip.org/db/conf/networking/networking2026/1571261276.pdf) **Strong**

### What no browser can prevent

We must say this openly in the product.

1. A site knowing what you do on that site, especially when signed in.
2. A shop or airline sharing its own records from its servers. We never see that traffic.
3. Matching you by email, phone number, card or delivery address.
4. A site seeing your IP address, unless traffic goes through a VPN, relay or Tor. Then you must trust that service instead.
5. Prices based on demand, date, market or your account.
6. Perfect fingerprint protection. Mozilla says its own protections "do not make fingerprinting impossible". [Mozilla](https://blog.mozilla.org/security/2026/11/10/open-research-stronger-privacy-making-firefox-users-harder-to-fingerprint/)

## 3. Fingerprinting: which approach works

Fingerprinting means recognising your browser from its details (fonts, screen, graphics chip) without storing anything.

### What the research says

| Approach | Used by | Result |
|---|---|---|
| Random noise | Brave, partly Firefox and Safari | Weak alone. A 2025 paper rebuilt Brave's original canvas using five drawings and a majority vote. [Nguyen and Vadrevu](https://www.hoangdainguyen.com/publications/canvas_fp_attack_www25.pdf) **Strong** |
| Same answers for everyone, strict | Tor, Mullvad | Best protection, most breakage |
| Same answers for the few details that matter | Firefox | Cut uniquely identifiable users from 75% to 46%, measured on almost 25 million users. [Ritter and others, 2026](https://research.mozilla.org/files/2026/11/large-Scale_measurement_and_real-world_mitigation_of_web_browser_fingerprinting_in_the_wild_extended_version.pdf) **Strong** |
| Blocking known scripts | Most blockers | Not enough. Ad blockers cut test canvases by only about 5%, because 49% of the top fingerprinting sites serve the script themselves. [Luo and others](https://www.sysnet.ucsd.edu/~voelker/pubs/canvas-imc25.pdf) **Strong** |

A second 2026 test used the largest commercial fingerprinting service. On the same IP address it still recognised Brave and Firefox Strict between sessions. It failed against Tor and Firefox's strictest mode. With a VPN, it failed against Brave and Firefox Strict too. [Luo and others, 2026](https://www.sysnet.ucsd.edu/~voelker/pubs/server-fp-www26.pdf) **Strong**

Two lessons: noise alone is not protection, and the IP address does much of the work.

### The macOS finding

On macOS, hiding the size of the Dock and menu bar was the largest single improvement: unique users fell from 66.8% to 41.5% when added to the earlier steps. [Table 5](https://research.mozilla.org/files/2026/11/large-Scale_measurement_and_real-world_mitigation_of_web_browser_fingerprinting_in_the_wild_extended_version.pdf) **Strong**. It is a small change: report the available screen size without the Dock and menu bar. We should do this first.

### Our small user base

Uniformity works only inside a crowd. If a site can tell that you use our browser, your crowd is just our users, which at launch may be a few hundred people. So:

- We must not look like a new browser. No product name in the user agent, client hints or JavaScript.
- We must look like the most common browser built on **the same engine** on macOS. With WebKit that is Safari. With Gecko it is Firefox. We must not claim to be a different engine, because the mismatch is easy to detect and makes people stand out.
- Servo has no large crowd to hide in. This is a real privacy cost of choosing Servo, whatever its other strengths.
- There must be one default setup for everyone. Brave removed its Strict mode partly because its few users could stand out. [Brave](https://brave.com/privacy-updates/28-sunsetting-strict-fingerprinting-mode/)

### Our decision

**Standardise the few details that matter most, look like the engine's main browser, and add canvas noise only as a second layer.** Do not lead with randomising.

Order for macOS: (1) screen size without Dock and menu bar, (2) the same user agent as Safari, (3) canvas and audio: limit repeated reads, then add noise that is stable per site and session, (4) fixed storage quota.

WebKit already does part of the work. In my test it reported "Apple GPU" and 8 processors on a 10-core Mac. WebKit says it offers only system fonts to pages. [WebKit](https://webkit.org/tracking-prevention/) On Servo we would have to check and build these ourselves.

Honest claim: "harder to recognise", never "cannot be tracked".

## 4. What each engine can do

The user ruled out Chromium. Chrome and Brave appear here only as browsers to compare with.

### 4.1 System WKWebView: measured on this Mac

macOS 27.3, 28 December 2026. I used throwaway test code, a local server and made-up site names over plain HTTP. HTTPS was not tested. **Strong** for what is listed, on this macOS version only.

| Check | Result |
|---|---|
| Third-party cookies | **Blocked by default** |
| Storage of a tracker on two sites | **Separate by default** |
| Two separate sessions | Shared no cookies or local storage |
| Block a listed tracker | **Works.** Nothing reached the server, including a request from a web worker |
| EasyList plus EasyPrivacy | **Both fit.** They convert to 86,174 and 57,152 rules, and WebKit compiled both. 533 of 86,589 and 156 of 57,279 lines were not converted. Compiling took 9.5 and 8.1 seconds, so do it in the background |
| Rule limit | 150,000 rules in one list worked; 160,000 failed |
| Remove `gclid` from a clicked link | **Works** |
| Bounce tracking | **NOT stopped.** The tracker got its cookie back on the second visit |
| Say what was blocked | **No public way.** I found none in Apple's headers |
| Hide Dock and menu bar size | Works through a script, but a site can detect the script |
| Canvas | Same result on every site and session, so usable for tracking |
| Global Privacy Control (GPC, a "do not sell my data" signal) | **Works over HTTPS.** Pages can read it, and the `Sec-GPC` header was sent on the page, a frame, a picture and a script request. It was not sent over plain HTTP. Needs macOS 27. Corrected after a later test, see `05-bets-1-and-2.md` |
| Site names through a local proxy | The proxy received the names, so encrypted DNS looks possible. WebRTC goes around the proxy, see `05-bets-1-and-2.md` |

Not shown: that converted rules block exactly as much as the originals on real sites, or that both lists work well together while browsing.

### 4.2 Servo: source read, not run

Version checked: commit 6f8af73, 28 December 2026. **Strong** for what the code says.

- **Best control.** Our code is asked about every web request and can cancel it. That gives full blocking and an exact count. [Source](https://github.com/servo/servo/blob/main/components/servo/webview_delegate.rs)
- **Basic protections missing.** Cookie code still says "TODO: Apply same site checks" and has a similar note for partitioning. [Source](https://github.com/servo/servo/blob/main/components/net/cookie.rs) Blocking third-party cookies is an [open change](https://github.com/servo/servo/pull/44469). Storage separation is [incomplete](https://github.com/servo/servo/issues/46961).
- Separate sessions currently need separate processes. [Same issue](https://github.com/servo/servo/issues/46961)
- I found no encrypted DNS setting. Fingerprinting work is [still open](https://github.com/servo/servo/issues/34354).

### 4.3 Our own WebKit build: judgment, not tested

It should be able to do everything below and still look like Safari. The price is high: we must build it, maintain our changes and ship security fixes fast. The engine lead has the build results.

### 4.4 Gecko: brief

Firefox passed 71 of 168 PrivacyTests by default, and LibreWolf, built from it, passed 146 of 162. [PrivacyTests](https://privacytests.org/) So Gecko can be very private. I did not check whether it can be embedded in a Rust Mac app; the engine lead should.

### 4.5 Each v0.1 protection, by engine

**YES** = works by default or tested. **BUILD** = possible, we must write it. **PART** = possible with a real gap. **NO** = not possible with public tools.

| v0.1 protection | System WKWebView | Servo | Own WebKit build |
|---|---|---|---|
| 1. No telemetry | PART: ours yes; Apple's own background traffic is outside our control and not measured | BUILD | BUILD |
| 2. Block ads and trackers | YES. **NO** for swapping a blocked script for a harmless copy, which some sites need | BUILD, full control | BUILD |
| 3. Block third-party cookies, separate storage | YES | **Missing today**; needs engine work | YES |
| 4. Clean tracking links | YES for clicked links | BUILD | BUILD |
| 5. HTTPS first | BUILD: public setting since macOS 15.2, not tested | BUILD | BUILD |
| 6. GPC signal | YES on macOS 27, over HTTPS. **NO** on older versions | BUILD | BUILD |
| 7. Separate clean sessions | YES | PART: one process each | YES |
| 8. Look like Safari, hide Dock size | PART: a site can detect the script | BUILD, but **NO** crowd to hide in | BUILD, clean |
| 9. Site off switch | BUILD | BUILD | BUILD |
| 10. Exact list of what was blocked | **NO** | BUILD | BUILD |
| 11. Private, signed list updates | BUILD | BUILD | BUILD |
| 12. Agent sends nothing without consent | BUILD | BUILD | BUILD |

### 4.6 What system WKWebView cannot do

These may decide the engine:

1. **Show exactly what was blocked.** We could only show an estimate, and must label it so.
2. **Change fingerprint details cleanly.** Scripts can be detected, and our page script does not run inside web workers.
3. **Swap blocked scripts** for harmless copies. More sites will need the off switch.
4. **Check each request with our own Rust code.** Apple's rules decide, not us.
5. **Ship an engine security fix ourselves.** Users wait for a macOS update. The good side: Apple does that work.
6. **Fully stop bounce tracking**, probably. We can skip known hops and delete a tracker's data afterwards, but I did not test that.

**Privacy view on the engine:** start v0.1 on system WKWebView. It has the basics that are hardest to build, and Safari's crowd. Keep the engine replaceable, because v1.0 goals need our own WebKit build or a more mature Servo. Servo should not be the everyday engine until protection 3 passes.

## 5. Building blocks and licenses

### 5.1 Rust libraries

Versions from [crates.io](https://crates.io/) on 28 December 2026. "Updated" is the latest release. **Strong**

| Job | Library | Version | License | Updated |
|---|---|---|---|---|
| Ad and tracker rules | [adblock](https://crates.io/crates/adblock) (made by Brave) | 0.14.0 | MPL-2.0 | Dec 2026 |
| Encrypted DNS | [hickory-resolver](https://crates.io/crates/hickory-resolver) | 0.26.4 | MIT or Apache | Nov 2026 |
| Secure connections | [rustls](https://crates.io/crates/rustls) | 0.23.49 | Apache, ISC or MIT | Dec 2026 |
| Tor | [arti-client](https://crates.io/crates/arti-client) | 0.49.0 | MIT or Apache | Dec 2026 |
| Signed updates | [tough](https://crates.io/crates/tough) (TUF) | 0.24.1 | MIT or Apache | Dec 2026 |
| Hide the user's address from our server | [ohttp](https://crates.io/crates/ohttp) | 0.9.0 | MIT or Apache | Dec 2026 |
| Local database | [rusqlite](https://crates.io/crates/rusqlite) | 0.44.0 | MIT | Dec 2026 |
| Encrypt local data | [chacha20poly1305](https://crates.io/crates/chacha20poly1305) | 0.11.0 | Apache or MIT | Aug 2026 |
| Keys in the macOS Keychain | [keyring](https://crates.io/crates/keyring) | 4.2.0 | MIT or Apache | Dec 2026 |
| Know which site a name belongs to | [psl](https://crates.io/crates/psl) | 2.1.284 | MIT or Apache | Dec 2026 |

**Do not sell a "Tor mode" as anonymity.** Arti is ready to embed as a client. [Arti](https://arti.torproject.org/FAQs/) But the Tor Project warns against using Tor with other browsers. [Tor](https://support.torproject.org/tor-browser/security/using-tor-with-other-browsers/) **Strong**

### 5.2 Filter lists

| List | License | Use it? |
|---|---|---|
| EasyList, EasyPrivacy | GPLv3+ or CC BY-SA 3.0+, with credit. [License](https://easylist.to/pages/licence.html) | **Yes, v0.1** |
| uBlock filters, AdGuard filters | GPL-3.0 | Yes, later |
| ClearURLs rules (link cleaning) | LGPL-3.0 | Yes, or write our own short list |
| AdGuard CNAME list | MIT | Yes, v0.5 |
| Brave lists | MPL-2.0 | Yes |
| DuckDuckGo Tracker Radar, Disconnect | Non-commercial (CC BY-NC-SA 4.0) | **No** |
| Peter Lowe's list | Non-commercial | **No** |

Overview: [uBlock's license page](https://github.com/uBlockOrigin/uBlock-issues/wiki/Filter-list-licenses). Google's Safe Browsing API is also [non-commercial only](https://developers.google.com/safe-browsing/reference), so we need another plan for phishing warnings.

### 5.3 License for our project

**Our recommendation: MPL-2.0.**

- Improvements to our files must stay open. That suits a public-interest browser better than MIT.
- It matches adblock and Servo.
- It can be combined with GPL code. [Mozilla FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) **Strong**

**Rule for lists:** keep each list as a separate file, with its own license and credit, and convert it on the user's Mac. The GPL allows separate works to be shipped together. [GNU FAQ](https://www.gnu.org/licenses/gpl-faq.html#MereAggregation) That filter lists count as separate works is my reading, not legal advice. Ask a lawyer before release.

## 6. AI agent privacy

**Why it matters.** A 2025 audit of nine AI browser assistants found that they often sent full page content, sometimes including form entries, even on health pages. Some shared identifiers with Google Analytics. [Vekaria and others](https://www.usenix.org/conference/usenixsecurity25/presentation/vekaria) **Strong** Weak separation in AI browsers has also allowed data theft. [Trail of Bits](https://blog.trailofbits.com/2026/01/13/lack-of-isolation-in-agentic-browsers-resurfaces-old-vulnerabilities/) **Medium**

### 6.1 Never leaves the Mac by default

| Never sent, even with consent to a task | Sent only if the user approves that item |
|---|---|
| Passwords, passkeys, one-time codes | Text of the current page section |
| Cookies, session tokens, API keys (except the model key, to its own provider) | Page address, with its query part removed |
| Payment card and bank numbers | Text the user typed in a form |
| Hidden form fields | Name, email, phone or postal address |
| Other tabs, history, bookmarks | Screenshots |
| Anything from a private session | Files |

Also: local model by default, no silent switch to a hosted model, no analytics in the agent, and agent work in its own session unless the user lends it a signed-in one. This matches the agent report, section 8.3.

### 6.2 Show what is sent

1. **Before the first send to a provider in each task**, show the provider's name, the exact text, its size, and what was hidden.
2. **During the task**, a visible mark shows that data is leaving the Mac. One click opens the latest request.
3. **Afterwards**, a local log lists every request. The user can delete it. The API key is never shown.
4. Say plainly: "We cannot control what this provider keeps."

The preview must be made from the **same bytes** that are sent, not from a separate summary. Otherwise it can be wrong.

## 7. Zero telemetry

**Rule:** the browser makes no connection that the user did not cause, except those in a public list. There is no crash upload, usage count, install ID or experiment system.

| Connection | Design |
|---|---|
| Filter lists | One whole file, the same for everyone. No cookies, ID or version number in the request. A random delay each day, so timing says little. Signed |
| App updates | Same rules. The file lists all versions, and the Mac decides if it needs one. Signed with TUF, which is designed to resist stolen keys. [TUF](https://theupdateframework.io/docs/overview/) |
| Gradual release | The Mac picks a random number locally. The server never knows |
| Crash reports | Stay on the Mac. The user can read one and choose to send it |
| Encrypted DNS | Off until the user picks a provider, or ask at first start. The provider sees every site name, so we must say so. Mozilla sets [rules for its providers](https://blog.mozilla.org/security/2019/04/09/dns-over-https-policy-requirements-for-resolvers/); we should too |
| Phishing warnings | Not solved. Do not send page addresses to anyone |

**Honest limit:** any download shows the user's IP address to the server. Oblivious HTTP fixes this by using a relay run by someone else. [RFC 9458](https://datatracker.ietf.org/doc/rfc9458/) That is a v1.0 goal, because it needs a second organisation. Until then, keep no access logs and say so.

## 8. Protection list, each with a test

All tests run from a script, on our own test server, with default settings. "Marked" means a unique made-up value that is easy to search for.

### v0.1

| # | Protection | Automated test: passes when |
|---|---|---|
| 1 | No telemetry | Start with a new profile and leave it idle for 60 minutes while capturing traffic. Every connection by our processes is in the public list. **Build this test first** |
| 2 | Block ads and trackers | A page asks for 100 listed addresses through scripts, images, frames, `fetch`, web workers and service workers. The server receives 0. It receives all 100 allowed ones |
| 3 | Separate cookies and storage | A tracker is embedded in sites A and B. It cannot match the visitor using cookies, local storage, IndexedDB, cache or service workers |
| 4 | Clean tracking links | 50 links with known tracking parameters arrive clean. 50 ordinary links arrive unchanged. All open the right page |
| 5 | HTTPS first | A site with both versions gets 0 plain requests. A plain-only site shows a warning first |
| 6 | GPC signal | `Sec-GPC: 1` is on every request, over HTTPS, including frames, and pages can read it |
| 7 | Clean sessions for Price Check | Two sessions share no cookies, storage, cache or sign-in. After closing, a marked value is not found on disk |
| 8 | Look like Safari, hide Dock size | The user agent equals Safari's on the same Mac. Moving or hiding the Dock changes no value a page can read, including inside frames |
| 9 | Per-site off switch | Off for site A: its blocked items load. Site B stays protected. The choice survives a restart |
| 10 | Show what was blocked | The count equals the test page's known number. If the engine cannot do this, the screen says "estimate" |
| 11 | Private, signed list updates | Requests from two new profiles are identical. A changed, expired or older file is refused |
| 12 | Agent consent | 20 marked private values are placed in a page, form, cookie and other tab. With no approval, a capture server receives 0. After approval, the preview equals the captured body byte for byte |

GPC belongs in v0.1: from January 2027 California requires browsers to offer an opt-out signal. [California Privacy Protection Agency](https://cppa.ca.gov/announcements/2025/20251008_2.html) **Strong**

### v0.5

| # | Protection | Automated test: passes when |
|---|---|---|
| 13 | Bounce tracking | A → tracker → B, twice. The tracker does not get its first cookie back. A test sign-in redirect still works |
| 14 | CNAME cloaking | A first-party name that points to a listed tracker gets 0 requests |
| 15 | Encrypted DNS | Capture shows 0 plain DNS queries over 100 page loads, including WebRTC, and with the provider switched off. It must not quietly fall back |
| 16 | WebRTC address leak | With a proxy on, a test page learns neither the local nor the real address |
| 17 | Canvas and audio | Results differ between two sites, stay stable within one, and averaging 100 reads does not recover the original |
| 18 | Shorter referrer | Another site sees only the site name, not the page address |
| 19 | Throwaway storage for embedded sites | A third party's data is gone after the site's last tab closes |

### v1.0

| # | Protection | Automated test: passes when |
|---|---|---|
| 20 | Fingerprint details changed inside the engine | A detection script finds no changed functions, and pages, frames and workers agree |
| 21 | Fingerprint crowd | Ten different Macs of the same type give one identical result on the chosen details |
| 22 | Encrypted Client Hello | Capture shows no real site name for a supporting test site |
| 23 | Updates through a relay | Our server's log never contains the test Mac's address |
| 24 | Outside privacy review | Findings are published and no serious one is open |

## 9. What the engine must provide

**Must have**

1. Stop any request before it leaves, including from workers and service workers.
2. Third-party cookies blocked; storage, cache and connections separate for each site.
3. Several separate sessions at once, some never written to disk.
4. Stop or change a page load and each redirect.
5. Run our script before the page's own scripts, in every frame.
6. Set the user agent and request headers, including `Sec-GPC`.
7. No connections of its own, or a switch for each one.
8. Security fixes within days.

**Needed for v1.0**

9. Tell us about each blocked request.
10. Control name lookups, including WebRTC, with no plain fallback.
11. Change screen, canvas, audio and fonts inside the engine, workers included.
12. Replace a blocked response with a harmless one.

| Requirement | System WKWebView | Servo | Own WebKit build |
|---|---|---|---|
| 1, 4, 5 | Mostly yes; service workers not tested | 1 and 4 yes; 5 not checked | Yes |
| 2, 3 | Yes for what I tested; cache and connections not tested | **No** today | Yes |
| 6 | User agent yes; GPC on macOS 27 | Yes, with work | Yes |
| 7 | **Not proven**: needs a traffic capture | Yes, with work | Yes, with work |
| 8 | Apple does it, on Apple's schedule | Depends on the project | **On us** |
| 9, 11, 12 | **No** | Yes, with work | Yes, with work |
| 10 | Maybe, through a local proxy | Yes, with work | Yes, with work |

## 10. Feedback for the project plan

### 10.1 Target for the Privacy row

**How it is measured:** the open-source [PrivacyTests](https://privacytests.org/) suite, default settings, run by a script in our repository, plus our own tests in section 8.

Scores today, my count from the 9 November 2026 desktop results:

| Browser | All tests | Four core groups* |
|---|---|---|
| Mullvad | 152 of 158 (96%) | 86 of 86 |
| LibreWolf | 146 of 162 (90%) | 87 of 87 |
| Brave | 121 of 168 (72%) | 88 of 88 |
| Firefox | 71 of 168 (42%) | 46 of 88 |
| Safari | 61 of 158 (39%) | 41 of 85 |
| Chrome | 30 of 168 (18%) | 19 of 88 |

\* Separate storage, tracking parameters, tracker content, tracking cookies.

**Proposed target**

- **v0.1:** at least 95% of the four core groups, and all 12 of our own v0.1 tests.
- **v0.5:** beat Brave's 72% overall.
- **v1.0:** at least 90% overall and 100% of the core groups. Mullvad's 96% is the stretch goal.

Why not 100% at v0.1: Safari fails 2 of 24 storage tests, and with Apple's engine we may be unable to fix them. If we choose system WKWebView, test 10 cannot pass as "exact", only as a labelled estimate. The v1.0 target probably needs our own engine build.

### 10.2 Phase 2 changes

**Missing tasks:** bounce tracking; CNAME cloaking; GPC signal; HTTPS first; per-site off switch; private signed list updates; WebRTC address leak.

**Order:** put "Zero telemetry" and its capture tool first, because other tests use it. Then storage separation, because it can rule out an engine. Encrypted DNS can come later.

**Weak "Done when" checks**

| Task | Problem | Better check |
|---|---|---|
| Block ads and trackers | Could pass with only simple requests, or by blocking everything | Test 2 |
| Separate storage | "Cannot link them" is not specific | Test 3 |
| Fingerprinting protection | No named method | Test 8 now, 17 later, 20 and 21 for v1.0 |
| Encrypted DNS | Misses WebRTC and quiet fallback | Test 15 |
| Clean sessions | Misses cache and data left on disk | Test 7 |
| Zero telemetry | No time length or profile stated | Test 1 |
| Show what was blocked | System WKWebView cannot do it exactly | Test 10 |

Phase 3, "Show the user exactly what is sent": also require that nothing is sent **before** approval (test 12). Phase 6, "Signed updates": also test an **old** file, and that two users' requests are identical (test 11).

## 11. What is still uncertain

1. **GPC header on WKWebView:** settled. It is sent over HTTPS on macOS 27.
2. **Apple's own traffic** when WKWebView is idle. Not measured, and it affects the "zero telemetry" claim.
3. **How much converted lists block** on real sites, compared with Brave.
4. **Leaks around a local proxy:** WebRTC does leak. No HTTP/3 was seen, but it was not tested directly. See `05-bets-1-and-2.md`.
5. **Whether PrivacyTests can drive our browser.** Not tried.
6. **Own WebKit build.** Everything said about it here is judgment.
7. Everything measured here is from one Mac and one macOS version.
