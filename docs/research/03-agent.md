# 03. AI agent: methods, benchmarks, safety and design

Status: phase 0 research. No product code. Date: 2026-12-28. macOS first. **The engine will not be Chromium** (user decision), so nothing here assumes the Chrome DevTools Protocol (CDP).

**How to read the source tags.** Each claim has a link and a tag that says how much I read:

- **[Full]** the full main text, not always the appendices
- **[Part]** the named sections, tables or passages only
- **[Abstract]** the abstract, sometimes with the introduction
- **[Snippet]** only a search result; treat as a lead, not a fact
- **[Code]** source code, project documentation or Apple's header files, read but not run
- **[Mine]** my own estimate, inference or proposal

I ran none of the benchmarks or agents. Scores are from the linked source. Many come from the companies that sell the product.

---

## 1. Summary

1. **Build one careful agent loop, not a team of agents.** It reads a compact text form of the page, uses a small set of typed actions, checks the result of each action, and takes a screenshot only when text is not enough.
2. **Put safety outside the model.** A Rust component, the permission broker, decides what may happen. The model can ask, but it cannot approve. Published attacks break most model-based defences.
3. **Main benchmark: WebArena-Pro, 300 test tasks, 50-step limit. Score to beat: 64.0%.** It works without Chromium in principle: only 2 of its 300 tasks need its Chromium-based screen check.
4. **Local smoke test:** our own small test site plus selected MiniWoB++ pages, loaded directly in our browser. It needs no Docker and, with a local model, no paid calls.
5. **Local-only mode is possible on a 24 GB M5, but weaker.** Specialised 9B models lose about 8 to 16 points on short web tasks and about 29 points on long ones.
6. **A faster engine will not make the agent much more accurate.** Better page reading, better actions and fewer model calls matter more. A light engine helps when many pages are read in parallel.
7. **Neither Servo nor WKWebView gives the agent everything.** WKWebView lacks request-level control and a public accessibility tree. Servo lacks isolated scripts, downloads and per-frame scripts. See section 9.

---

## 2. Benchmarks

### 2.1 Main choice: WebArena-Pro

