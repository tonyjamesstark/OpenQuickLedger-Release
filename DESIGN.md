---
name: OpenQuickLedger
description: A household ledger for one user, laid out like the Quicken 2017 for Mac they already know, drawn as folders in a steel drawer.
colors:
  steel-shell: "#2f3b36"
  shell-text: "#eef2ef"
  shell-muted: "#b3c1ba"
  shell-line: "#46554e"
  shell-hover: "#3a4842"
  manila: "#ecdba9"
  manila-edge: "#d2bd7f"
  sheet-white: "#ffffff"
  ink: "#1b1f1d"
  ink-secondary: "#4f5a55"
  ink-tertiary: "#5f6a65"
  rule: "#e1e5e2"
  rule-strong: "#b6bfba"
  head-grey: "#f6f7f6"
  row-hover: "#f7f9f8"
  row-selected: "#fbf3dc"
  control-line: "#7d8883"
  tab-banking-green: "#3f9a63"
  tab-cards-blue: "#4a7fc9"
  tab-property-plum: "#a06a9a"
  negative-red: "#b3261e"
  negative-on-shell: "#ffb4a8"
  due-on-shell: "#f3c76b"
  link-blue: "#2f63ad"
  stamp-red: "#c2362b"
  cleared-green: "#2f8a55"
  reconciled-black: "#1b1f1d"
  focus-amber: "#a1650f"
  focus-on-shell: "#e0a040"
  download-blue: "#2f63ad"
  download-tint: "#e6eefa"
  download-on-shell: "#8fb6f2"
  checkbook-safety-green: "#e2eee4"
  checkbook-ledger-green: "#2d5a3d"
  checkbook-ink: "#1d2420"
  checkbook-ink-secondary: "#4b5a51"
  checkbook-ink-tertiary: "#58665d"
  checkbook-line: "#a9c6b1"
  checkbook-control-line: "#5f8c6c"
  checkbook-hover: "#d4e6d8"
  checkbook-rule: "#d3e3d7"
  checkbook-row-hover: "#f5faf6"
  checkbook-row-stripe: "#f7fbf8"
  checkbook-row-selected: "#fff6d6"
  checkbook-balance-tint: "#eef5f0"
  checkbook-negative: "#b23a2e"
  checkbook-due: "#8a5a00"
  checkbook-ballpoint: "#25408f"
  checkbook-download-tint: "#e4e9f6"
typography:
  display:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Helvetica Neue, Arial, sans-serif"
    fontSize: "46px"
    fontWeight: 700
    lineHeight: 1.05
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Helvetica Neue, Arial, sans-serif"
    fontSize: "30px"
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: "-0.01em"
  title:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Helvetica Neue, Arial, sans-serif"
    fontSize: "24px"
    fontWeight: 700
    lineHeight: 1.2
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Helvetica Neue, Arial, sans-serif"
    fontSize: "17px"
    fontWeight: 400
    lineHeight: 1.4
    fontFeature: "tnum, lnum"
  body-small:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Helvetica Neue, Arial, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.4
  label:
    fontFamily: "Barlow Semi Condensed, Arial Narrow, -apple-system, sans-serif"
    fontSize: "16px"
    fontWeight: 600
    letterSpacing: "0.07em"
  column-head:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, Helvetica Neue, Arial, sans-serif"
    fontSize: "15px"
    fontWeight: 600
  stamp:
    fontFamily: "Barlow Semi Condensed, Arial Narrow, sans-serif"
    fontSize: "15px"
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: "0.12em"
  recovery-key:
    fontFamily: "ui-monospace, SF Mono, Menlo, monospace"
    fontSize: "32px"
    fontWeight: 600
    lineHeight: 1.25
    letterSpacing: "0.1em"
rounded:
  chip: "3px"
  tag: "4px"
  mark: "5px"
  field: "6px"
  control: "8px"
  sheet: "10px"
  dialog: "12px"
  card: "14px"
spacing:
  row-gap: "10px"
  band-gutter: "18px"
  sidebar-gutter: "22px"
  dialog-gutter: "26px"
  sheet-gutter: "28px"
  register-row: "48px"
  reconcile-row: "58px"
  bill-row: "64px"
  target-min: "32px"
