# Medium, a browser

> **Approved 2026-12-17** as it is below (Q34). All six steps are done, and the layout of pages came after them.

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

TLS brings 0.5 to 0.8 MB a second (`docs/HTTPS.md`), so the long article takes one to two seconds after connecting. The machine had 64 MiB of memory in all then.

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

**Step 1 is done.** How it was tested is in `docs/HTTPS.md`, step 5. `address_join` finds where a link leads, with the examples of RFC 3986. The kernel keeps a closed connection for ten seconds and has room for 64 sockets, so pictures come one after another over one connection
(`errand_next`), as long as the server keeps it open.

**Step 2 is done.** Two new modules: `signs` knows the names of signs and what we write for those that we have no letters for (`é` is `e`, `—` is `--`, `П` is `P`;
what has no substitute is a hollow box), and `bones` makes the tree. It follows the algorithm of the HTML standard, so that a page that is untidy becomes the same tree as in
other browsers, and it takes the page in pieces as they come. A page of 800 KB takes about half a second.

- Fifteen real pages, from 2 KB to 1.8 MB, give the same trees as `html5lib`, a parser by others, line for line. They aren't in the repository, since they aren't ours.
- The disk test `skeletons` has untidy pages of our own, with trees that `scripts/pages.py` made with `html5lib`. It reads them whole and byte by byte, and damages them 303 times.
- Over a thousand damaged pages were also compared with what Chromium makes of them, by hand. About one in 200 differs, all of them with HTML nested wrongly inside formulas or drawings. `select` follows the
  rules from before 2025, when it could only hold text.
- Not done: frames, `template`, and drawings (`svg`), whose text is read but whose lines aren't drawn.

**Step 3 is done.** `medium` is the window. It has three parts of its own, which are only for `summon`: `visage` draws our letters in six sizes, bold, leaning and each as wide as it is;
`limbs` walks through the tree and makes a list of pieces, which are words, lines, boxes and fields with a place; and `medium` itself has the window, the keyboard, the pointer and where one has been.

- A process of its own fetches each page with `errand`, so the window always answers, and stopping is ending that process. It hands the bytes over in shared memory, up to 64 KiB
  at a time, and sends the window a message. The window accepts messages only from the desktop, itself and that process.
- All is laid again when twice as much has come, and otherwise when four times as long has passed as the last time took. The long article of Wikipedia can be read after two to four seconds.
- Tables came with this step, since measuring and placing words belong together: `colspan`, `rowspan`, widths, and tables inside tables.
- Tried by hand with Wikipedia: from the article on ghosts to the one on souls by a click, and back to the same place. The screen test `reading` does the same with pages of our own.
- Links to files (`file:`) only work from pages that are files, so no page of the web can open what is on the disk.
- The window is at most 860 × 600 pixels, or on a larger screen 5/8 of its width and 3/4 of its height. Until 2027 one piece of shared memory was at most 2 MB.

**Step 4 is done.** Forms can be filled in and sent, with GET and POST: texts, passwords, ticks, choices, several lines, and hidden fields. `errand_send` carries what they hold, and only 307 and 308
send it on to another address. Going back to a page that a form led to asks for it without the form.

- `crumbs` keeps the cookies, in the same shared memory through which pages come, so they are gone when the window closes. There is room for 64. It follows RFC 6265 and its newer draft: domains, paths, `Secure`,
  `SameSite`, `__Host-`, and a page without encryption can't replace what came with it. `get` has no cookies.
- `scripts/crumbs.py` sent Chromium through 901 made-up visits, and InvisOS sends the same cookies in all of them: the disk test `crumbs`. Where we differ on purpose: Chromium sends a new cookie that doesn't say `SameSite` along with
  the forms of other sites for two minutes, and we never do. Which endings are like `co.uk` is a rule of thumb here, not the long public list.
- A form on an `https` page isn't sent to an `http` address. No page is told which page sent us; only a POST says from which site it comes (`Origin`).
- The screen test `asking` fills in a form and sends it to a server in InvisOS, which shows what it got. Tried by hand: searching Wikipedia from the first page of `medium`, and reading Hacker News with its comments.
- Not done: sending files, and labels that can be clicked.

