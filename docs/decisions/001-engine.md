# Decision 001: Web engine

- **Date:** 2026-12-28
- **Status:** accepted
- **Decided by:** team lead, within the user's rules: Rust, macOS first, no Chromium

## Decision

1. The main engine is **the WebKit that ships with macOS** (WKWebView), called from Rust.
2. All of our code talks to **our own engine interface**, never to WebKit directly, so the engine can be replaced.
3. **Servo** is kept as an experiment behind the same interface. It is not offered to users yet.
4. The browser does **not** get a second lightweight engine.

## Why

Tested on this Mac. Details are in [the engine report](../research/01-engine.md).

| | WebKit | Servo 0.9.0 |
|---|---|---|
| 20 popular sites | All opened | 3 failed, 2 badly damaged, 15 readable with flaws |
| Protection from hostile pages (sandbox) | Yes, Apple's (not attacked or tested by us) | None on Apple Silicon |
| Tracker request types blocked | 26 of 27 with a block list, 27 with a small script added | Requests can be stopped, but redirects to trackers got through |
| Speedometer 3.1, on battery, provisional | 53.7 ± 13 | 20.2 ± 2.1 |
| Written in Rust | No | Yes |

The missing sandbox decides it. People will open hostile pages, and without a sandbox a bug in the engine could reach their files.

## What we give up

- We cannot see each request, so the blocked count on a page may have to be an estimate.
- Apple offers no public settings for canvas, audio or font fingerprinting.
- Security fixes arrive only with Apple's updates.
- The engine is not written in Rust and is led by Apple. Our own code is Rust.
- The browser cannot enter the Linux automation benchmark, because WKWebView runs only on Apple systems.
- On Windows, the `wry` library uses WebView2, which is Chromium. A Windows version needs a new engine decision.

## How the reports agree

| Topic | Agent lead | Privacy lead | Engine lead | Settled as |
|---|---|---|---|---|
| First engine | WebKit is the easier start | WebKit for v0.1 | WebKit | WebKit |
| Long term | Servo is the better fit | Own WebKit build or Servo | Servo as an experiment | Keep the interface replaceable and review as below |
| Second light engine | Useful for reading many pages | Not covered | No: none has a full page sandbox | No. The agent reads many pages in separate WebKit sessions |

## What would change this decision

Review it if any of these happens:

- Servo has a working sandbox on Apple Silicon **and** opens at least 19 of the same 20 sites correctly.
- Apple removes or restricts something that we depend on.
- We cannot reach the version 1.0 privacy target on Apple's build. In that case, first estimate the cost of building and patching our own WebKit.