components:
  button:
    backgroundColor: "{colors.sheet-white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "7px 16px"
    height: "40px"
  button-primary:
    backgroundColor: "{colors.steel-shell}"
    textColor: "{colors.sheet-white}"
    rounded: "{rounded.control}"
    padding: "7px 16px"
    height: "40px"
  button-small:
    backgroundColor: "{colors.sheet-white}"
    textColor: "{colors.ink}"
    typography: "{typography.body-small}"
    rounded: "{rounded.control}"
    padding: "5px 12px"
    height: "36px"
  button-quiet:
    backgroundColor: "transparent"
    textColor: "{colors.link-blue}"
    rounded: "{rounded.control}"
  control:
    backgroundColor: "{colors.sheet-white}"
    textColor: "{colors.ink}"
    typography: "{typography.body-small}"
    rounded: "{rounded.control}"
    padding: "6px 12px 6px 14px"
    height: "38px"
  field:
    backgroundColor: "{colors.sheet-white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    padding: "7px 9px"
    height: "38px"
  tick-cleared:
    backgroundColor: "{colors.cleared-green}"
    textColor: "{colors.sheet-white}"
    rounded: "{rounded.field}"
    size: "32px"
  tick-reconciled:
    backgroundColor: "{colors.reconciled-black}"
    textColor: "{colors.sheet-white}"
    rounded: "{rounded.field}"
    size: "32px"
  sidebar-selected:
    backgroundColor: "{colors.manila}"
    textColor: "{colors.ink}"
    height: "42px"
  stamp:
    backgroundColor: "transparent"
    textColor: "{colors.stamp-red}"
    typography: "{typography.stamp}"
    rounded: "{rounded.mark}"
    padding: "3px 10px 2px"
  import-mark-new:
    backgroundColor: "{colors.download-blue}"
    textColor: "{colors.sheet-white}"
    rounded: "{rounded.mark}"
    padding: "3px 7px"
---

# Design System: OpenQuickLedger

## Overview

**Creative North Star: "The Household File Drawer"**

Every account is a labelled folder in one steel drawer, and the work happens on clean white sheets pulled from it. The left column is the drawer: enamelled green-grey steel, accounts grouped under typed caps labels with a coloured folder-tab chip per group. The selected account is a manila tab that runs straight into a manila band, and the band holds a white sheet: account name and balance at the top, filters, a ruled register, a toolbar at the foot. Hairline rules on every row. Red rubber-stamp ink appears only when a bill is entered or a statement is reconciled.

The layout is Quicken 2017's, deliberately: sidebar of accounts, register columns, Bills, a report list, Reconcile. The look is new. Density is that of a ledger read by older eyes: 17px text, 48px rows, 32px click targets, strong contrast, nothing animated except the stamp.

A second look, **Checkbook**, uses the same components and layout with different tokens: a safety-paper green shell, green rules and caps column heads, the running Balance as the boldest column, and hand-entered rows in ballpoint blue. The user picks it with the Look switch in the manila band (top right of the main area); the choice sets `data-look` on the root element and is remembered between sessions. File Drawer is the default.

**Key Characteristics:**
- Two looks, one component set; a look is a token swap plus its own signature, never a different layout.
- Steel sidebar, manila join, white sheet: three surfaces, one depth step each.
- Hairline 1px rules on every register row; no zebra striping in File Drawer.
- Condensed caps labels for group heads, import marks and the stamp; system text for everything read.
- Red stamp ink is reserved for Paid, Received and Reconciled stamps.
- Tabular lining figures for every amount, right-aligned.
- Daytime desktop only: no dark mode, no mobile layout.

## Colors

Two palettes, keyed to `:root[data-look="drawer"]` (also the `:root` default) and `:root[data-look="checkbook"]`. Checkbook inherits any token it does not set (sheet white, tab colours, stamp red, white on primary).

### Primary
- **Drawer Steel** (steel-shell): sidebar background and the primary button fill (`--shell` and `--primary` share it). Filled buttons are the drawer's own steel.
- **Ledger Green** (checkbook-ledger-green): Checkbook's primary, also its strong rule, its cleared tick, its muted sidebar text, page titles and column heads. One green does every structural job in that look.

