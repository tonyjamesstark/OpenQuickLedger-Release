# OpenQuickLedger

A replacement for Quicken 2017 for Mac. These are the words the code and the screens use for the user's money.

## The book

**Book**:
Everything the user keeps: **Accounts**, categories, **Bills** and settings, saved as one encrypted file.
_Avoid_: database, file, ledger

**Account**:
One place money is kept or owed: bank, card, asset or debt. It holds **Transactions** in date order. A closed
account can't be changed until it is reopened. A hidden one stays out of the sidebar and **All Transactions**.

**Register**:
The list of one **Account**'s **Transactions**, where they are typed and changed.

**All Transactions**:
The list of every **Account**'s **Transactions** that the sidebar shows, together. Its scope is the counterpart of the
**Register**'s.

## Transactions

**Transaction**:
One dated amount in an **Account**: money out is negative, money in positive, in whole cents.
_Avoid_: entry, record

**Split**:
A **Transaction** whose amount is shared out over several **Split lines**, each with its own category.

**Split line**:
One part of a **Split**: a category, a memo and an amount.

**Transfer**:
Money that moves between two of the user's **Accounts**. Its category reads "Transfer: <account>", and it is two
**Legs** joined by a **Link**.

**Leg**:
One side of a **Transfer**: the **Transaction** in either account. A **Split line** that is a transfer has one leg,
in the other account.

**Link**:
The tag that joins a **Transfer**'s two sides. It joins exactly two **Transactions**, or one **Split line** and its
**Leg**.

**Cleared**:
Seen on a statement or at the bank. **Reconciled** goes further.

**Reconciled**:
Checked against a statement whose balance agreed. A reconciled **Transaction** can't be changed until its R mark is
clicked off.

**Reconcile**:
To tick off a statement's **Transactions** until its balance agrees with the **Account**'s, which marks them
**Reconciled**.

## From outside

**Download**:
**Transactions** brought in from the bank's file (QFX, OFX or CSV), one batch at a time. The bank's ID for each keeps
it from coming in twice.
_Avoid_: import (for bank files)

**Unreviewed**:
A downloaded **Transaction** the user hasn't looked at yet: new, or matched to one typed by hand.

**Quicken file**:
The user's Quicken 2017 data. It is read from a copy, never written. Its IDs for **Accounts**, **Transactions** and
**Bills** let it be brought in again without making copies.

## Bills

**Bill**:
A payment that comes round again (a payee, an amount, an **Account** and how often). The code calls it a reminder.
_Avoid_: reminder (on screen), scheduled transaction

**Mark as paid**:
To turn a due **Bill** into a **Transaction** in its **Account** and move it on to its next date. The code calls it
entering a bill.

**Skip**:
To move a **Bill** on to its next date without a **Transaction**.

## Around the screens

**Look**:
The app's colours and lettering, chosen by the user: File Drawer or Checkbook.
_Avoid_: theme, skin

**Recovery key**:
A key printed or saved at setup that opens the **Book** when the password is forgotten.
