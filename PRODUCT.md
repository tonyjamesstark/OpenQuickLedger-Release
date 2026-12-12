# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Tauri 2 desktop app for macOS: Rust core (SQLite, decimal money), HTML/CSS/JS front end in the
system WebKit view. No front-end build step until one earns its place. Unsigned builds made on the
developer's Mac laptop.

## Users

One retired user who has run his household finances in Quicken 2017 for Mac for years. He sits at
his Mac, with a mouse, on either a laptop screen or a large monitor. His regular jobs:

- check upcoming bills and enter them as they're paid;
- download his Bank of America and credit card activity and import it;
- reconcile his credit cards against the monthly statement;
- run the reports he relies on.

The developer installs and supports the app remotely and in person.

## Product Purpose

Let him keep doing exactly what he does in Quicken 2017, with all his history, after macOS 28
removes Rosetta (expected autumn 2027) and Quicken 2017 stops launching. Success means he switches
without relearning, nothing in his history is lost, and he does his monthly routine without help.

## Positioning

A private continuation of his own Quicken, not a new finance app. It opens his real history and
keeps Quicken's places and words: the sidebar of accounts, the register, Bills,
Reports, Reconcile. No subscription, no account, no cloud, no budgeting coach.

## Operating Context

- Data arrives as QFX or CSV files downloaded from Bank of America's website; BofA no longer
  offers direct downloads. Imported transactions land in the register, marked as new, and are
  matched against ones he entered by hand.
- Credit card reconcile is monthly, against a paper or PDF statement.
- Some reports are printed or saved as PDF.
- Brokerage accounts exist elsewhere but are probably not tracked in Quicken.

## Capabilities and Constraints

- In scope first: account sidebar with balances, register (enter, edit, split, transfer),
  Bills (bill and income reminders), reports, reconcile, file import, backup.
- Out of scope: check printing, bill pay, mobile app, investment tracking (unless his file has
  it), budgets coaching, multi-currency, business features.
- Never writes to his original Quicken file.
- Terms follow Quicken's where he knows them: Register, Payee, Category, Split, Transfer, Cleared,
  Reconciled, Bills, Mark as Paid, Statement Ending Balance, Reports.
- Name: **OpenQuickLedger** (decided 2026-12-10). Describe compatibility in words ("opens your Quicken 2017 for Mac files"); never use "Quicken" in the name or logo. Name checks: crates.io, GitHub and web clear; KWIKLEDGERS (Class 35 services) is the nearest mark; a direct USPTO Class 9 search is still to do before going public.

## Brand Commitments

Familiarity is binding: keep Quicken 2017's layout and workflow (sidebar, register columns, Bills
& Income, report list, reconcile steps) so his habits carry over. The visual style is new and
cleaner; it is not a copy of Quicken's look, colours or icons.

## Evidence on Hand

Research on Quicken 2017's features and layout in `docs/research/03-features-and-ui.md` (many
details tagged as from memory or from later Quicken versions). His screenshots and a copy of his
data file are coming; until then, do not invent his accounts, payees or amounts as if real.
Mockups use clearly sample data.

## Product Principles

1. His habits are the spec: when in doubt, do what Quicken 2017 did.
2. Plain words, no finance jargon beyond what Quicken already taught him.
3. Money is never ambiguous: signs, balances and cleared status are always readable at a glance.
4. Nothing destructive without a clear way back (undo, backups).
5. Calm and steady over clever: no surprises, no nags.

## Accessibility & Inclusion

Older eyes: generous default type size, strong contrast, large click targets for a mouse. Layout
must work on a 13" laptop screen and use space well on a 24"+ monitor. Full keyboard use, with
Quicken's shortcuts. VoiceOver-friendly markup.