### Secondary
- **Manila** (manila): File Drawer's band and the selected sidebar item; the same colour on both so the tab visibly joins the sheet. Edge in **Manila Edge** (manila-edge), which also outlines the sheet and the Look switch.
- **Safety-Paper Green** (checkbook-safety-green): Checkbook's shell and band (one surface, so no join), and its Balance column head.

### Tertiary
- **Folder-tab colours**: Banking green (tab-banking-green), Credit Cards blue (tab-cards-blue), Property & Debt plum (tab-property-plum). Only on the 13x17px group chips in the sidebar, plus chart use: banking green for income bars, cards blue for spending bars and the net-worth line in File Drawer. Checkbook hides the chips and draws charts in Ledger Green.
- **Stamp Red** (stamp-red): stamp ink only.
- **Download Blue** (download-blue, with download-tint and download-on-shell): everything about imported bank data: the New mark, the matched ring, the unreviewed dot in the sidebar, the import notice, the drop target. Same value as the link colour in File Drawer; Checkbook uses ballpoint blue for both.
- **Ballpoint Blue** (checkbook-ballpoint): Checkbook's link, download and hand-entered row colour. In File Drawer hand-entered rows stay in ink.

### Neutral
- **Ink** (ink), **Secondary Ink** (ink-secondary), **Tertiary Ink** (ink-tertiary): text, sub-text and hints, placeholders. Checkbook has slightly greener equivalents.
- **Sheet White** (sheet-white): the sheet, dialogs, gate cards, ticks at rest.
- **Rule** (rule) and **Strong Rule** (rule-strong): row hairlines; column-head underline, report totals line.
- **Head Grey** (head-grey): sticky column heads, toolbar, dialog footer, reconcile math strip. Checkbook sets it to white.
- **Row Hover** (row-hover), **Row Selected** (row-selected): hover tint; selected and editing rows, and the background of notices and the reconcile hint.
- **Control Line** (control-line, checkbook-control-line): outlines of buttons, selects, the search box, text fields, segmented choices, report cards, the drop target, and the cleared and reconcile ticks at rest.

### State colours
- **Negative Red** (negative-red): negative amounts, late bills, errors, invalid fields, the danger button. On the steel shell it lightens to negative-on-shell.
- **Due Amber** (due-on-shell): the due count beside Bills in the sidebar; Checkbook uses checkbook-due.
- **Cleared Green** (cleared-green) and **Reconciled Black** (reconciled-black): the c and R tick fills; cleared green also marks a balanced reconcile.
- **Focus Amber** (focus-amber): the focus ring, nothing else; one value in both looks. On the steel sidebar the ring switches to **Shell Focus Amber** (focus-on-shell), because no single amber reaches 3:1 on both the steel and the manila. Checkbook's sidebar is pale, so its focus-on-shell equals focus-amber.

### Named Rules
**The Stamp Ink Rule.** Stamp red appears only on the rubber stamp (Paid, Received, Reconciled). Errors and negatives use negative red, a different value; nothing else is red-orange.

**The Download Blue Rule.** Download blue means "this came from the bank and you have not reviewed it". Do not use it for decoration or for ordinary links in new places.

**The 3:1 Boundary Rule.** Anything the user clicks or ticks (buttons, selects, search, ticks, segmented choices) has a resting outline of at least 3:1 against its surface, and the focus ring is at least 3:1 against whatever it sits on. A ring that cannot reach it on one surface gets an on-surface value rather than a lighter rule.

**The Joined Tab Rule.** In File Drawer the selected sidebar item and the band are the same manila, and the item bleeds 1px past the sidebar edge, so selection reads as a folder pulled forward.

## Typography

**Body Font:** system UI stack (-apple-system, SF Pro Text, Helvetica Neue, Arial)
**Label Font:** Barlow Semi Condensed 500/600/700, self-hosted woff2, falling back to Arial Narrow. Checkbook sets its label font to the system stack.
**Mono:** ui-monospace, SF Mono, Menlo (recovery key only)

**Character:** plain system text for everything the user reads and types; a condensed, tracked caps face for short labels, like typed folder tabs.

