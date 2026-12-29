# For AI tools (MCP)

AI tools such as Claude Code can use this browser. Start it with `--mcp`, and it speaks the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output. It opens no port, shows no window and keeps nothing.

## Add it

For Claude Code:

```sh
claude mcp add queen -- "/Applications/Queen Browser.app/Contents/MacOS/queen-browser" --mcp
```

Many other tools read a JSON file like this:

```json
{
  "mcpServers": {
    "queen": {
      "command": "/Applications/Queen Browser.app/Contents/MacOS/queen-browser",
      "args": ["--mcp"]
    }
  }
}
```

Use the place where your copy of the app is.

## What the AI can do

| Tool | Effect |
|---|---|
| `open` | Opens an address. The answer is the text of the page and a numbered list of its links, buttons and fields |
| `search` | Searches the web with DuckDuckGo |
| `look` | Reads the page again, or another part of a long one |
| `click` | Presses a link, a button or a checkbox |
| `type` | Writes into a field, or chooses a value of a list |
| `scroll`, `back` | What they say |
| `picture` | A picture of the visible part of the page |

An answer has at most 60 elements and 8,000 characters of text. Up to 8 pages stay open.

## What needs your OK

The same rules decide for these tools and for the assistant in the window. They are ordinary code, not a request to a model, so a web page cannot talk the browser out of them.

| Step | Your OK |
|---|---|
| Reading, scrolling, opening links | Not needed |
| Typing, and ordinary buttons | Once for each site |
| Buttons that sound like paying, ordering, sending, deleting, signing in or out, accepting, sharing or downloading. Buttons without a clear name, also `Yes` and `OK`. All buttons on a page with a password or card field | Every time |
| Sending a form to another site | Every time |
| Opening an address or searching for words that the AI wrote after it has read a page. They could carry what it read. Not asked: a link of an open page, and a site that you named at the start | Every time |
| Passwords, codes, card numbers, choosing files. Addresses of your home network or this Mac, such as `192.168.0.1` | Never |

The browser sends the question, and your AI tool shows it to you. If the tool cannot do that, the answer is no.

To test your own site, name it. The AI can then open it, also on this Mac, and use its ordinary buttons without a question. Serious steps still need your OK:

```sh
queen-browser --mcp http://localhost:3000
```

## What you should know

- **The text of the pages goes to the AI of your tool**, with the values of the fields. If that AI runs at a company, the company gets them. Fields for passwords, codes and cards are left out.
- **Nobody is logged in.** The session is always temporary and has nothing from your normal session.
- **The browser cannot see who says yes.** It trusts your AI tool to ask you. Do not let the tool answer for you.
- **The rules can miss something.** They know the usual words of 18 languages, but a page can give a button a wrong name.
- **An OK is for one button with this name on this page.** The rest of the page, such as a price, can change before you answer.
- **A site that you name at the start is trusted.** The AI can open any address there, also with words that it has read on other pages.
- **A public name can lead into your home network.** The browser does not notice that yet.
- **A page can put something on your clipboard** when one of its buttons is pressed, as in every browser.
- **Some things do not work:** elements inside frames, and sites that take only a real mouse. Of very long pages, the AI gets the first 200,000 characters and the first 500 links and buttons. Files are never saved.

A press goes to exactly the element that was checked, from a script that the page cannot see. So a page cannot move another button, or a frame of another site, under the pointer. `crates/queen-app/tests/mcp.rs` tries that, and tests the tools and the questions with the real program, in the protocol versions 2025-06-18 and 2026-07-28.
