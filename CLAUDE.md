# quicken-successor (OpenQuickLedger)

Replacement for Quicken 2017 for Mac, for one retired, non-technical user who wants to keep his
workflow and his existing data. Rust core, Python where speed does not matter. Developed on
Linux; the user runs a Mac.

Start at `PLAN.md`. Research notes, with sources, are in `docs/research/`.

## Constraints

- Never write to the user's original Quicken file. Import reads a copy, read-only.
- Money is decimal, never float.
- GPL-3 project: GPL dependencies are fine. No Apple signing; builds are unsigned, made on the
  developer's Mac laptop.
- UI text is plain, type is large, tap/click targets are generous.

## Agent skills

### Issue tracker

Local markdown under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default five roles (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`,
`wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` and `docs/adr/` at the root. See `docs/agents/domain.md`.

## Branches and private context

- Remotes: `public` (`OpenQuickLedger-Release` on GitHub; a push to its `main` runs the Mac
  build) and `origin` (`OpenQuickLedger`). Only `main` goes to either: no other branch, no
  tags (developer's rule, 2026-12-16). Public files say "the user"; sample data is invented
  and generic.
- `local` is the working branch. Feature branches start from `local`. Its work goes to
  `origin` (never `public`) only when the developer asks for that push or approves it
  specifically; the pre-push hook refuses it otherwise, so such a push is the developer's.
- `local` is the branch of record for all integrated work: finished feature work is
  fast-forwarded onto it (`git fetch . <feature>:local`).
- `local` is squash-merged onto `main`: one commit whose tree is `local`'s, on top of `main`
  (`git commit-tree local^{tree} -p main`, then move `main` to it; `push--go.sh` does this). Then
  `main` goes to both remotes from a `--go` script the developer runs. `main` never carries
  `local`'s individual commits.
- `.git/hooks/pre-push` refuses any branch but `main`, deletes, and any commit from `local`'s
  or the archive tag's history, so only squashed commits leave.
- `PRIVATE.md` holds who the user is and his real institutions. It is gitignored on every branch,
  so it is never committed or pushed; it exists only on the developer's disk. Read it when
  personal context matters, and never copy its details into tracked files.
- Real data stays in `samples/` (also ignored).
- Tag `archive/pre-public` holds the pre-public history, which has personal details inline.
  Local only; the pre-push hook refuses it.

## Ponytail

Use ponytail mode (`ponytail:ponytail`) for implementation work in this repo. Mark deliberate
shortcuts with a `ponytail:` comment; `/ponytail-debt` collects them.
