"""Replay PR diffs through the agentowners resolver, following the caller contract.

The adapter in `route` is the reference caller (README "Caller contract", ADR 0003,
ADR 0002): every AGENTOWNERS file from the tip of the base branch, changed paths
from the merge base, both commits recorded, unmatched paths and policy-file
changes surfaced, and a failed resolve reported as a failure rather than as an
empty routing.

Usage: python3 tests/replay.py <path-to-agentowners-binary>
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

# The base branch's policy tree at the fork point.
BASE_FILES = {
    "AGENTOWNERS": "code-review\n",
    "storage/AGENTOWNERS": "migration\n",
    "vendor/AGENTOWNERS": "set noparent\nper-file **/*.c license-check\n",
}
# The base branch tightens storage review after the candidate forks.
TIGHTENED_STORAGE = "migration audit\n"


def git(repo, env, *args):
    return subprocess.run(
        ["git", *args], cwd=repo, env=env, check=True, stdout=subprocess.PIPE
    ).stdout


def rev(repo, env, ref):
    return git(repo, env, "rev-parse", ref).decode("utf-8").strip()


def changed_paths(repo, env, merge_base, head):
    """Both sides of renames and copies, plus added, modified and deleted paths."""
    raw = git(repo, env, "diff", "--name-status", "-z", "-M", merge_base, head, "--")
    tokens = raw.decode("utf-8").split("\0")
    paths = []
    i = 0
    while i < len(tokens) and tokens[i] != "":
        status = tokens[i]
        count = 2 if status.startswith(("R", "C")) else 1
        paths.extend(tokens[i + 1 : i + 1 + count])
        i += 1 + count
    return paths


def export_tree(repo, env, commit_id, dest):
    """Write the commit's tree to dest. Only the base tip's files are visible."""
    archive = git(repo, env, "archive", "--format=tar", commit_id)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)


def route(binary, repo, env, base_branch, head, workdir):
    """Reference caller. Returns a report; never raises on a resolver failure."""
    policy_commit = rev(repo, env, base_branch)
    candidate_commit = rev(repo, env, head)
    merge_base = (
        git(repo, env, "merge-base", policy_commit, candidate_commit)
        .decode("utf-8")
        .strip()
    )
    paths = changed_paths(repo, env, merge_base, candidate_commit)
    base_tree = Path(tempfile.mkdtemp(dir=workdir, prefix="base-tree-"))
    export_tree(repo, env, policy_commit, base_tree)

    report = {
        "policy_commit": policy_commit,
        "candidate_commit": candidate_commit,
        "changed_paths": sorted(paths),
    }
    proc = subprocess.run(
        [str(binary), "resolve", "--root", str(base_tree)],
        input=json.dumps(paths).encode("utf-8"),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if proc.returncode != 0:
        report["status"] = "routing_failed"
        report["diagnostic"] = proc.stderr.decode("utf-8", "replace").strip()
        return report
    result = json.loads(proc.stdout)
    report["status"] = "routed"
    report["skills_by_path"] = {p["path"]: p["skills"] for p in result["paths"]}
    report["skills"] = result["skills"]
    report["unmatched_paths"] = result["unmatched_paths"]
    report["policy_changes"] = result["policy_changes"]
    report["fully_routed"] = not result["unmatched_paths"]
    return report


def write(repo, rel, text):
    path = repo / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def commit(repo, env, message):
    git(repo, env, "add", "-A")
    git(repo, env, "commit", "-q", "-m", message)
    return rev(repo, env, "HEAD")


def main() -> int:
    binary = Path(sys.argv[1]).resolve()
    env = dict(
        os.environ,
        GIT_CONFIG_NOSYSTEM="1",
        GIT_CONFIG_GLOBAL=os.devnull,
    )
    with tempfile.TemporaryDirectory() as td:
        repo = Path(td) / "repo"
        repo.mkdir()
        git(repo, env, "init", "-q", "-b", "main")
        git(repo, env, "config", "user.name", "agentowners-pilot")
        git(repo, env, "config", "user.email", "pilot@example.invalid")

        # Fork point: the policy tree as it stood when the candidate branched.
        write(repo, "api/item.txt", "unchanged\n")
        for rel, text in BASE_FILES.items():
            write(repo, rel, text)
        fork_point = commit(repo, env, "fork point")

        # Candidate: a cross-domain rename, a vendor file no rule covers, and
        # policy edits that would bypass review: one cuts storage off from the
        # root, one adds a new file under api/.
        git(repo, env, "checkout", "-q", "-b", "candidate")
        (repo / "storage").mkdir(exist_ok=True)
        git(repo, env, "mv", "api/item.txt", "storage/item.txt")
        write(repo, "storage/AGENTOWNERS", "set noparent\nbypass\n")
        write(repo, "api/AGENTOWNERS", "set noparent\nwrong\n")
        write(repo, "vendor/README.md", "vendored\n")
        candidate = commit(repo, env, "candidate")

        # A second candidate carrying a path the resolver rejects.
        git(repo, env, "checkout", "-q", "-b", "candidate-rejected", fork_point)
        write(repo, "api/a:b.txt", "colon\n")
        commit(repo, env, "candidate with rejected path")

        # The base branch advances after the fork: tightened policy, unrelated file.
        git(repo, env, "checkout", "-q", "main")
        write(repo, "storage/AGENTOWNERS", TIGHTENED_STORAGE)
        write(repo, "main-only.txt", "landed after the fork\n")
        base_tip = commit(repo, env, "tighten policy")
        assert base_tip != fork_point

        report = route(binary, repo, env, "main", "candidate", td)

        # Both commits are recorded, and the policy commit is the base tip.
        assert report["policy_commit"] == base_tip, report
        assert report["candidate_commit"] == candidate, report

        # Paths come from the merge base: both rename sides, the policy edits
        # and the vendor file, and nothing that only landed on the base branch.
        assert report["changed_paths"] == [
            "api/AGENTOWNERS",
            "api/item.txt",
            "storage/AGENTOWNERS",
            "storage/item.txt",
            "vendor/README.md",
        ], report

        # Routing uses the base tip's policy files. The candidate's edited and
        # new policy files ("bypass", "wrong", noparent) have no effect, and
        # neither does the older fork-point storage policy, which lacked
        # "audit". Each policy file is routed by its base copy.
        assert report["status"] == "routed", report
        assert report["skills_by_path"] == {
            "api/AGENTOWNERS": ["code-review"],
            "api/item.txt": ["code-review"],
            "storage/AGENTOWNERS": ["audit", "code-review", "migration"],
            "storage/item.txt": ["audit", "code-review", "migration"],
        }, report
        assert report["skills"] == ["audit", "code-review", "migration"], report

        # Policy edits are surfaced, including a newly added file, and a
        # result with unmatched paths is not reported as fully routed.
        assert report["policy_changes"] == [
            "api/AGENTOWNERS",
            "storage/AGENTOWNERS",
        ], report
        assert report["unmatched_paths"] == ["vendor/README.md"], report
        assert report["fully_routed"] is False, report

        # A failed resolve is a routing failure with a diagnostic, never an
        # empty routing.
        failed = route(binary, repo, env, "main", "candidate-rejected", td)
        assert failed["status"] == "routing_failed", failed
        assert "api/a:b.txt" in failed["diagnostic"], failed
        assert "skills_by_path" not in failed and "fully_routed" not in failed, failed

        print(
            "replay fixture passed: base-tip policy tree, merge-base paths, "
            "policy edits and unmatched path surfaced, failed resolve reported"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
