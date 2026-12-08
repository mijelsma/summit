# Contributing

Thank you for helping build Summit.

## Development flow

1. Select or create a focused GitHub issue. Search existing issues and PRs first; keep one coherent outcome per issue.
2. Synchronize from `origin/main` and work on an issue-numbered branch.
3. Implement and test the change. Use `cargo xtask fast` for local feedback.
4. Inspect the full diff and affected callers. Record automated checks, actual
   platform tests and remaining verification in the linked pull request.
5. Commit with a Conventional Commit and issue number. Use a draft PR while
   evidence or review is pending. Re-run affected checks after review fixes.
6. Keep the issue state accurate. The owner decides when to merge.

GitHub Issues and Milestones are the source of truth for approved work and
release scope. Multica tickets use the intake, approval, and review steps in
[AGENTS.md](AGENTS.md#multica-handoffs). Open milestones hold agreed release
scope; closed or retired milestones remain historical records. Unscheduled
features remain backlog issues. Agents
may create and update issues, labels, milestones, branches, commits, pushes, and
draft or ready pull requests. The owner decides on releases, deployments, paid
services, and when 0.1.0 is ready.

On Linux, install the ALSA development headers and libclang before building the
native shell. The device adapters use ALSA for audio and Video4Linux headers for
camera enumeration. On Debian-based systems the packages are
`libasound2-dev`, `libclang-dev`, and `linux-libc-dev`.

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

The detailed rules and skill router are in [AGENTS.md](AGENTS.md). The workflow
materials tracked in GitHub include the project skill gap. Record the checks
that ran and any missing verification in the PR. [Workflow materials](https://github.com/mijelsma/summit/issues/5)