### Hierarchy
- **Display** (700, 46px, 1.05, -0.02em): the reconcile Difference figure. Checkbook's sheet balance is 40px.
- **Headline** (700, 30px, 1.15): sheet titles, the sheet balance in File Drawer, gate card titles.
- **Title** (700, 24px, 1.2): dialog titles, the empty-placeholder heading, drop overlay. Settings section heads 20px; report list names 19px.
- **Body** (400, 17px, 1.4): the base size. Register cells, sidebar items, form values, gate copy.
- **Body small** (400, 16px): sub-titles, hints, the message line, form labels, buttons, controls, filter text.
- **Column head** (600, 15px): register and split column heads. Checkbook sets them in caps, 0.05em tracking, Ledger Green.
- **Label** (600, 16px, caps, 0.07em; Checkbook 15px, 0.05em, system face): sidebar group heads, app name. Import marks 15px caps 0.05em.
- **Recovery key** (600, 32px mono, 0.1em): the recovery key slip; the key field uses mono at 0.06em.

All amounts use tabular lining figures, right-aligned, never wrapped.

### Named Rules
**The 17px Rule.** Body text is 17px. Sentence text is never below 16px and caps labels never below 15px.

**The Short Caps Rule.** Caps are for labels of one to four words (group heads, column heads in Checkbook, Bills section heads, marks, the stamp). Sentences are never in caps.

## Layout

A two-column desktop grid: sidebar `clamp(300px, 22vw, 340px)`, main area fills the rest, full viewport height. The main area is the manila band (46px minimum, gutter 18px) with the sheet beneath it, inset 18px from the right edge and running to the bottom. Inside the sheet: header, filters, a scrolling table, a toolbar fixed at the foot.

Horizontal gutters: sheet 28px, dialogs 26px, sidebar 22px (accounts indented to 40px), band 18px. Gaps between controls 10px.

Row rhythm: register rows 48px; editing rows 56px; reconcile rows 58px; bill rows 64px (payee over a 16px detail line); report rows 42px with 36px child rows; empty-state row 96px. Sidebar items at least 42px.

Wide screens (1600px and up) widen the date, check, category, amount and balance columns; nothing else reflows. Tested at 1280, 1440 and 1920 widths (`tools/walkthroughs.sh layout`). There is no mobile or narrow layout.

## Elevation & Depth

Mostly flat, with tonal layering doing the work: steel, then manila, then white. Three shadows, each tied to one surface.

### Shadow Vocabulary
- **Sheet** (`box-shadow: 0 0 0 1px var(--band-edge), 0 6px 18px -10px rgba(40,30,0,.35)`): the white sheet on the band.
- **Dialog** (`box-shadow: 0 30px 70px -24px rgba(10,15,12,.55), 0 0 0 1px rgba(0,0,0,.08)`): split and form dialogs, over a `rgba(20,26,23,.45)` backdrop.
- **Gate card** (`box-shadow: 0 0 0 1px var(--shell-line), 0 18px 40px -18px rgba(0,0,0,.45)`): password and recovery cards on the shell.

### Named Rules
**The Paper Stack Rule.** Only whole sheets of paper cast shadows (the sheet, a dialog, a gate card). Rows, buttons and controls stay flat; state is shown with tint and border.

## Shapes

Gently rounded controls (8px buttons and selects, 6px fields, ticks and icon buttons), larger radii for larger paper (10px sheet corner and report cards, 12px dialogs, 14px gate cards). The sheet's corner is the look's tell: File Drawer rounds only the top right (`0 10px 0 0`) so the top left meets the manila tab square; Checkbook rounds both top corners. The selected sidebar tab is rounded on its left only (7px) in File Drawer and square in Checkbook. Folder-tab chips are 13x17px with 3px top corners. The recovery key slip is square with a 2px dashed border, like a cut-off slip. Rules are 1px everywhere; Checkbook doubles the column-head rule and draws a 2px green rule down the left of the Balance column.

## Components

### Sidebar
- **Items:** full-width rows, 17px, at least 42px tall, name left, amount right (tabular, never wraps; names wrap rather than amounts). Hover tints to shell-hover.
- **Group heads:** caps label in shell-muted with the group total on the right, preceded by its folder-tab chip.
- **Selected:** manila fill, ink text, weight 600, left-rounded, joined to the band (File Drawer). Checkbook: white fill with a 1px inset shell-line border. Sections (All Transactions, Bills & Income, Reports) select the same way as accounts.
- **Extras:** due count in due amber; negative balances in negative-on-shell; closed accounts dimmed with a small outlined CLOSED tag; a download-blue dot for unreviewed imports; net worth pinned at the bottom above a rule.