**Step 5 is done.** When the text of a page is there, another process fetches its pictures, one after another, makes each as large as it is shown, and hands the pixels to the
window through the same shared memory. The line at the bottom counts them. Two new modules, only for `summon`: `unfurl` undoes the packing of zlib (RFC 1950 and 1951), and `likeness` reads PNG, all
its kinds, and JPEG, baseline and progressive.

- The pixels are the same as Pillow's, which reads JPEG with libjpeg-turbo and its usual settings, as Chromium does. A picture shown smaller is the mean of the pixels that fall on each,
  and what can be seen through is laid on a light grey. The disk test `likenesses` has 161 pictures of every kind that `scripts/likeness.py` made, and damages 640 more: none stops the program.
- GIF came later. Of one that moves only the first picture is shown: all of them would need their own pixels, and this is a browser for reading. The screen grows if that picture doesn't fit on it, and one that breaks off
  is shown as far as it goes, both as in Chromium.
- Not read: SVG, WebP and AVIF, which aren't even fetched, JPEG with arithmetic coding, which Chromium refuses too, and CMYK. A picture that can't be shown shows its words
  instead, unless it is small. `data:` addresses work too.
- Limits: 400 pictures on a page, 4 MiB a file, 2,000,000 pixels read and 700,000 shown for one, 800 pixels wide, and 12 MiB of pixels for all.
- The screen test `portraits` shows a saved page with pictures of every sort, in links, seen through, missing and in the address itself. Tried by hand: the article of Wikipedia
  on lighthouses shows its pictures about a minute after it was asked for.
- Not done: `srcset`, which chooses among sizes, and pictures that style sheets bring.

**Step 6 is done.** A new module, only for `summon`: `pall` reads style sheets and says how each element looks. It reads `<style>`, the sheets that `<link rel="stylesheet">` names, the `style`
attribute, and the old attributes that say the same (`bgcolor`, `color` of `font`, `hidden`). The process that fetches pictures first fetches the sheets, at most 16 of 1 MiB each, and the page is laid again when they are there.

- What is used: `color`, `background` and `background-color`, `display` (`none`, and whether it is a block or part of a line), `font-weight`, `font-style`, `font-size`, `font-family` (code or not), `font`,
  `text-decoration`, `text-align`, `list-style` and `white-space`, with `!important`, `inherit`, `initial` and `unset`. Colours in every way CSS writes them, with their 148 names. `var()` of variables set
  for `:root` or `html`, `@media` with the width and height of the window, and `@supports`, which is believed unless it begins with `not`.
- Selectors: tags, classes, ids, attributes with all their comparisons, `:first-child`, `:last-child`, `:only-child`, `:root`, `:link`, and the four ways of joining them. Who wins follows the
  cascade of CSS: weight, `!important`, then order. `:hover`, `:focus` and what is before or after an element never match, nor `:not`, `:is` and the others with brackets.
- The window is dark, so colours meant for a white page are turned: their lightness goes over and their hue stays. A page that is dark itself (its `body` or `html`) keeps its colours. Words are
  always made light enough to be read on what is behind them, and a background that is a block becomes a box.
- Our letters have six sizes, so a size in CSS becomes the nearest of them.
- `scripts/palls.py` makes random pages with sheets, and asks Chromium how it shows every element: the disk test `palls` has 120 of them, and the test program `drape` says the same of all of them.
  280 more were also the same. The screen test `styles` shows a saved page with a sheet of its own, one that it links to, and one for printing that it leaves out, then a page that is dark itself.
  Tried by hand: Wikipedia, whose sheets hide its menus and take the lines away from its links.
- Not done: `@import` and `@font-face`. Margins, widths and `float` came later: the next section.

## Page layout

