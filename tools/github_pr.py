"""Pull requests on the public repo (remote "public") without the gh CLI.

Every PR branch is pr/<feature>: one squashed snapshot commit per update, whose tree is the
feature branch's, on top of the public main (or the PR's previous snapshot, so updates are
fast-forwards). The repo's pre-push hook refuses anything else.

  python3 tools/github_pr.py snapshot <feature> [--title T]   make or update pr/<feature>
  (then: git push -u public pr/<feature>)
  python3 tools/github_pr.py open <feature> [--title T]       open the PR (or show it)
  python3 tools/github_pr.py status <n>                       state, checks, failing-step logs
  python3 tools/github_pr.py merge <n>                        squash-merge once checks pass
  python3 tools/github_pr.py list                             open PRs

Token: a fine-grained token for this repo in ~/.config/openquickledger/github-token
(Contents, Pull requests, Workflows: read and write; Actions: read).
"""
import argparse
import json
import re
import subprocess
import sys
import urllib.error
import urllib.request
from pathlib import Path

REMOTE = "public"
TOKEN = Path.home() / ".config/openquickledger/github-token"
PUBLISHED = "refs/published/local"


def git(*args: str, check: bool = True) -> str:
    r = subprocess.run(["git", *args], capture_output=True, text=True)
    if check and r.returncode:
        sys.exit(f"git {' '.join(args)}: {r.stderr.strip()}")
    return r.stdout.strip()


def has_ref(ref: str) -> bool:
    return subprocess.run(["git", "rev-parse", "-q", "--verify", ref], capture_output=True).returncode == 0


def slug() -> str:
    m = re.search(r"[:/]([^/:]+/[^/]+?)(\.git)?$", git("remote", "get-url", REMOTE))
    if not m:
        sys.exit(f"cannot read owner/repo from remote {REMOTE}")
    return m.group(1)


def api(method: str, path: str, body: dict | None = None, raw: bool = False):
    if not TOKEN.exists() or not TOKEN.read_text().strip():
        sys.exit(f"no token in {TOKEN}")
    req = urllib.request.Request(
        f"https://api.github.com/repos/{slug()}{path}", method=method,
        data=json.dumps(body).encode() if body is not None else None,
        headers={"Authorization": f"Bearer {TOKEN.read_text().strip()}", "Accept": "application/vnd.github+json",
                 "X-GitHub-Api-Version": "2022-11-28", "User-Agent": "openquickledger-tools"})
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            data = r.read()
    except urllib.error.HTTPError as e:
        sys.exit(f"GitHub {method} {path}: {e.code} {e.read().decode(errors='replace')[:400]}")
    if raw:
        return data.decode(errors="replace")
    return json.loads(data) if data else None


def message(feature: str, title: str | None) -> tuple[str, str]:
    since = PUBLISHED if has_ref(PUBLISHED) else git("merge-base", f"{REMOTE}/main", feature)
    subjects = git("log", "--reverse", "--no-merges", "--format=- %s", f"{since}..{feature}")
    first = subjects.splitlines()[0][2:] if subjects else feature
    return title or first, subjects


def snapshot(feature: str, title: str | None) -> None:
    git("fetch", REMOTE)
    branch = f"pr/{feature}"
    parent = f"{REMOTE}/{branch}" if has_ref(f"{REMOTE}/{branch}") else f"{REMOTE}/main"
    tree = git("rev-parse", f"{feature}^{{tree}}")
    if tree == git("rev-parse", f"{parent}^{{tree}}"):
        sys.exit(f"{parent} already has {feature}'s files; nothing to snapshot")
    t, subjects = message(feature, title)
    body = f"{t}\n\n{subjects}\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\n"
    commit = subprocess.run(["git", "commit-tree", tree, "-p", git("rev-parse", parent)],
                            input=body, capture_output=True, text=True, check=True).stdout.strip()
    git("update-ref", f"refs/heads/{branch}", commit)
    print(git("log", "-1", "--format=%h %s", commit), f"(on {parent})")
    print(git("diff", "--stat", parent, commit).splitlines()[-1])
    print(f"next: git push -u {REMOTE} {branch}")


