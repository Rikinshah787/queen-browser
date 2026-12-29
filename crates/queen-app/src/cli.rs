// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Command line options. They are documented in `docs/launch-options.md`.
//!
//! None of them opens a port, turns off a protection or changes how pages load.

use std::path::PathBuf;

use queen_engine::WebAddress;

use crate::address::{self, Input};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub temporary_session: bool,
    /// Print one line when the window is on screen.
    pub report_ready: bool,
    /// Width and height of the whole window, in points.
    pub window_size: Option<(f64, f64)>,
    pub addresses: Vec<WebAddress>,
    pub headless: bool,
    /// What `--headless` runs in each page.
    pub script: Option<String>,
    /// Where `--headless` saves a picture of each page.
    pub pictures: Option<PathBuf>,
    pub at_once: Option<usize>,
    /// Lets another program use the browser. The addresses are sites that the user trusts.
    pub mcp: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Parsed {
    Run(Options),
    Help,
    Version,
}

pub const HELP: &str = "\
Usage: queen-browser [options] [address ...]

Each address opens in its own tab, with the first one in front.
Only http, https and about:blank addresses are accepted.

  --temporary-session          Keep nothing on disk, and share nothing with the normal session
  --window-size=WIDTH,HEIGHT   Size of the window in points, for example 1440,900
  --report-ready               Print {\"event\":\"window-ready\"} when the window can be used
  --version                    Print the version
  --help                       Print this text

Without a window, always in a temporary session:
  --headless                   Print one line of JSON for each address, then end
  --script=CODE                What to return from each page. The default is its text:
                               return document.body.innerText
  --pictures=FOLDER            Also save a picture of each page: 1.png, 2.png and so on
  --at-once=NUMBER             How many pages to open at the same time, 1 to 64. Default: 4

For AI tools, also without a window and in a temporary session:
  --mcp                        Speak the Model Context Protocol on standard input and output.
                               Addresses after it are sites where ordinary steps need no OK
";

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Parsed, String> {
    let mut options = Options::default();
    for arg in args {
        match arg.as_str() {
            "--help" => return Ok(Parsed::Help),
            "--version" => return Ok(Parsed::Version),
            "--temporary-session" => options.temporary_session = true,
            "--report-ready" => options.report_ready = true,
            "--headless" => options.headless = true,
            "--mcp" => options.mcp = true,
            _ => {
                if let Some(size) = arg.strip_prefix("--window-size=") {
                    options.window_size = Some(window_size(size)?);
                } else if let Some(code) = arg.strip_prefix("--script=") {
                    options.script = Some(code.into());
                } else if let Some(folder) = arg.strip_prefix("--pictures=") {
                    options.pictures = Some(folder.into());
                } else if let Some(number) = arg.strip_prefix("--at-once=") {
                    let number = number.parse().ok().filter(|n| (1..=64).contains(n));
                    options.at_once = Some(number.ok_or("--at-once needs a number from 1 to 64")?);
                } else if arg.starts_with('-') {
                    return Err(format!("unknown option {arg:?}"));
                } else {
                    options.addresses.push(address(&arg)?);
                }
            }
        }
    }
    let only = options.script.is_some() || options.pictures.is_some() || options.at_once.is_some();
    if options.headless && options.addresses.is_empty() {
        return Err("--headless needs an address".into());
    }
    if options.headless && options.mcp {
        return Err("--headless and --mcp do not go together".into());
    }
    if only && !options.headless {
        return Err("--script, --pictures and --at-once need --headless".into());
    }
    Ok(Parsed::Run(options))
}

fn window_size(text: &str) -> Result<(f64, f64), String> {
    let wrong = || format!("--window-size needs two numbers from 300 to 10000, not {text:?}");
    let (width, height) = text.split_once(',').ok_or_else(wrong)?;
    let number = |text: &str| text.parse::<u16>().ok().filter(|n| (300..=10_000).contains(n));
    match (number(width), number(height)) {
        (Some(width), Some(height)) => Ok((width.into(), height.into())),
        _ => Err(wrong()),
    }
}

/// The same rules as the address bar, but without searching.
pub(crate) fn address(text: &str) -> Result<WebAddress, String> {
    match address::parse(text) {
        Input::Address(address) => Ok(address),
        Input::Refused(reason) => Err(format!("{text:?}: {reason}")),
        Input::Search(_) | Input::Empty => Err(format!("{text:?} is not a web address")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Parsed, String> {
        parse(args.iter().map(|a| (*a).to_owned()))
    }

    #[test]
    fn harness_command() {
        let parsed = run(&[
            "--temporary-session",
            "--window-size=1440,900",
            "http://127.0.0.1:8080/a",
            "example.com",
        ]);
        let Ok(Parsed::Run(options)) = parsed else { panic!("{parsed:?}") };
        assert!(options.temporary_session && !options.report_ready);
        assert_eq!(options.window_size, Some((1440.0, 900.0)));
        let addresses: Vec<_> = options.addresses.iter().map(WebAddress::as_str).collect();
        assert_eq!(addresses, ["http://127.0.0.1:8080/a", "https://example.com/"]);
    }

    #[test]
    fn mistakes_are_errors() {
        for arg in [
            "--remote-debugging-port=9222",
            "--temporary",
            "-x",
            "-WebKitDeveloperExtras",
            "--window-size=0,0",
            "--window-size=1440",
            "--window-size=a,b",
            "--window-size=1e9,900",
            "--headless",
            "--script=return 1",
            "--at-once=0",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "two words",
            "word",
            "",
        ] {
            assert!(run(&[arg]).is_err(), "{arg}");
        }
    }

    #[test]
    fn mcp_takes_sites_to_trust() {
        let Ok(Parsed::Run(options)) = run(&["--mcp", "example.com"]) else { panic!() };
        assert!(options.mcp && options.addresses.len() == 1);
        assert!(run(&["--mcp"]).is_ok() && run(&["--mcp", "--headless", "example.com"]).is_err());
    }

    #[test]
    fn no_arguments() {
        assert_eq!(run(&[]), Ok(Parsed::Run(Options::default())));
        assert_eq!(run(&["--help"]), Ok(Parsed::Help));
    }
}