### Sheet header
Title (30px) and a sub-line at left; the balance (30px, Checkbook 40px) with "Balance today · cleared ..." beneath at right. A just-reconciled account shows a Reconciled stamp beside the title.

### Filter bar
Selects and a search box as 38px outlined controls (8px radius, control-line, hover border to tertiary ink), the search pushed right with a magnifier icon.

### Register table
Fixed layout, sticky column heads on head grey with a strong underline. 48px rows, 1px rules, hover tint, selected row in row-selected. Columns: Clr, Date, Check #, Payee, Category, Payment, Deposit, Balance. Splits and transfers show as underlined link-blue cell buttons. Negative amounts in negative red. Keyboard focus draws a 3px focus-amber frame inside the row.
- **Cleared tick:** a 32px button with 6px corners. Blank: white with a 1.5px control-line border. **c**: cleared-green fill with a white check. **R**: reconciled-black fill with a bold condensed R. Clicking cycles blank and c; clicking R unmarks it to cleared, with Undo.
- **New row:** the last row reads "New transaction…" in tertiary ink with today's date; clicking it opens the edit row in place.
- **Edit row:** 56px fields in row-selected, with a bar beneath holding hints, the error and Save/Cancel.
- **Balance column (Checkbook):** weight 700, 1.1em, a pale green tint and a 2px green left rule; zebra rows on in that look only.

### Toolbar
Head-grey strip at the sheet foot: primary "+ New" first, then Split…, Delete, Schedule…; Reconcile… and Import file… pushed right. The message line sits between them.

### Buttons
- **Shape:** 8px radius, 40px minimum height, 16px text, 1px control-line border.
- **Primary:** primary fill and border, white text; hover brightens (filter 1.15).
- **Default:** white with control-line border; hover darkens the border to tertiary ink.
- **Small:** 36px, 16px text, in bill rows.
- **Quiet:** link-blue underlined text, no border until hover.
- **Danger:** negative red text and border.
- **Big:** 50px, 18px text, on the gate cards.
- **Disabled:** 45% opacity. Hover and border transitions are 0.15s ease-out, only without reduced motion.

### Form dialog
Native `<dialog>`, 620px wide (split dialog 780px), white, 12px corners, dialog shadow. Header with a 24px title and a 16px explanatory line; a two-column grid (140px labels in secondary ink, fields beside); footer on head grey with actions. Segmented radio choices use the Look switch's style: outlined group, checked option filled primary.

### Inputs / Fields
1px strong-rule border, 6px radius, 38px tall, 17px text. Focus: 3px focus-amber outline, flush to the border. Invalid: border and a 1px ring in negative red, with the error text directly beneath or beside. Big field on the gate: 54px, 22px text.

### Notices
A full-width strip under the sheet header: row-selected tint, 16px text, an icon in secondary ink, a link-styled action. The import notice uses download tint with a download-blue dot.

### Import marks
- **New:** a filled download-blue caps chip, 15px condensed, 5px radius; clicking it marks the transaction reviewed.
- **Matched:** a 2.5px download-blue ring beside a transaction matched to one the user typed.
- **Drop target:** 2px dashed control-line box in the import dialog; while a file is dragged over the window, a full-window overlay with a 3px dashed download-blue card.

### Stamp (signature)
Red rubber-stamp ink: 2.5px stamp-red border, 5px radius, condensed 700 caps at 0.12em, rotated -5deg, 95% opacity with multiply blending. Reads "Paid <date>" or "Received <date>" on an entered bill row and "Reconciled <date>" beside a sheet title (17px there). Identical in both looks.
- **Landing:** when freshly applied, one press: 0.34s `cubic-bezier(.16,1,.3,1)`, from 1.8x scale at -9deg and transparent, through 0.93x at -5deg, to rest. It plays once, only for the stamp just made.
- **Reduced motion:** the animation is only declared under `prefers-reduced-motion: no-preference`; otherwise the stamp appears at rest immediately.

