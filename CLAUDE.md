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

- `main` is public and is the only branch pushed, to remote `public`
  (`OpenQuickLedger-Release` on GitHub, which runs the Mac build). `origin` is not pushed to. Public files say "the
  user"; sample data is invented and generic.
- `local` is the working branch, never pushed: `branch.local.pushRemote` points at a missing
  remote and `.git/hooks/pre-push` refuses anything but `main`. Feature branches start from
  `local`. To publish, the push script squashes: it puts `local`'s exact files on `main` as
  one new commit (listing the commit subjects since the last publish, tracked in the local-only
  ref `refs/published/local`), then pushes `main`. Squash is the default; `main` never carries
  `local`'s individual commits.
- `PRIVATE.md` holds who the user is and his real institutions. It is gitignored on every branch,
  so it is never committed or pushed; it exists only on the developer's disk. Read it when
  personal context matters, and never copy its details into tracked files.
- Real data stays in `samples/` (also ignored).
- Tag `archive/pre-public` holds the pre-public history, which has personal details inline.
  Local only; the pre-push hook refuses it.

## Ponytail

Use ponytail mode (`ponytail:ponytail`) for implementation work in this repo. Mark deliberate
shortcuts with a `ponytail:` comment; `/ponytail-debt` collects them.
