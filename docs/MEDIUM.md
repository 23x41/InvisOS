# Medium, a browser

> **Approved 2026-12-17** as it is below (Q34). Step 1 of six is done.

The aim: to read the web inside InvisOS. `medium` is a window of the desktop, written in Veil, that shows pages with text, links, pictures and
simple forms. It is a browser for reading: it has no JavaScript. Wikipedia, Hacker News, documentation and most articles should
be readable; mail, maps, videos and most sites where one logs in won't work.

## What was measured for this plan

| Page | Size | Scripts | Pictures |
| --- | --- | --- | --- |
| `en.wikipedia.org/wiki/Ghost` | 802 KB | 5 | 41 |
| `news.ycombinator.com` | 32 KB | 1 | 3 |
| `www.debian.org` | 16 KB | 0 | 17 |
| `www.bbc.co.uk` | 877 KB | 64 | 130 |

TLS brings 0.5 to 0.8 MB a second (`docs/HTTPS.md`), so the long article takes one to two seconds after connecting. The machine has 64 MiB of memory in all.

## Decisions

| | Decided | Instead |
| --- | --- | --- |
| **A. JavaScript?** | No. It would be as big as all the rest, so it is a question of its own for after step 6 | An interpreter in Veil |
| **B. The name** | `medium`, who speaks with the other side | |
| **C. Who fetches?** | A module of the library, `errand`, which `get` uses too | Each its own |
| **D. Cookies?** | From step 4 on, and forgotten when the window closes | Keeping them in a file |

## Order

Each step ends with its tests passing and is committed with its manual chapters. The tests use saved pages and expected pictures of the window, so that
`make test` needs no connection.

| Step | What | Done when |
| --- | --- | --- |
| 1 | Fetching: `errand` follows redirects, and knows where a page ends. It is also step 5 of `docs/HTTPS.md` | `get https://en.wikipedia.org/` gives the same page as on Linux, and servers that can't prove who they are get refused |
| 2 | Reading HTML: a tree out of real, untidy pages. Signs that we have no letters for get a substitute | Saved pages give the expected tree, and no damaged page stops the program |
| 3 | The window: headings, paragraphs, lists, links, an address bar, back, reload and scrolling; letters in larger sizes and bold. Text shows as it arrives | One can click from one article of Wikipedia to the next |
| 4 | Forms, tables and cookies | One can search Wikipedia and read Hacker News |
| 5 | Pictures, after the text: PNG, then JPEG | An article of Wikipedia shows its pictures |
| 6 | Some CSS: colours, bold, centring and what is hidden; not the layout of whole pages | Saved pages look as expected |

**Step 1 is done.** How it was tested is in `docs/HTTPS.md`, step 5. `address_join` finds where a link leads, with the examples of RFC 3986. For step 5, pictures:
the kernel keeps a closed connection for ten seconds and has room for 64 sockets, so a page with many pictures needs several over one connection, or that limit has to go.

## Risks

| Risk | What we do |
| --- | --- |
| Pages are written by strangers, and some want to do harm | Every length is checked, Veil's checks on arrays stay on, and tests damage pages on purpose. It runs as the user, never in the kernel |
| A page is larger than memory | Limits for a page, for a picture and for all of them |
| Sites refuse browsers that they don't know, or only have TLS 1.2 | They say so in the window. We don't pretend to be another browser |
| Our cryptography has a mistake | The manual says that it is for reading, not for secrets that matter |