Pages are laid out as their style sheets say: `margin`, `padding`, `width`, `min-width`, `max-width`, `height`, `box-sizing`, `float`, `clear`, and `overflow` or `flow-root`, which keep floats inside.
`pall` reads them, and `limbs` places the boxes.

- Lengths are in pixels, points, `em`, `rem` and percent. Margins above and below each other become one, also through the top of a box, and `auto` puts a box in the middle.
- A float stands at its side with the lines beside it. One that comes in the middle of a line goes beside that line if it still fits, and otherwise below it, with those after it.
- A box without a width that floats is as wide as what is in it, so it is measured first.
- `height` is a least height: what doesn't fit makes the box longer instead of running over what follows. Nothing is wider than the window, since the window doesn't go sideways.
- `scripts/hems.py` makes random pages of boxes in boxes and asks Chromium where each picture in them is: the disk test `hems`. Of its 200 pages, 187 have every picture within two pixels. The other 13 are known
  differences, and the expected output lists them: a change that makes one better or worse shows. The screen test `columns` shows a whole page with a menu, a side column and three columns.
- Tried by hand with saved pages of python.org, gnu.org, debian.org and LWN, beside Chromium.
- A style sheet is kept as it is written. Before, a curly quote in `content` became a straight one, which ended the text too early, and all the rules after it were lost.
- Not done: `position`, so the side column of LWN is above the page instead of beside it; boxes that are `inline-block`; children of `flex` and `grid` side by side; negative margins; `calc()`; borders;
  and lines with tall pictures between floats that end at different heights.

## Tabs

`medium` has up to eight tabs. Memory is small, so only the page of the tab that is shown has a tree and pieces. Of the others `medium` keeps the bytes that the page was made of,
up to 1 MiB each, what was typed into its fields, and where one has been. To show a tab is to read those bytes again, which gives the same tree with the same numbers, so each field finds its text again. A page
that has to be fetched once more may have changed: then a field only gets its text if its number, kind and name are the same.

- Each tab has a tray and a process of its own, so pages come at the same time. What comes for a tab that isn't shown is added to its bytes, and nothing is laid. Pictures and sheets are only fetched for the tab that is shown.
- All those processes use one jar of cookies, so `crumbs` has a lock. `medium` takes it before it ends a process, so none is ended while it changes the jar.
- What was typed is only in memory. It is wiped when it is back in its field, when the page is left and when the tab is closed.
- The screen test `tabs` has a slow server with pages that come in halves, one that is too long to keep, and one that breaks off.

## History, bookmarks and downloads

- `haunts.veil` has both files, `.haunts` and `.marks`: a line for each page with the seconds, the address and the title, readable for their owner only (0600). A page is added at the end, which is safe with several windows; a file that gets shorter is written anew and takes the old one's place with `rename`.
- Pages called `about:` are made by `medium`. Some do something (`about:forget-now`, `about:unmark?ADDRESS`, `about:stop?NUMBER`), so only a page called `about:`, or what the user types, can lead to one. A page from the web can't.
- An address made by a form with a password goes into the files without what follows the `?`. `medium` recognizes it by a number made from that part, so also after a move to another address with the same part.
- The process that asked for a page goes on with it when it is a file: `medium` makes the file, with `O_EXCLUSIVE`, and the process writes it and says in its tray how far it is. The tab gets another tray, so it is free at once. A tab that was opened for a file closes again.
- A server's name for a file (`Content-Disposition`) isn't used, only the address.
- The screen test `keepsakes` has a server for all of this: a slow file, one that breaks off, an address with `%2e%2e%2F` in its name, a title with signs of HTML, and a form with a password.

## Risks

| Risk | What we do |
| --- | --- |
| Pages are written by strangers, and some want to do harm | Every length is checked, Veil's checks on arrays stay on, and tests damage pages on purpose. It runs as the user, never in the kernel |
| A page is larger than memory | Limits for a page, for a picture and for all of them |
| Sites refuse browsers that they don't know, or only have TLS 1.2 | They say so in the window. We don't pretend to be another browser |
| Our cryptography has a mistake | The manual says that it is for reading, not for secrets that matter |
