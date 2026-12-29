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
| `--report-ready` | Prints one line, `{"event":"window-ready"}`, when the window is on screen and drawn. It does not wait for the page |
| `--version`, `--help` | Print and quit |

Anything else is refused with exit code 2 before a window opens.

- **SIGTERM** ends the app normally, with exit code 0. A second SIGTERM ends it at once.
- **A second copy** can run next to an open one. Only one copy can use the normal session. Others get a temporary session and say so in the window.
- **These options do not** open a port, turn off a protection, enable developer tools or change how pages load. No site gets special handling. The benchmarked app is the app that users get.

`crates/queen-app/tests/bundle.rs` tests everything on this page with the finished release app, except the exact window size and the second SIGTERM.
