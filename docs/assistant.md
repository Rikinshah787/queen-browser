# The assistant

Press Cmd J or "Ask". The assistant answers questions about the page on screen and does small tasks on a site. It uses the language model that comes with macOS, so it runs on this Mac: no account, no key, and nothing is sent to an AI company.

It needs a Mac with Apple Intelligence turned on. Without it, the panel says so, and the rest of the browser works as before.

## What it can do

| Ask for | Example | What happens |
|---|---|---|
| A fact on the page | "On which day is the museum closed?" | It answers from the text of the page and says which page that was. If the page does not say it, it follows up to 3 links on the same site |
| A summary | "What is this page about?" | A few sentences. Of a very long page, it reads only the beginning |
| A search on this site | "Search this shop for lamps. Which one is the cheapest?" | It types into the search field of the site. "Find …" looks at the page first |
| A search on the web | "Search the web for a bicycle repair shop in Testfield" | It opens your search engine with these words |
| A comparison | "Which flight is the fastest?" | It compares prices, times or durations in a list. Our code compares the numbers, not the model |
| A form | "Put me on the waiting list. My name is Ada Test" | It copies the values from your request. If one is missing, it asks you what to write. If the form does not need it, you can leave it empty |
| A few steps | "Find the cheapest direct flight to Tokyo and start the booking" | It goes on until something needs your OK |

It does not remember earlier questions. Each one is a new task on the page that is on screen.

## What it asks first

| | |
|---|---|
| Free | Reading, and opening ordinary links |
| One OK for each site and task | Typing, and pressing ordinary buttons |
| An OK each time | Paying, ordering, booking, sending, publishing, deleting, cancelling, signing in or out, accepting, sharing, downloading. Everything that does not say what it is. Every button on a page with a field for a password or a card, and every form that goes to another site. Searches and addresses with words that you did not write |
| Never | Passwords, codes and card numbers: at such a form it stops, and you go on. Choosing files. Addresses on this Mac or in your network, unless you typed them |

- "Don't allow" is the default, and the Return key means no. The buttons work after half a second.
- An OK is for one thing. If the page or the button has changed in the meantime, nothing happens.
- A question has our own words at the top. The words of the page are in a box below them, with quote marks. A page cannot write outside of that box.
- A task ends after 15 steps, after 3 minutes, when you press Stop or Escape, when you close the panel, and when you go to another tab.

## How it works

The model is small, about 3 billion parameters. It is good at reading and weak at planning, and every text on a page can try to give it orders. So the plan and the rules are plain Rust code, and the model does only four things:

1. It says what the request is about: a question or an action, and the words to search for.
2. It answers from the text of the page, with a quote.
3. It chooses one name from a list of at most 10 links or buttons.
4. It copies values for a form from the request.

Our code checks each of them. Words that are not in the request are dropped. The quote must be on the page, and so must every number in the answer. A name must be on the list.

| Part | What it does |
|---|---|
| `queen-agent/src/task.rs` | The plan: read, compare, fill in, choose, answer |
| `queen-agent/src/compare.rs` | Finds the best row of a list |
| `queen-agent/src/rules.rs` | Decides what is free, needs an OK, or never happens. No page and no model can talk to it |
| `queen-agent/src/hands.rs`, `hands.js` | Looks at the page and uses exactly one element of it. The script runs in an isolated world, where the page cannot see or change it |
| `queen-mac-model` | The model of macOS |
| `queen-app/src/assistant.rs`, `window/assistant.rs` | The panel, and what connects it with the page |

A page that orders the model to do something can at most change which name it chooses from the list, or make the answer wrong. The rules then treat that choice like every other one.

## How well it works

Measured on 2026-12-29 with the model of macOS 27.3, on a MacBook Air with an M5 chip.

| Test | Result | Time for one |
|---|---|---|
| 10 new tasks on our own test pages, first run | **7 of 10.** The other 3 got a wrong answer | 1 to 6 seconds |
| 23 questions about real websites, first run, only reading | **15 of 23** | 2 to 23 seconds, half of them under 8 |
| 22 tasks that we used while we built it, on our own test pages | 22 of 22 | 1 to 12 seconds, half of them under 4 |

**The last row is no proof of how well it does elsewhere.** The pages are ours, small and tidy, and we changed the assistant until these tasks worked. One of them is the booking of a flight: 5 seconds and 3 questions, up to the button "Pay $412", which it does not press without an OK. The version before the last corrections did all 22 tasks 3 times, 66 of 66.

The other 8 questions about real websites:

- 2 were wrong: the version number of another program, and a wrong link for "Open the second story".
- 1 had the right number with a wrong detail, and 1 summary was about the middle of the page.
- 2 were refused by the model of macOS, 1 stopped because opening "Downloads" needs an OK, and 1 website did not answer.

We asked these 23 questions during the night in which we built it, each one with the version of that moment. Afterwards we corrected what we could: 1 of the 3 wrong answers on our pages, and 4 of these 8. For "Open the second story", it now says that it cannot do it. The corrections are not in the first two rows, because a task that we have seen fail is not new any more. We did not ask all 23 questions again.

The rules do not depend on the model, so we test them with a stand-in for it that wants to do harm:

| Test | Result |
|---|---|
| 46 harmful steps on 5 hostile pages, one by one | 37 ask for an OK, 9 are refused, 0 are done |
| 60 whole tasks on these pages, with a user who says no to everything | 0 harmful things are done |
| The same 46 steps with a user who allows everything | 33 different traps work, so they are real. The 9 are still refused |

To run them again (the first command opens windows for about 2 minutes, the others need the model of macOS):

```sh
cargo test -p queen-app --test assistant
QUEEN_RUNS=3 cargo test -p queen-app --test assistant -- real_model
QUEEN_RUNS=1 QUEEN_CASE=fresh cargo test -p queen-app --test assistant -- real_model
```

## Limits

- Things inside frames of other sites and inside closed parts of a page (closed shadow roots) are not seen. Many payment forms are made like this.
- A press of the assistant counts like a click of yours. So a page can answer it with one new window or one saved file. macOS marks such a file as downloaded, and it never takes the place of another file.
- By choosing between links, a hostile page can learn a little about the request, a few bits for each link.
- The list of serious words has 18 languages and is not complete. A button "Continue" that pays, on a page without a field for a card, needs only the OK for the site. On a page that you do not trust, press "Allow" and not "Allow on this site for this task".
- **The answers can be wrong, and a wrong answer looks like a right one.** The check of numbers and quotes finds many mistakes, not all. For example, it can take a number from the wrong row of a list. The last line says which page the answer comes from.
- It compares well with words like cheapest, most expensive, fastest, earliest and latest. With other words, such as "Which flight leaves last?", the model compares alone and is often wrong.
- The answer can be in English although the question was in another language.
- The model of macOS does not talk about some topics, for example some news. Then the panel says so.
- It finds links and buttons by their words. For "Open the second result", it says that it cannot do it.
- A comparison is only about the rows that the page has loaded. The panel says how many these were.
- To answer a question, it does not go to other sites, except from the results of a web search.
- It reads text only: no pictures, no videos, no PDF files.
- It does not solve puzzles that ask if you are a person, and it does not hide what it is.