### Bills
Sections Late / Due in the next 7 days / Due in the next 30 days, each a 15px caps head with a count pill. 64px rows: due date, payee over a detail line, amount, status (late in negative red with an alert icon, soon in bold ink with a clock, later in secondary ink), then Mark as Paid…, Skip, Edit Series…. Paid rows dim to secondary ink and carry the stamp with "Show in register".

### Reconcile
Header shows the Difference at 46px; at zero it turns cleared green with a check and a plain sentence. A head-grey math strip lays out the sum as a sentence (last statement, plus and minus the ticked items, equals the ticked balance) with the statement balance set off by a rule at right. A hint strip, then 58px rows with 32px check-style boxes.

### Reports
- **Report list:** white cards, 10px radius, 16x20px padding, 19px name, 16px description, a live figure at right; hover tints and darkens the border.
- **Report tables:** 42px rows, totals row bold on head grey with a 2px strong rule above. Category reports indent 36px-tall, 16px child rows to 52px and show share as a horizontal bar (14px, cards blue at 75%; Checkbook green at 60%).
- **Charts:** 240px plot, dashed rule gridlines with value labels at left, income bars in banking green and spending bars in tertiary ink (max 26px wide, 3px top corners), net worth as a 2.5px line with 9px ringed dots. Legend and scale note beneath.
- **Print:** sidebar, band, filters and toolbar drop out; the sheet prints at 11pt with a header line and black rules.

### Password gate
The whole window becomes the shell colour with one centred white card (500px; 680px for the recovery key): app name, a 30px title, one sentence, a 54px field, a full-width big primary button, a "Forgot password?" link. Errors and a Caps Lock note appear inside the card in plain words.

### Recovery key slip
The 24-character key in six groups of four, two rows of three, 32px mono with 0.1em tracking, inside a square 2px dashed strong-rule border. Print… and "Save as a file…" beside it; Continue stays disabled until one is used. Printing shows the slip only.

## Interaction patterns

- **Message line and labelled Undo.** Each change is confirmed by one sentence in the toolbar message line, with the amount where there is one ("Deleted ..., 84.99."), followed by an Undo link whose accessible name is "Undo deleting ...". Cmd/Ctrl-Z works on every screen. Leaving a screen clears the message.
- **Errors next to their cause.** Under the edit row, in the dialog, or beside report dates; the field is marked invalid and focused, and the error clears on typing. Wording: what is wrong, then what to type, with an example.
- **Empty states say why and what next.** An empty register points to New and Import file…; filtered-to-nothing offers Reset filters; an empty report names its dates and the pickers to change.
- **No confirm dialogs.** Destructive actions run and offer Undo. The only blocking dialog is one with real choices (an unbalanced reconcile: keep looking, finish later, or add an adjustment).

## Accessibility floors

- 17px base text; 16px minimum for sentences, 15px for caps labels.
- 32px minimum click target (ticks); buttons 40px, controls 38px, sidebar items 42px.
- WCAG AA text contrast in both looks; negatives, dues and links have their own on-shell values to keep it on the steel sidebar.
- Focus ring: 3px focus-amber outline, 2px offset, on every focusable element (focus-on-shell in the sidebar); at least 3:1 on steel, manila and white. Register rows draw it inside the row.
- Control and tick boundaries at least 3:1 against their surface.
- Motion: only hover transitions and the stamp, both off under reduced motion.

## Do's and Don'ts

### Do:
- **Do** put a new look's differences in tokens on `:root[data-look="..."]`; components read only `var(--…)`.
- **Do** keep amounts in tabular lining figures, right-aligned, in their own column.
- **Do** use the message line plus a labelled Undo for every change.
- **Do** place errors next to the field that caused them, with an example of what to type.
- **Do** keep register rows at 48px with 1px rules, and click targets at 32px or more.
- **Do** outline controls and ticks in control-line (3:1 or better), and switch the focus ring to focus-on-shell on the sidebar.
- **Do** reserve the stamp for Paid, Received and Reconciled.

### Don't:
- **Don't** use stamp red or the stamp's rotation for anything else.
- **Don't** add confirm or "are you sure" dialogs.
- **Don't** add a dark mode or a mobile layout; the app is used at a desk in daylight on a Mac.
- **Don't** set sentence text below 16px or caps labels below 15px.
- **Don't** give rows, buttons or controls shadows; only sheets of paper have one.
- **Don't** change layout between looks.
