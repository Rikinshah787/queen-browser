# Launch options

Start the program inside the app, for example:

```sh
"target/bundle/Queen Browser.app/Contents/MacOS/queen-browser" \
  --temporary-session --window-size=1440,900 --report-ready http://127.0.0.1:8080/
```

| Option | Effect |
|---|---|
| `ADDRESS ...` | One tab for each address, with the first in front. Same rules as the address bar: `http`, `https` and `about:blank` only. Words are not searched here |
| `--temporary-session` | Cookies and site data stay in memory and are gone when the app quits. Nothing is shared with the normal session |
| `--window-size=WIDTH,HEIGHT` | Size of the whole window in points, including the title bar, tabs and toolbar. 300 to 10000 each. macOS makes it smaller if it does not fit on the screen |
| `--proxy=HOST:PORT` | Loads all pages through this HTTP proxy, also in private tabs and without a window. If it does not answer, nothing loads. A proxy with a password is not supported. Two things go around it: `localhost` and `127.0.0.1`, and what macOS itself asks for, such as a check of a certificate |
| `--report-ready` | Prints one line, `{"event":"window-ready"}`, when the window is on screen and drawn. It does not wait for the page |
| `--version`, `--help` | Print and quit |

## Without a window

`--headless` opens each address, prints one line of JSON for it, and ends. The exit code is 0 if every page worked, otherwise 1.

```sh
queen-browser --headless --at-once=8 --script='return document.title' https://example.com https://example.org
```

| Option | Effect |
|---|---|
| `--script=CODE` | The body of an async function that runs in each page when it has loaded. What it returns is `result`. The default returns the text of the page |
| `--pictures=FOLDER` | Saves the visible part of each page as `1.png`, `2.png` and so on, in the order of the addresses |
| `--at-once=NUMBER` | Pages that are open at the same time, 1 to 64. The default is 4 |
| `--window-size=WIDTH,HEIGHT` | Size of the page. The default is 1280,800 |

- A line has `address`, `final` (the address after redirects), `title`, `ms`, and either `result` or `error`. Lines come in the order in which the pages finish.
- The session is always temporary. All addresses of one command share its cookies.
- The script can read and change the document, but cannot see the variables of the page's own scripts. If the page goes on to another one while it loads, or as soon as it has loaded, the script runs in that one. If it does so later, the script runs in the first one.
- A page has 30 seconds for each step. An error page such as "404" is a result, not an error.
- Questions of a page are cancelled, and its new windows are closed.
- An invisible window holds the pages, because WebKit slows down pages without one. It takes no clicks and no focus. So someone must be logged in on the Mac, and pages may run slowly while the screen is locked.

## For AI tools

`--mcp` lets AI tools such as Claude Code use the browser. An address after it is a site that you trust. [All about it](mcp.md).

## All options

Anything else is refused with exit code 2 before a window opens.

- **SIGTERM** ends the app normally, with exit code 0. A second SIGTERM ends it at once.
- **A second copy** can run next to an open one. Only one copy can use the normal session. Others get a temporary session and say so in the window.
- **These options do not** open a port, turn off a protection or enable developer tools. No site gets special handling. The benchmarked app is the app that users get.

`crates/queen-app/tests/bundle.rs` tests everything on this page with the finished release app, except the exact window size and the second SIGTERM. `crates/queen-app/tests/headless.rs` tests the part without a window.