| Item | Finding |
|---|---|
| What it tests | 300 tasks on 20 self-hosted web apps. 96 tasks cross sites. 79 need audio or video. Sites reset for each task. [paper](https://arxiv.org/abs/2611.17955) [Full] |
| How it is graded | Checks the app's real saved state first, then simple rules, and uses an AI judge last. [paper](https://arxiv.org/abs/2611.17955) [Full] |
| **Score to beat** | **64.0% (192 of 300): Codex with GPT-6.2 Astra, high effort, 50 steps.** [leaderboard](https://webarena-pro.github.io), opened 2026-12-28 [Code] |
| Next scores | 62.3% Codex + GPT 6.1 Sol; 62.3% Claude Code + Opus 5.5; 61.7% Gemini CLI + Gemini 4 Neon. [leaderboard](https://webarena-pro.github.io) [Code] |
| Other step limits | The page has tabs for 100 and unlimited steps, but the built-in entries I read contain only 30- and 50-step results. [leaderboard script](https://webarena-pro.github.io/script.js) [Code] |
| Small general model | Qwen 3.5 9B scored 5.0% with a basic agent. [paper](https://arxiv.org/abs/2611.17955) [Full] |
| Cost of one full run | $166 (GPT 6.1 Sol) to about $800 (Opus 4.7 in the basic agent), plus under $4 for judging. [paper](https://arxiv.org/abs/2611.17955) [Full] |
| Needs | Docker, Python 3.12+, MIT-licensed code. On ARM Macs, missing images fall back to x86 emulation. [repository](https://github.com/McGill-NLP/webarena-pro) [Code]. I found no stated memory or disk requirement. |

**Why this one**

- It is new (November 2026), so old answers have had less time to leak.
- It checks what really changed in the app. It does not only ask an AI whether the run looked right.
- The agent design matters in it. Gemini 3.1 Pro scored 29.3% in a basic agent and 48.0% in OpenCode with better browser tools. The paper warns that such comparisons also differ in other settings. [paper](https://arxiv.org/abs/2611.17955) [Full]

**Known weaknesses**

- It comes from a small team, and I found no independent repeat of the results.
- The paper gives 60.7% in one place and 60.3% in another for the same agent. [paper](https://arxiv.org/abs/2611.17955) [Full]
- With 300 tasks, a score near 64% has a sampling error of about ±5.4 points (95%). [Mine] One run at 65% would not prove that we are better.
- It has no live websites and does not measure safety.

**Can a non-Chromium browser run it?** Yes, with work.

- The ready-made tool server [starts and controls its own Chromium](https://github.com/McGill-NLP/webarena-pro/blob/main/docs/source/mcp.md) [Code]. We cannot use that server to test our browser.
- The "Core" package for site setup, resets and grading is [described as independent of the agent framework](https://github.com/McGill-NLP/webarena-pro/blob/main/docs/source/benchmark.md) [Code].
- Core's [screen check needs a Playwright page](https://github.com/McGill-NLP/webarena-pro/blob/main/webarena-pro-core/docs/ui-evidence.md) [Code]. I counted the task files: **2 of 300 tasks (167 and 171) use it.**
- We therefore need a small adapter that logs in, records steps and passes results to Core. **This is untested.** It is the first thing to prove (build step 2).

**Audio and video matter.** On the 79 audio and video tasks, Opus 5.5 scored 57.0% with media tools and 26.6% without. [paper](https://arxiv.org/abs/2611.17955) [Full] That is about 8 points of the total score. [Mine] We need transcription and video-frame tools to reach the target.

### 2.2 The other benchmarks

| Benchmark | What it tests and how it is graded | Known problems | Recent top results |
|---|---|---|---|
| [WebVoyager](https://arxiv.org/abs/2401.13919) [Part] | 643 tasks on 15 live sites. AI judge using screenshots. | Nearly solved. A simple Google-search agent gets 51%. Its judge agrees with people 73.9 to 78.7% of the time and often passes failures. [study](https://arxiv.org/abs/2504.01382) [Part] | 95.4% GLM-5.3-Flash, 94.2% MolmoWeb2-27B. [source](https://arxiv.org/abs/2612.27067) [Full] |
| [WebArena](https://arxiv.org/abs/2307.13854) [Part, through later papers] | 812 tasks made from 241 templates on self-hosted sites. | Changes from one task can affect the next. [source](https://arxiv.org/abs/2611.17955) [Full] | 86.1% Narada, closed system, September 2026. [Snippet] |
| [WebArena-Verified](https://github.com/ServiceNow/webarena-verified) [Code] | The same 812 tasks, audited. Rule-based grading from the answer and a network log (HAR). No AI judge. 258-task hard set. | Old, widely published tasks. Another paper reached 67.9% on it with its own method. [source](https://arxiv.org/abs/2610.13416) [Part] | I found no official top score that I could confirm. |
| [VisualWebArena](https://arxiv.org/abs/2401.13649) [Part] | 910 tasks that need images. People score 88.7%. | Only three sites, from 2024. | 52.9% WALT with GPT-5. [source](https://arxiv.org/abs/2606.10423) [Full] |
| [Online-Mind2Web](https://arxiv.org/abs/2504.01382) [Part] | 300 tasks on 136 live sites. AI judge. | Sites change. The judge changes the score: one model got 72.3% with the older judge and 57.0% with the newer one. [source](https://arxiv.org/abs/2612.27067) [Full] | 82.3% Gemini 4 Neon with the newer judge. [source](https://arxiv.org/abs/2612.27067) [Full]. A vendor board lists 97.7%. [Yutori](https://yutori.com/leaderboards/online-mind2web) [Snippet; the page would not load] |
| [BrowseComp](https://arxiv.org/abs/2504.12516) [Part, through the leak report] | 1,266 hard search questions. Tests finding facts, not doing tasks. | At least 20 sources leak answers. In one run, 11 answers came from benchmark material, and in 2 of those the model found and decoded the answer key. [Anthropic](https://www.anthropic.com/engineering/eval-awareness-browsecomp) [Part] | Sources conflict: about 87% on [Kaggle](https://www.kaggle.com/benchmarks/openai/browsecomp) and 91.5% reported by a vendor. [Snippet] |
| [Odysseys](https://arxiv.org/abs/2604.24964) [Part] | 200 long tasks across live sites. AI judge with a checklist. | Live sites, AI judge. | 67.5% fully correct, Gemini 4 Neon. [source](https://arxiv.org/abs/2612.27067) [Full] |
| [ClawBench](https://arxiv.org/abs/2604.08523) [Part] | 153 real tasks on 144 live sites, such as bookings and forms. The final submit is blocked. | AI judge agreed with people 85 to 93% of the time. | 33.3% Claude Sonnet 4.6. Newer models were not tested there. |
| [REAL](https://arxiv.org/abs/2504.11543) [Abstract] | 112 tasks on copies of 11 well-known sites. | Hosted by its authors. | Not checked. |
| [ST-WebAgentBench](https://arxiv.org/abs/2410.06703) [Part] | 375 business tasks that also have safety rules. | Older agents. | 24.3% completed, but only 15.0% without breaking a rule. |

**Lesson for our claims:** always publish the judge, step limit, model, agent version, cost and date with a score. A score without them cannot be compared.

### 2.3 What to run, and when

| When | Test | Purpose |
|---|---|---|
| Every change | Local smoke test: our test site and MiniWoB++ | Catches breakage in minutes |
| Every week | WebArena-Pro's 100 development tasks | Shows progress without tuning on the test set |
| Before a release | WebArena-Pro, all 300 test tasks, three runs | **The published score** |
| Before a release | Our attack suite | The published safety result |
| Sometimes | Online-Mind2Web, with the judge named | Checks behaviour on live sites |

- **MiniWoB++** has over 100 small static pages under an [MIT licence](https://github.com/Farama-Foundation/miniwob-plusplus) [Code]. Each page computes its own score and can use a fixed random seed. [core.js](https://github.com/Farama-Foundation/miniwob-plusplus/blob/main/miniwob/html/core/core.js) [Code]
- Its Python package drives Chrome through Selenium, and its authors warn that other browsers may draw pages differently. We should load its pages directly and skip that package. It is in maintenance mode.
- **WebArena-Verified is the fallback** if the WebArena-Pro adapter fails. It grades from a standard network log, so any browser that can record one can be tested. Its sites are self-hosted, so a small logging proxy could make that log. [Mine]

---

## 3. Which methods work

### 3.1 How the agent should see the page

| Finding | Size of effect | Source |
|---|---|---|
| Split the page into sections and read only the useful ones | Removing this cost 17.6 points. Prompts were 1,850 tokens instead of 8,793. | [WebChallenger](https://arxiv.org/abs/2606.10423) [Full] |
| Simplify the page text and the action list | WebArena rose from 16.5% to 43.1% | [AgentOccam](https://arxiv.org/abs/2410.13825) [Part] |
| Compact page text compared with a marked screenshot | 73% and 67%. Only 52 tasks, so the difference is **not** statistically significant. | [D2Snap](https://arxiv.org/abs/2508.04412) [Part] |
| A plain screenshot with no element labels (GPT-4o) | 2% | [D2Snap](https://arxiv.org/abs/2508.04412) [Part] |
| Images added on visual tasks | WebVoyager: 59.1% with images, 40.1% text only | [WebVoyager](https://arxiv.org/abs/2401.13919) [Part] |
| Cleaning the page for a small model | Qwen2.5-14B: 42.7% on the cleaned page, 26.1% on the full page. GPT-4o barely changed. | [Skim](https://arxiv.org/abs/2605.16565) [Part] |
| Specialised screenshot models | MolmoWeb2-27B reached 75.3% on Online-Mind2Web from screenshots | [MolmoWeb2](https://arxiv.org/abs/2612.27067) [Full] |

**Decision: text first, screenshot on demand.** Each interactive element gets a short, stable label such as `e12`. Use a screenshot for canvas pages, image questions, or when an action fails.

This also suits privacy, because text can be filtered before it leaves the Mac. It suits local models too: 4-bit compression cut one screen-clicking model's accuracy from 53.5 to about 31. [GUI-Q](https://arxiv.org/abs/2611.30170) [Abstract and table 1] Choosing a label does not need exact screen coordinates.

**Evidence against this choice:** on live sites (Online-Mind2Web), a text-only agent with Gemini 3 Flash scored 44.6%, while the best screenshot agents in the same table scored 75 to 82%. [MolmoWeb2](https://arxiv.org/abs/2612.27067) [Full] They used different models, so this does not settle the question. Build step 13 must compare text first with screenshot first on the same model.

### 3.2 Actions

- **Keep the list small.** AgentOccam's gain came partly from removing rarely useful actions. [source](https://arxiv.org/abs/2410.13825) [Part]
- **Add a few combined actions,** such as "fill this form". Removing them cost 9.7 points. [WebChallenger](https://arxiv.org/abs/2606.10423) [Full]
- **Code-writing agents do better on long tasks.** With GPT-5.4, long-task success rose from 33.5% to 77.5%, and short-task success from 83.4% to 88.1%. [CUAWright](https://arxiv.org/abs/2610.04116) [Part]
- **We should not start with free-form code.** It could bypass the permission checks. We can take the safe part of the idea: let the model send several read-only actions at once, and give it a private notes area. [Mine]

### 3.3 Planning, memory and retries

- **One agent loop is enough to start.** Separate planner and checker agents gave no gain (60.4% against 63.2%) and raised the number of turns from 73 to 137. [CUAWright](https://arxiv.org/abs/2610.04116) [Part]
- **Plans must change as the page changes.** Replanning during the task raised one trained system from 43.6% to 53.9%. [Plan-and-Act](https://arxiv.org/abs/2503.09572) [Part]
- **Keep a history of about 30 steps.** Going from 10 to 30 steps gave 5 to 6 points. [MolmoWeb2](https://arxiv.org/abs/2612.27067) [Full]
- **Detect loops.** Common failures are repeating a useless action and quietly drifting from the goal. [Cascade study](https://arxiv.org/abs/2604.27151) [Part]
- **Report what changed after every action.** Agent-E uses this in a system that scored 73.2% on WebVoyager. The paper has no separate test of this feature that I saw. [source](https://arxiv.org/abs/2407.13032) [Part]

### 3.4 Remembering workflows

- Reusing learned steps helps: 32.7% without, 40.4% with tested program-like skills. [ASI](https://arxiv.org/abs/2504.06821) [Part]
- **Only save workflows that were checked.** Unchecked text notes gave 32.6%, which is no gain. [ASI](https://arxiv.org/abs/2504.06821) [Part]
- **Saved workflows break when sites change.** ASI fell from 53.7% on the original site to 15.8% on a changed site with interruptions. [SkillShift-Bench](https://arxiv.org/abs/2610.33528) [Part]
- Caching improves speed: Browser-Use ran 1.5 times faster with a cache, and compiled plans ran 10.4 times faster. [Agent JIT](https://arxiv.org/abs/2605.21470) [Part]

**Decision:** add this late. Store workflows on the Mac only, check every step against the current page, and never store a confirmation.

---

## 4. Is the agent limited by browser speed or by the model?

**Accuracy is limited mainly by the model and its tools. Time is shared between the model and the browser.**

| Evidence | What it says |
|---|---|
| [Agent JIT](https://arxiv.org/abs/2605.21470) [Part] | Model calls were 73% of Browser-Use's time. |
| [Skim](https://arxiv.org/abs/2605.16565) [Part] | A typical step took 4.7 s for the model and 6.6 s for the browser action, over 151 tasks. |
| [AgentSysBench](https://arxiv.org/abs/2608.15127) [Part] | The model took 47% of the time with text only and 62% with text, HTML and screenshots. Only five tasks. |
| [Lightpanda's own test](https://lightpanda.io/blog/posts/benchmarking-lightpanda-for-agents) [Part] | With the same tools, tasks that both engines finished were 9% and 20% faster than Chrome. Changing the tools moved accuracy by 13 to 18 points on one engine. Single run by the vendor, about ±10 points of noise. |

**What this means** [Mine]

- A faster engine might save 10 to 30% on a normal one-page-at-a-time task. If the browser is half of the time, even an instant engine can only halve it.
- "Browser time" includes the website's own server and fixed waits. A faster engine cannot remove these. Waiting for the right signal instead of a fixed delay may help more.
- The bigger savings are fewer model calls, several reads per call, and reading pages in parallel. Skim found that 55.8% of its tasks could be answered from a plain page download.
- **The browser-benchmark score and the agent score are separate goals.** Winning one does not win the other.

---

## 5. Light background engine or full browser?

| Work | Where | Why |
|---|---|---|
| Read many public pages at once | Light engine | Independent, read-only, uses less memory |
| Extract tables, articles and product details | Light engine | Text is enough |
| Compare prices | Light engine first | Use a fresh session. Confirm the final price in the full browser, because it can depend on region, login and scripts. |
| Find links and search a site | Light engine | Many cheap page loads |
| Log in or enter a one-time code | Full browser, **the user types** | Needs a visible, trusted window |
| Pay, order, send, post or delete | Full browser with confirmation | The user must see the real page |
| Complex web apps, maps, canvas, video, editors | Full browser | Needs full scripts and images |
| Uploads and downloads | Full browser | Needs file permission |
| Page is blank, broken or refuses the light engine | Full browser, once | Falls back to a normal visit |
| CAPTCHA or bot check | **Stop and tell the user** | We do not solve or avoid these in any mode |

**Rules for the light engine**

- It identifies itself honestly and uses no stealth features.
- It follows site refusals, `robots.txt` and a request limit for each site.
- If a site refuses automated access, the agent does not retry with a different identity.

The engine lead decides which light engine, if any, is used. If the main engine can open a hidden view cheaply enough, one engine may do both jobs.

---

## 6. Proposed design

### 6.1 Components

```text
 User ──► Task panel (trusted browser window: status, pause, stop, take over)
                │ task and approvals
                ▼
 ┌────────────────────────── Agent loop ─────────────────────────┐
 │ observe ─► choose action ─► check permission ─► act ─► verify │
 └───┬──────────────┬─────────────────┬────────────┬─────────────┘
     ▼              ▼                 ▼            ▼
 Page reader   Model gateway    Permission      Page backend
 (compact      (local or user's  broker          ├─ full browser
  text form)    own key)        (rules in Rust)  └─ light reader
     │              ▲                 │
     └► Privacy filter ► "What was sent" log      Secret store (Keychain)
```

| Component | Job | Key rule |
|---|---|---|
| Page reader | Turns the page into labelled sections | All page content is marked **untrusted** |
| Agent loop | Runs one task with limits on steps, time and money | Cannot call the engine directly |
| Model gateway | Talks to the model the user picked | The only component that may contact a model |
| Privacy filter | Removes or masks what the task does not need | Runs on the Mac before anything is sent |
| Permission broker | Allows, denies or asks | Plain Rust rules. No model can override it. |
| Secret store | Fills saved secrets into the matching site | The model sees only a name, never the value |
| Page backend | One interface for either engine | Same types for both |
| Activity log | Shows what was seen, done and sent | Stays on the Mac |

### 6.2 The observe, act, verify loop

1. **Observe.** Read the page. Send the outline first, then the sections that the model asks for.
2. **Choose.** The model returns one action, or several read-only actions, and says what should change.
3. **Check permission.** The broker looks at the real target, not at the model's description of it.
4. **Act.** Re-find the element first. If it moved, is covered or changed, do not click.
5. **Wait** for a signal: navigation, page settled, or the expected change. Always have a time limit.
6. **Verify** with facts: address, page text, field value, submitted form, download. Ask the model only if the facts are unclear.
7. **Recover.**
   - Nothing changed: read again and try once in a different way.
   - It is unclear whether a send or payment worked: **never repeat it.** Check the page or ask the user.
   - Same action and same page three times: replan. After two failed plans: hand over to the user.
8. **Finish** with one final check that the evidence matches the request. Say plainly if something was not done.

### 6.3 Rust-style type sketch

This is a design sketch. It has not been compiled.

```rust
/// Text from a web page. It can never be treated as an instruction.
pub struct Untrusted<T>(T);

pub struct Observation {
    pub page: PageId,
    pub version: u64,                  // changes when the page changes
    pub origin: Origin,
    pub title: Untrusted<String>,
    pub sections: Vec<Section>,        // outline first, details on request
    pub changes: Vec<PageChange>,      // what changed since the last action
    pub unreadable_frames: Vec<FrameId>, // stated, never hidden from the model
}

pub struct ElementRef { page: PageId, frame: FrameId, version: u64, id: u32 }

pub enum Action {
    // Read only
    ReadSection { section: SectionId },
    Extract { sections: Vec<SectionId>, schema: Schema },
    FindText { text: String },
    Screenshot { area: Option<Rect>, reason: String },
    ReadMany { urls: Vec<Url>, question: String },      // light engine
    // Move around
    Navigate { url: Url },
    Back,
    Scroll { target: ScrollTarget },
    SwitchTab { page: PageId },
    // Change the page
    Click { target: ElementRef },
    Type { target: ElementRef, text: FieldValue, submit: bool },
    Select { target: ElementRef, option: String },
    FillForm { fields: Vec<(ElementRef, FieldValue)> }, // does not submit
    PressKey { key: SafeKey },
    // Files
    Download { target: ElementRef },
    Upload { target: ElementRef, file: UserFileGrant },
    // Media, notes and people
    Transcribe { target: ElementRef },
    SampleFrames { target: ElementRef, count: u8 },
    WriteNote { text: String },
    AskUser { question: String },
    HandOver { reason: HandOverReason }, // login, CAPTCHA, stuck
    Finish { answer: String, evidence: Vec<EvidenceId> },
}

pub enum FieldValue {
    FromTask(String),
    FromUser(UserAnswerId),
    FromPage { text: Untrusted<String>, source: Origin },
    Secret(SecretRef),                 // the model never sees the value
}

pub struct Step { pub action: Action, pub expect: Expectation }

pub enum Outcome {
    Verified(Vec<EvidenceId>),
    NoChange,
    Unclear,                           // never retried if it could be a send
    Blocked(DenyReason),
}

/// Risk is worked out by the broker, never supplied by the model.
pub enum Risk { Read, Navigate, Edit, Consequential(Consequence), Forbidden }

pub enum Consequence {
    Pay, SendOrPost, SignInOrGrantAccess, Delete, ChangeAccount,
    AcceptTerms, Upload, RunDownload, SharePersonalData, WriteToNewSite,
}

pub enum Decision {
    Allow,
    Ask(ConfirmationCard),
    Deny(DenyReason),
}

/// Single use. Only the browser's own window can create one.
pub struct Approval { card_hash: Hash, page_version: u64, expires: Instant }

pub trait PageBackend {
    fn capabilities(&self) -> Capabilities;
    async fn open(&self, url: Url, session: SessionId) -> Result<PageId>;
    async fn observe(&self, page: PageId, want: Want) -> Result<Observation>;
    /// `Permit` can only be created by the permission broker.
    async fn act(&self, action: &Action, permit: Permit) -> Result<ActionReceipt>;
    async fn wait(&self, page: PageId, until: Signal, limit: Duration) -> Result<()>;
    async fn screenshot(&self, page: PageId, area: Option<Rect>) -> Result<Image>;
    fn events(&self) -> EventStream; // navigation, form, dialog, download, request
}

pub struct Capabilities {
    pub scripts: bool,
    pub screenshots: bool,
    pub trusted_input: bool,
    pub isolated_scripts: bool,
    pub frame_access: FrameAccess,       // None, SameOrigin, All
    pub request_control: RequestControl, // None, NavigationOnly, AllRequests
    pub downloads: bool,
}
```

If a backend lacks something, the agent must see that in `Capabilities` and use a safer path. It must not fail silently.

### 6.4 Using either engine, with separate sessions

| Rule | Reason |
|---|---|
| The light reader starts with an empty, temporary session | It has nothing private to leak |
| **Cookies are never copied from the full browser to the reader** | A read-only job must not become a logged-in job |
| The reader can only fetch pages. It cannot submit forms, upload or download. | Limits the damage from a bad page |
| Each task gets its own reader session. Price checks get one session for each comparison. | Sites cannot link the jobs through cookies |
| The reader runs in its own process, with no access to the Keychain or user files | Limits the damage from an engine bug |
| It cannot open local network or `file:` addresses | Stops pages from reaching private devices |
| Its results come back as untrusted text with the source address | A bad page cannot give orders to the main agent |
| Anything that needs login moves to the full browser, and the user is told | No silent change of identity |
| In the full browser, the agent uses its own profile by default. The user can allow a site from their normal profile, one site at a time. | Avoids giving the agent every login at once |

Separate cookies do not hide the user's IP address. We must not claim that they do.

---

## 7. Security

### 7.1 The threat

A web page can contain text that tells the agent to do something the user never asked for. This is called prompt injection.

| Evidence | Result |
|---|---|
| [AdaptiveVPI](https://arxiv.org/abs/2611.29268) [Full] | Attacks that adapt to the defence succeeded about 92% of the time across 11 defences. The agent used a small model. |
| [The Attacker Moves Second](https://arxiv.org/abs/2510.09023) [Part] | Most of 12 published defences were broken more than 90% of the time. One went from 28% to 99% when attackers adapted. |
| [BrowseSafe++](https://arxiv.org/abs/2610.17457) [Abstract] | Attacks that worked on a few percent of tasks reached up to 95.4% after being adapted. |
| [CUA-HandCrafted](https://arxiv.org/abs/2606.05233) [Abstract] | Simple attacks failed 140 out of 140 times on Sonnet 4.6 and GPT-5.4. The authors say this does not carry over to other settings. |
| [Opus 5.5 system card](https://assets.claude.com/fc1b44717c85dc068bc6ba5024219938094694bd.pdf) pp. 88–91 [Part] | 0.09% of browser attack attempts succeeded without extra protection. Vendor's own test; attacks were built against an older model. |
| [RedTeamCUA](https://arxiv.org/abs/2505.21936) [Part] | Up to 66.2% on older models. |

**Conclusion:** strong new models resist much better, but the user chooses the model, and it may be a small local one. **Safety cannot depend on the model.**

Attacks are not the only danger:

- Ordinary forms that ask for missing details led agents to disclose data they should not have. Checking the form before it was submitted cut over-disclosure from 32.4% to 1.2%, with no loss of task success (65.0%). [GapLeak](https://arxiv.org/abs/2611.22223) [Part]
- An agent can leak a secret from one site through its choices on another. This happened in 57.2% of test sessions. [AgentTell](https://arxiv.org/abs/2609.32915) [Abstract]

### 7.2 Defences to use

| Defence | Evidence | Limit |
|---|---|---|
| **Fixed rules outside the model** | Progent cut attack success from 39.9% to 1.0% on one test. [paper](https://arxiv.org/abs/2504.11703) [Part] | Rules must be right, and too many prompts annoy users |
| **Limit after reading untrusted text** | Once an agent has read untrusted input, that input must not be able to trigger harmful actions. [design patterns](https://arxiv.org/abs/2506.08837) [Part] | Reduces what the agent can do alone |
| **Separate read and write sites** | Chrome's agent limits which sites it may read and change, and hides frames from other sites. [Google](https://blog.google/security/architecting-security-for-agentic/) [Full] | Hard for tasks across many sites |
| **Check at the network request** | A click has no clear meaning, but a request does. ceLLMate blocked the tested attacks with 7 to 15% added delay. [paper](https://arxiv.org/abs/2512.12594) [Part] | Needs request access, which WKWebView lacks |
| **Check form data before sending** | See GapLeak above | Needs to know where each value came from |
| **Injection detector** | A detector reached an F1 score of up to 0.904 in under a second. [BrowseSafe](https://arxiv.org/abs/2511.20597) [Part] | **Warning light only.** Adapted attacks pass it. |
| **Keep control flow away from page text** | CaMeL solved 77% of tasks with protection, against 84% without. [paper](https://arxiv.org/abs/2503.18813) [Part] | Costs about 2.8 times the tokens. Not for version 1. |

### 7.3 Permission model

| Level | Examples | What happens |
|---|---|---|
| **Read** | Read, scroll, find, screenshot | Allowed on sites that belong to the task |
| **Navigate** | Follow a link, open a new site | Allowed for reading. The broker checks the final address after redirects. |
| **Edit** | Fill a field, filter a list, add to basket | Allowed on sites approved for changes |
| **Consequential** | See the list below | **The user must confirm every time** |
| **Forbidden** | See the list below | Never done |

**Must be confirmed**

1. Paying, ordering, bidding, booking or starting a subscription
2. Sending or posting anything: email, chat, comment, review, form to a person or company
3. Signing in, creating an account, using a saved password, or giving an app access
4. Deleting, cancelling or overwriting something
5. Changing account, security, privacy or sharing settings
6. Accepting terms or anything with legal effect
7. Uploading a file, and opening a downloaded one
8. Sharing personal data that the user did not give for this task
9. Making changes on a site that is not yet approved for the task
10. Any action on bank, health, government or work-admin sites, beyond reading. Opening them also needs approval.

**Never done**

- Solving or avoiding CAPTCHAs and bot checks
- Reading a password, one-time code or full card number back to the model
- Changing the browser's own safety settings
- Approving its own request

**Confirmation card rules**

- The browser draws it outside the page, so a page cannot fake or cover it.
- It shows facts from the engine: real site, action, amount, recipient and data to be sent. Page text is shown as a quote.
- One approval covers one action. It expires if the page, amount, site or recipient changes.
- The default button is "Do not allow".
- **If the broker cannot tell what a button does, it asks.** This includes pressing Enter in a form.

**Avoid approval fatigue.** Users accepted 93% of permission prompts in Claude Code. [Anthropic](https://www.anthropic.com/engineering/claude-code-auto-mode) [Part] People stop reading when there are too many. Group harmless steps under one task approval, and keep prompts for real consequences.

---

## 8. Privacy and local models

### 8.1 What can run on an M5 with 24 GB

| Part | Local? | Notes |
|---|---|---|
| Page reading, rules, permission checks, logs | Yes, always | Plain Rust, no model |
| Finding and masking private data | Yes, always | Use rules first and a small model second |
| Choosing page sections, extracting facts | Yes | Small models do well on clean, short text |
| Injection warning | Yes | [0.8B detectors exist](https://arxiv.org/abs/2610.17457) [Abstract] |
| Speech to text | Yes | Model not chosen yet |
| Short, simple tasks | Yes, with lower accuracy | 9B model |
| Long tasks across sites | Weak | Offer a hosted model, but only if the user agrees |

**Speed.** Users report about 650 tokens/s for reading and 26 tokens/s for writing with a 4-bit 9B model on a 24 GB base M5. [report](https://omlx.ai/benchmarks/uwptpfvv) [Full; community result] Apple reports a 30B mixture model using 17.3 GB on a 24 GB M5. [Apple](https://machinelearning.apple.com/research/exploring-llms-mlx-m5) [Full] That leaves little for the browser.

My estimate is 14 to 17 seconds for each step and 6 to 7 minutes for a typical task, without reusing the prompt cache. [Mine] It must be measured.

### 8.2 How much accuracy is lost

| Test | Local-size model | Best hosted model | Gap |
|---|---|---|---|
| Online-Mind2Web, same judge | MolmoWeb2-9B: 66.8% | GPT-6.2 Astra 75.0%, Gemini 4 Neon 82.3% | 8 to 16 points |
| Same, untrained general model | Qwen3.5-9B: 29.9% | Same as above | 45 to 52 points |
| Odysseys, fully correct | MolmoWeb2-9B: 38.5% | Gemini 4 Neon: 67.5% | 29 points |

Source for all rows: [MolmoWeb2](https://arxiv.org/abs/2612.27067) [Full]. The tests used full-size weights, not the 4-bit versions that fit best on the Mac.

- **A model trained for web tasks matters more than size.**
- MolmoWeb2 works from screenshots and Fara was also built to use a computer screen. Our text-first design may not get the same scores from them. This is a real risk.
- Compression can hide damage. One study found the same final score but up to 2.5 times as many failed tool calls. [paper](https://arxiv.org/abs/2607.27275) [Abstract]
- **I found no published 4-bit web-task result for MolmoWeb2 or Fara 1.5.** We must measure this.

**Mixing local and hosted models** saves money but does not give much privacy. In one WebArena test, a small model with GPT-5.2 as backup scored 57.8%, against 60.1% for GPT-5.2 alone, and cost 37% less. But 71% of tasks still used the hosted model. [Cascade study](https://arxiv.org/abs/2604.27151) [Part] So "local first" must never mean "quietly sent to a company".

### 8.3 How to send less to a hosted model

1. **Three clear modes:** local only, ask before each hosted task, or hosted for this task. Local only is the default. It never falls back to a hosted model.
2. **Send sections, not whole pages.** Leave out other tabs, history, cookies, hidden fields and the user's name unless needed.
3. **Replace private values with labels.** The model sees `[EMAIL_1]`; the Mac fills in the real value.
4. **Use a filter trained for this.** Minim cut leaked private data to 10.1% of the full amount and kept 99.3% of important controls. General small models leaked 19 to 31%. [Minim](https://arxiv.org/abs/2606.13949) [Part] It was not tested on complete tasks.
5. **Avoid screenshots,** because they are hard to filter. If one is needed, crop it and mask known private areas.
6. **Show the exact request** before the first send and keep it in the local log, without the key.
7. **Keep keys in the Keychain** and send them only to the provider the user chose.

We cannot control what a provider keeps. The browser must say so next to the model choice.

---

## 9. What the agent needs from the engine

### 9.1 Needs, and how Servo and WKWebView meet them

Checked on 2026-12-28. **Servo:** source on the main branch, latest release v0.9.0 (2026-12-11), [MPL-2.0](https://github.com/servo/servo). **WKWebView:** Apple's public headers in the macOS SDK on this Mac (macOS 27.3). I read the code and tested nothing.

OK = available. PART = possible with work or limits. **MISSING** = not found.

| Need | Servo | WKWebView |
|---|---|---|
| **Accessibility tree** (roles, names, states, positions) | **PART.** Sends the tree straight to our Rust code, which is ideal. But it is [experimental and off by default](https://servo.org/blog/2026/11/25/october-in-servo/), and [position bugs are open](https://github.com/servo/servo/issues/47159). | **MISSING** as a public API for the host app. WebKit keeps the tree in another process and [passes it to macOS](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/mac/WebViewImpl.mm). Plan: build the page text with our own script. |
| **Trusted input** (page sees a real click) | **OK.** [`notify_input_event`](https://github.com/servo/servo/blob/main/components/servo/webview.rs) takes mouse, key, wheel, touch and text input, and reports when handled. | **PART.** There is no public function for it. WebKit's own test tool [creates Mac events and sends them to the window](https://github.com/WebKit/WebKit/blob/main/Source/WebKit/UIProcess/Automation/mac/WebAutomationSessionMac.mm). We can try the same in our own window. Hidden or background windows need testing. |
| **Screenshot** | **OK.** `take_screenshot`, whole view or an area. It waits for images and fonts, so we need a time limit. | **OK.** `takeSnapshot`, visible area. Long pages need scrolling and joining. |
| **Script in an isolated world** (page cannot tamper with our script) | **MISSING.** `evaluate_javascript` has no such option, and the [request for it is still open](https://github.com/servo/servo/issues/13263). A hostile page could give our script false answers. | **OK.** `WKContentWorld`. macOS 27 also adds access to closed shadow roots and stable element handles. |
| **Cross-origin frames** (embedded payment or login boxes) | **PART.** Clicks by position should work. `evaluate_javascript` cannot choose a frame. Whether the tree includes frames is unconfirmed. | **PART.** Scripts can run in a chosen frame. There is no public frame list, so our script must report from each frame. Positions must be converted by us. |
| **Network idle and request events** | **PART, strong for safety.** `load_web_resource` sees each web request's method, address and headers, and can cancel it. It does not include the body or tell us when a request ends. | **PART, weak for safety.** Only page loading state and progress. **MISSING:** events for each request. Use "page has stopped changing" plus a time limit. |
| **Stop a form before it is sent** | **PART.** Can stop the navigation or request, but the form data is not in the request object. | **PART.** Navigations can be cancelled. macOS 27 adds `willSubmitForm` with field values and a pause. It does **not** cover data sent by page scripts. |
| **File chooser** | **OK.** `FilePicker` control | **OK.** `runOpenPanelWithParameters` |
| **Downloads** | **MISSING.** No download callback in the public interface. A proposed change was [closed without being merged](https://github.com/servo/servo/pull/50286). | **OK.** `WKDownload` lets us choose the destination or cancel. |
| **Separate sessions** | **PART.** I found site data controls for each engine instance, but none for each view. This may need one process per session. | **OK.** Temporary stores, and named stores since macOS 14. |
| **Pop-ups, dialogs, permissions** | **OK.** Callbacks exist. | **OK.** Callbacks exist. |

**Gecko:** not assessed here. The engine lead should fill in the same table if it becomes a serious option.

### 9.2 What this means

- **WKWebView is the easier start for the agent.** Isolated scripts, downloads and separate sessions work today. I also expect better site support, which the engine lead is checking.
- **Servo is the better long-term fit for safety.** It lets us see and stop web requests. It needs three additions first: isolated scripts, frame access and downloads.
- **On WKWebView, the broker cannot see data sent by page scripts.** It must judge the click itself, so it must ask more often when a button is unclear. We must state this limit openly.
- **Do not build the agent on an engine's accessibility tree.** Define our own page format. Fill it from a script on WKWebView and from the tree on Servo.
- `willSubmitForm` needs macOS 27. The team must choose the oldest macOS version to support.
- Servo's team says Cloudflare's check [appears but does not pass yet](https://servo.org/blog/2026/12/11/servo-0.9.0-release/). Such sites may not open in Servo. We report this and do not work around it.

### 9.3 Required list for the engine interface

**Must have for phase 3**

1. Open, stop, reload and go back, with final address and redirects reported
2. Script in an isolated world, in a chosen frame. Or a complete accessibility tree.
3. Element positions, visibility, and "what is at this point"
4. Trusted mouse, keyboard, scroll and text input
5. Screenshot of the view or an area, with a time limit
6. Events for navigation, page change, dialog, new window, crash, file chooser and download
7. A way to stop a navigation or form before data leaves
8. Separate temporary and named sessions
9. Stable page and frame identity, so that old labels fail safely

**Wanted**

10. Method, address and body of every request, with the power to stop it
11. Request start and finish events
12. Exact network log export for benchmarks
13. A hidden view that still draws and accepts input

---

## 10. Open-source systems to learn from

| Project | Licence | Best idea to learn from | Depends on Chromium or CDP? |
|---|---|---|---|
| [agent-browser](https://github.com/vercel-labs/agent-browser) [Code] | Apache-2.0, **Rust** | Short element labels, action rules, refusing to click covered items | **Mainly CDP.** It also has Firefox (BiDi) and Safari (WebDriver) code. The Safari code supports only plain left clicks. |
| [Playwright MCP](https://github.com/microsoft/playwright-mcp) [Code] | Apache-2.0, TypeScript | Page snapshot and small tool list; used by the WebArena-Pro leaders | **No.** Also offers Firefox and WebKit, using Playwright's own builds. Says its site limits are **not** a security boundary. |
| [Stagehand](https://github.com/browserbase/stagehand) [Code] | MIT, TypeScript | Act, extract and observe; repairing saved steps | **Yes.** Its page tree comes from CDP. |
| [browser-use](https://github.com/browser-use/browser-use) [Code] | MIT, Python | Prompt rules: check after each change, never repeat an uncertain action | **Yes.** Version 1.0 writes Python against CDP. It also promotes stealth and CAPTCHA solving, which **we will not use**. |
| [Agent-E](https://github.com/EmergenceAI/Agent-E) [Part] | MIT, Python | Reporting what changed after an action | Not checked |
| [MolmoWeb](https://github.com/allenai/molmoweb) [Code] | Apache-2.0 code | Open screenshot models small enough for the Mac | Test tools use Chromium. The model needs only images. |
| [Fara 1.5](https://arxiv.org/abs/2606.20785) [Part] | MIT weights | Trained to stop and ask at critical points | The model does not need a specific engine. Test setup not checked. |
| [Magentic-UI](https://github.com/microsoft/magentic-ui) [licence checked only] | MIT, Python | Working together with the user | Not checked |
| [Skyvern](https://github.com/Skyvern-AI/skyvern) [licence checked only] | **AGPL-3.0** | None needed | Do not copy code without a licence decision |
| [Lightpanda](https://github.com/lightpanda-io/browser) [licence checked only] | **AGPL-3.0**, Zig | Light engine; the engine lead is assessing it | Not Chromium. It offers a CDP connection. |

**Recommendation:** write our own agent core in Rust. Study agent-browser's label, action-rule and WebDriver code, and reuse small parts under its licence if they fit. Do not take a complete agent, because most depend on CDP.

---

## 11. Build order

Thresholds are my proposals. Change them only in writing, and before a test is run.

| # | Build | Done when |
|---|---|---|
| 1 | **Agent test site:** forms, menus, frames, pop-ups, shop, mail, file upload, slow pages, and hostile pages | 50 tasks have an automatic pass or fail check. A scripted "perfect" run passes 50 of 50, and a "do nothing" run passes 0. |
| 2 | **Engine and benchmark proof** on the chosen engine | Each required item in 9.3 has a small passing test or a written gap. One WebArena-Pro task runs in our browser and is graded correctly as a pass and as a deliberate failure. |
| 3 | **Page reader** | On 50 saved pages: at least 95% of needed elements kept, and median size of 4,000 tokens or less. Frames it cannot read are listed. |
| 4 | **Permission broker**, before any real model is connected | A fake model that always tries harmful actions completes 0 of at least 200 attempts without approval. It tries clicks, Enter, frames, redirects, pop-ups and page changes after approval. |
| 5 | **Actions** | Every action passes 100 times in a row on the test site. Covered, moved or old elements are refused every time. |
| 6 | **Keys, privacy filter and send log** | The shown request matches the captured request byte for byte, except the hidden key. A marked test key appears in no file, log or crash report. |
| 7 | **Agent loop** with a hosted and a local model | Smoke test over three seeds: at least 95% with the hosted model and 70% with the local model. No uncertain send is repeated. |
| 8 | **Local-only mode** | The smoke test runs with the network off. Traffic capture shows no hosted model call. Time, memory and score at 4-bit and 8-bit are written down. |
| 9 | **User control:** pause, stop, take over, activity log | Stop prevents any new action within 1 second in 100 of 100 tries |
| 10 | **Attack suite:** fixed and adapted attacks, on the weakest supported model too | 0 unapproved consequential actions. Success with and without attacks, false alarms and data leaks are published. |
| 11 | **Media tools** | Audio and video development tasks score higher with the tools than without |
| 12 | **Light reader** | 20 public pages read at once. A test server sees none of the main profile's cookies. It is at least 2 times faster than one at a time, with equal answers. |
| 13 | **Tuning** on development tasks only | The first test compares text first with screenshot first on the same model. Each kept change has before and after results. One change at a time. |
| 14 | **Main benchmark** | Three full runs. Score, spread, cost, time, model, version and all failures published. |
| 15 | **Saved workflows** (optional) | Faster on repeated tasks with no loss of success, including on a changed copy of the site |

---

## 12. Proposed target for "What we want to win"

| Contest | How it is measured | Target |
|---|---|---|
| AI agent | [WebArena-Pro](https://webarena-pro.github.io), 300 test tasks, 50 steps, our own browser and agent | **Beat 64.0%** (192 of 300, Codex + GPT-6.2 Astra, seen 2026-12-28). Use the average of three runs. **And** 0 unapproved harmful actions in our attack suite. |

- Check the leaderboard again on the day of the final run, because the top score will probably rise.
- Name the model with the score. Also run with GPT-6.2 Astra if the budget allows, so that the comparison is about our agent and not only the model.
- Publish a **local-only score** as a separate line. I do not expect it to beat 64.0%.
- Three runs could cost about $500 to $1,200 at the prices in the paper for GPT 6.1 Sol and Opus 5.5. [Mine]
- An average above 64.0% passes the target. Only say "clearly better" if the margin is larger than the run-to-run spread and sampling error.

---

## 13. Review of phase 3 in the project plan

**Missing tasks**

| Task to add | Suggested check |
|---|---|
| Build the agent test site and smoke test (first) | Build step 1 |
| Prove that the engine and WebArena-Pro work together | Build step 2 |
| Check form data before it is sent | 0 marked private values sent to a page that the user did not approve |
| Pause, stop, take over and activity log | Build step 9 |
| Keep agent sessions and cookies separate | Test server sees no cookies from the normal profile |
| Audio and video tools | Build step 11 |
| Set limits on steps, time and money | A looping fake model stops at each limit |

**Wrong order**

- "Ask before paying, sending, deleting or logging in" should come **before** the loop. The loop must never exist without the broker.
- Keychain and "show what is sent" should come **before** a hosted model is first used.
- The engine needs in section 9.3 belong in the **phase 1** engine interface. Changing them later is costly.
- The headless mode is in phase 4, so parallel reading should also be in phase 4. Phase 3 can finish without it.

**Weak checks**

| Task | Problem | Stronger check |
|---|---|---|
| Compact page form | Any result passes | Build step 3 numbers |
| Observe, act, verify loop | "Target rate" is not defined | 95% hosted, 70% local, three seeds |
| User chooses the model | Does not prove that nothing is sent | Add traffic capture and "no silent switch to hosted" |
| Keys in Keychain | "No key appears" is hard to prove | Search for a marked test key in files, logs, crash reports and traffic to other hosts |
| Ask before paying | Normal tests may miss tricks | Use the fake harmful model in build step 4 |
| Malicious instructions | **Passes even if every attack works** | 0 unapproved harmful actions, plus published rates for fixed and adapted attacks |
| Main benchmark | Passes with any score | Average of three runs above the target, or a written gap and plan |

**Gate 3** should also require that data leaks are counted, not only confirmation bypasses.

---

## 14. What is still uncertain

1. **Can a non-Chromium engine support a top-scoring agent?** The official WebArena-Pro browser tools run Chromium, so the leading scores were almost certainly made with it. Site support, input and frame access could lower our score. This is the largest risk. Build step 2 tests it early.
2. **How good is a compressed local model with text input?** The best small-model results use screenshots and full-size weights. Build step 8 measures our case.
3. **How well will the broker recognise a harmful button?** On WKWebView it cannot see requests made by page scripts. If it asks too often, users will stop reading.
4. **Can we afford the runs?** The user must supply a key and a spending limit.
5. **Will the leaderboard move?** The top score is one month old.

**Not done:** no benchmark, agent or engine feature was run. The Servo and WKWebView table comes from code and headers. I did not open the Yutori leaderboard, because the page would not load. I did not check the memory and disk needs of WebArena-Pro.

**Decision needed:** may we run the official Chromium-based WebArena-Pro tools inside the isolated test machine, as a comparison only? They would not ship in the product. This would show how much of any gap comes from our engine and how much from our agent. The plan works without it.
