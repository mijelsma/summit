# Contributing

Thank you for helping build Matrix Workspace Client.

## Development flow

Until the product owner declares version 0.1.0 reached, authorized project agents
integrate verified work directly on `main`:

1. Select or create a focused GitHub issue. Search existing issues and PRs first; keep one coherent outcome per issue.
2. Synchronize local `main` with `origin/main` and keep unrelated work out of the change.
3. Implement the smallest complete change. Use `cargo xtask fast` for compact feedback.
4. Inspect the complete diff, run focused checks and relevant runtime verification, then record anything still unverified.
5. Commit on `main` with a Conventional Commit and issue number and push it.
6. Keep the issue state accurate. Automatic CI is paused during pre-0.1.0 development; run the manual workflow only when the owner requests it.

Use a branch and pull request when the owner explicitly requests review, a product
decision remains unresolved, or the change should not enter `main` atomically.
External contributors continue to use an issue-numbered branch and linked draft
pull request. Before development beyond 0.1.0, restore the recorded PR protection
and automatic CI, then return authorized agent work to reviewed pull requests.

GitHub Issues and Milestones are the sole planning system. Open milestones hold
agreed release scope; closed or retired milestones remain historical records.
Unscheduled features remain backlog issues without an invented milestone. Agents
may create and update issues, labels, milestones, branches, commits, pushes, and
draft or ready pull requests. The temporary direct-`main` authority is limited to
reaching 0.1.0. A human decides releases, deployments, paid services, and when
0.1.0 has been reached.

## Commit messages

Use Conventional Commits with the GitHub issue number, for example:

```text
feat(matrix): add cached room boundary (#42)
```

Keep commits coherent. A commit should build and test whenever practical; temporary broken commits must be fixed before review.

## Pull-request quality bar

A reviewer must be able to answer:

- What user or engineering outcome changes?
- Why does this design fit the documented boundaries?
- How was it tested?
- What is deliberately left for later?
- Does the change introduce security or privacy risk?
- Which existing components were reused, why any new abstraction exists, and what obsolete code was removed?
- Was the complete diff reviewed for duplication, dead code, abandoned scaffolding, stale docs, and unfinished refactoring?

The detailed rules are in [AGENTS.md](AGENTS.md), [docs/architecture.md](docs/architecture.md), and the focused [.agents/skills](.agents/skills/README.md). A green build is required but does not replace codebase-health review.