def open_pr(feature: str, title: str | None) -> None:
    owner = slug().split("/")[0]
    found = api("GET", f"/pulls?state=open&head={owner}:pr/{feature}")
    if found:
        pr = found[0]
    else:
        t, subjects = message(feature, title)
        body = f"{subjects}\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n"
        pr = api("POST", "/pulls", {"title": t, "head": f"pr/{feature}", "base": "main", "body": body})
    print(f"#{pr['number']} {pr['title']}\n{pr['html_url']}")


def checks(sha: str) -> list[dict]:
    return api("GET", f"/commits/{sha}/check-runs?per_page=100")["check_runs"]


def status(n: int) -> None:
    pr = api("GET", f"/pulls/{n}")
    print(f"#{n} {pr['title']} [{pr['state']}{', merged' if pr.get('merged') else ''}] "
          f"mergeable={pr.get('mergeable')} head={pr['head']['ref']}@{pr['head']['sha'][:7]}")
    runs = checks(pr["head"]["sha"])
    if not runs:
        print("no checks yet")
    for c in runs:
        print(f"  {c['name']}: {c['status']} {c['conclusion'] or ''}")
        if c["conclusion"] in ("failure", "timed_out", "cancelled"):
            log = api("GET", f"/actions/jobs/{c['id']}/logs", raw=True)
            print("\n".join("    " + line for line in log.splitlines()[-60:]))


def merge(n: int) -> None:
    pr = api("GET", f"/pulls/{n}")
    branch = pr["head"]["ref"]
    if not branch.startswith("pr/"):
        sys.exit(f"#{n} is from {branch}, not a pr/ branch")
    runs = checks(pr["head"]["sha"])
    bad = [c["name"] for c in runs if c["conclusion"] not in ("success", "skipped", "neutral")]
    if not runs or bad:
        sys.exit(f"not merging #{n}: checks not all green ({', '.join(bad) or 'none yet'})")
    api("PUT", f"/pulls/{n}/merge", {"merge_method": "squash", "commit_title": f"{pr['title']} (#{n})"})
    api("DELETE", f"/git/refs/heads/{branch}")
    feature = branch[3:]
    git("fetch", "--prune", REMOTE)
    if subprocess.run(["git", "merge-base", "--is-ancestor", "main", f"{REMOTE}/main"]).returncode:
        sys.exit(f"merged #{n}, but local main has commits {REMOTE}/main lacks; sort that out by hand")
    git("update-ref", "refs/heads/main", git("rev-parse", f"{REMOTE}/main"))
    if has_ref(feature) and not subprocess.run(["git", "merge-base", "--is-ancestor", "local", feature]).returncode:
        git("update-ref", "refs/heads/local", git("rev-parse", feature))
        git("update-ref", PUBLISHED, git("rev-parse", "local"))
    git("update-ref", "-d", f"refs/heads/{branch}")
    print(f"merged #{n} into main ({git('log', '-1', '--format=%h', 'main')}); local -> {feature}; {branch} removed")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("snapshot", "open"):
        p = sub.add_parser(name)
        p.add_argument("feature")
        p.add_argument("--title")
    for name in ("status", "merge"):
        sub.add_parser(name).add_argument("n", type=int)
    sub.add_parser("list")
    a = ap.parse_args()
    if a.cmd == "snapshot":
        snapshot(a.feature, a.title)
    elif a.cmd == "open":
        open_pr(a.feature, a.title)
    elif a.cmd == "status":
        status(a.n)
    elif a.cmd == "merge":
        merge(a.n)
    else:
        for pr in api("GET", "/pulls?state=open"):
            print(f"#{pr['number']} {pr['head']['ref']} {pr['title']}")


if __name__ == "__main__":
    main()
