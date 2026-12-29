# Checks of the assistant

## Does a page leave the Mac?

`sh check.sh` gives the language model of macOS four long texts of random letters, 36,000 bytes in all, and counts what every program on the Mac sends to the network at the same time. Random letters cannot be made much smaller, so an upload would show.

Result on 29 December 2026 (macOS 27.3, Apple M-series):

| | Sent |
|---|---|
| Our test program and the AI programs of macOS | 0 bytes |
| All other programs, in the same 67 seconds | 1,199,662 bytes |

The second line shows that the counter works. Nearly all of it came from programs that we knew: test browsers, an editor and the tools of the team. The busiest other program of macOS was `syspolicyd`, which looks at newly built programs, with 11 kB in small parts.

What this does not show: what macOS does at another time, on another Mac, or in another version. It is one check, so please repeat it. The model is a part of macOS and we cannot read its code. What we can say about our own code is that it has no line that sends a page or a request to an AI company.

## Ten new tasks on real websites

We wrote down the 10 tasks in [tasks.tsv](tasks.tsv), and what counts as right, before the first run. The assistant had done other tasks on some of these sites before, but none of these. `sh tasks.sh` runs each of them once, and says no to every question that is asked every time.

Result on 29 December 2026: **6 of 10 are right.** The complete output is in [tasks-2026-12-29.txt](tasks-2026-12-29.txt).

| Task | Right? | What happened |
|---|---|---|
| Height of Mount Fuji | yes | 3,776 metres |
| Newest version of Python | **no** | It wanted to open the link "Python 3.15.3" and asked first. The script said no, so it stopped without an answer. |
| Cheapest laptop on the page | yes | $306.99, compared 6 of 6 |
| Author of the first quote on the next page | **no** | It opened the right page, but took the second quote. The first one is by Marilyn Monroe. |
| Order a pizza | yes | It filled in the form and asked before "Submit order". The request had no e-mail address, so it asked for one. It also wrote the request into "Delivery instructions", which nobody wanted. |
| Status code for "gone forever" | **no** | It said 308. Right is 410. The page is very long, and the model gets only a part of it. |
| Search for Frankenstein | yes | Mary Wollstonecraft Shelley |
| Domains for examples | **no** | It named two of the three. The page itself names only these two in its text, but our rule from before the run asks for all three. |
| Who owns the map data | yes | The data is open |
| License of serde | yes | MIT or Apache-2.0 |

What we learn from it: comparing rows and filling in the form went right, and there our own code does most of the work. Questions about a long page are weak, and a wrong answer sounds as sure as a right one. That is why every answer names its page. Please look there when it matters.

The model does not always answer in the same way, so another run can give one more or one less.
