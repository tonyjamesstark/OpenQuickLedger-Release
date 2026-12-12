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

- Public repo: remote `public` (`OpenQuickLedger-Release` on GitHub, which runs the Mac build).
  Only `main` and `pr/*` go there; `origin` is not pushed to. Public files say "the user";
  sample data is invented and generic.
- `local` is the working branch, never pushed. Feature branches start from `local`.
- **Claude may push and manage pull requests here** (granted by the developer, 2026-12-12; an
  exception to the global "never push" rule). Flow, with `tools/github_pr.py`:
  1. `snapshot <feature>` makes `pr/<feature>`: one squashed commit with the feature's exact
     files on the public `main` (or on the PR's last snapshot, so updates fast-forward).
  2. `git push -u public pr/<feature>`, run on its own from the repo root (the global hook
     allows exactly that form here, via `GIT_PUSH_ALLOW` in `~/.claude/host.env`).
  3. `open <feature>`; `status <n>` shows checks and the failing step's log.
  4. `merge <n>` squash-merges once checks are green, deletes `pr/<feature>`, moves `main` to
     the public `main` and fast-forwards `local` to the feature.
  `.git/hooks/pre-push` refuses any branch but `main` and `pr/*`, deletes, and any commit from
  `local`'s or the archive tag's history, so only squashed snapshots leave. Squash is the
  default; `main` never carries `local`'s individual commits. `push--go.sh` (the developer's
  own direct publish of `local` onto `main`, tracked by the local-only ref
  `refs/published/local`) still works.
- `PRIVATE.md` holds who the user is and his real institutions. It is gitignored on every branch,
  so it is never committed or pushed; it exists only on the developer's disk. Read it when
  personal context matters, and never copy its details into tracked files.
- Real data stays in `samples/` (also ignored).
- Tag `archive/pre-public` holds the pre-public history, which has personal details inline.
  Local only; the pre-push hook refuses it.

## Ponytail

Use ponytail mode (`ponytail:ponytail`) for implementation work in this repo. Mark deliberate
shortcuts with a `ponytail:` comment; `/ponytail-debt` collects them.
