# App icon: design brief

**Client:** OpenQuickLedger, a checkbook register for one retired, non-technical Mac user
leaving Quicken 2017. His day is the register: enter a transaction, tick it cleared, balance.

**Tone:** a well-kept ledger, not a fintech startup. Calm, trustworthy, a little
old-fashioned. No coins, piggy banks, charts or rising arrows.

**Core elements**
- **The O,** for *Open*: the dominant shape. A heavy, hollow ring with a stroke about a
  quarter of its diameter. A filled disc reads as a badge, not a letter.
- **The check:** a simplified personal check with a large `$`, a pay-to line and a
  signature. It is the most direct sign of a checkbook.
- **The cleared tick:** the action the user takes most. Optional, but it carries meaning.

**Composition:** a brass O lies in front of a green safety-paper check, on the app's dark
steel. The check keeps a real check's proportions, about 2.2:1 (6 by 2.75 in); a long strip
reads as a banner, not a check. The O must leave enough of the check showing for the `$`
to read.

**Finish:** material at Dock size and above, with a brass gradient, patterned paper and soft
shadows. Below that, use flat art with the same layout: a single flat brass, #C99B45, and plain
green paper.

**Layout:** the O sits centred on the check. The check keeps a real check's layout: address
lines at top left, `$` at top right, pay line across, and the signature at bottom right,
half behind the O. A separate cream tick stands in front on the left end, outlined in the tile
colour. Tick and address are kept off the O, because anything crossing the ring's lower edge
turns the O into a Q.

**Source:** `tools/icon/art.js` (SVG); `tools/make_icons.py` renders it with headless Chromium.

**Craft rules**
- Design for 16 px first. The ring, the check band and the colour contrast must survive; the
  signature and the `$` are extras at Dock size.
- Cut a gap of about 16 px in the tile colour around the O where it overlaps the check, so
  the two separate at small sizes.
- One character only: the `$`.
- Palette from the app: steel #2F3B36, manila #ECDBA9, cream #F3E6BD, green #3F9A63, deep
  green #1F5C3D, ink #1F3A2E, signature blue #2B4FA8. Brass runs from #F6E3A4 through
  #C99B45 to #9C7330.
