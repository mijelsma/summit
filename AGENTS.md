# Summit: agent instructions

Build the existing Slack/Mattermost-inspired Matrix client. Work autonomously
inside approved scope, preserve unrelated local changes, and never weaken a
requirement or claim verification that did not happen.

## Hard rules

- Application logic and UI are Rust. Rendering is GPUI; Matrix integration is
  `matrix-rust-sdk`. Desktop and web remain required. Do not substitute the
  stack, add a JavaScript frontend, or introduce paid agent/model services
  without product approval.
- Keep domain and application code independent of GPUI and concrete
  infrastructure. UI code must not call Matrix SDK or ORM APIs directly.
- Treat the Slack-inspired workspace character as a 0.1.0 product requirement.
  Follow the UI direction below and the owning issue. Reuse shared tokens and
  components, exercise desktop and narrow layouts, and distinguish visual
  inspection from compilation.
- Search before adding code. Give behavior one clear owner; refactor an existing
  implementation when it fits. Do not add near-copies, workaround flags,
  speculative abstractions, forwarding layers, god objects, or dumping grounds.
- Keep modules and components cohesive. Give each significant public struct,
  trait, model, or enum its own clearly named file; small private supporting
  types, associated implementations, and related tests may remain together.
- Keep one source of truth per state category. Separate ephemeral UI,
  application, persisted, and Matrix SDK-owned state. Own async cancellation,
  subscriptions, stale results, and cleanup; never block rendering.
- Let Matrix SDK own its stores. Put application-owned persistence behind
  infrastructure boundaries, with an established Rust ORM and versioned
  migrations only when relational storage is genuinely required.
- Never expose credentials, tokens, recovery material, encryption keys, or real
  decrypted messages. Never silently reset encryption identity or keys.
- Leave touched code cleaner. Before review, inspect the complete diff and
  affected callers; remove duplicate or superseded code, dead paths, unused
  items/dependencies, abandoned scaffolding, commented-out code, and stale docs.
  Do not hide unused code with `allow(dead_code)`.
- Explain non-obvious invariants, state transitions, async coordination,
  transactions, and protocol workarounds. Comments explain intent, not syntax.
- Write deterministic tests for changed behavior. Cover the affected loading,
  failure, cancellation, keyboard and account-switch paths when applicable.
- When a second or third surface needs the same UI behavior, refactor the
  existing component into a shared owner with explicit inputs. Reuse its
  interaction and accessibility behavior and remove the superseded copies.
  Extract around an actual shared responsibility and keep feature-specific
  policy with its caller.

Detailed architecture and health rules are in
[matrix-architecture](.agents/skills/matrix-architecture/SKILL.md) and
[docs/architecture.md](docs/architecture.md).

## Workspace UI direction

- Use Slack and Mattermost as references for interaction and hierarchy. Give
  Summit its own palette, spacing, icons and visual treatment.
- Keep Home, DMs and Activity in one global navigation system. On desktop
  separate the destination rail, sidebar and conversation. At narrow widths
  give the current task the screen and preserve a clear route back.
- Keep workspace switching, add-account, profile, availability and Preferences
  in dedicated surfaces. Preserve the active conversation and draft during
  workspace setup. Prefer advertised browser sign-in where supported and make
  capability limits visible.
- Keep visual and motion decisions in the UI system. Test focus, keyboard
  access, reduced motion and representative synthetic data. Keep scroll and
  rendering work bounded. Show controls for available actions.

## GitHub workflow and authority

- GitHub Issues and Milestones are the sole planning system. Search issues and
  PRs before creating work; every non-trivial change needs one focused issue with
  outcome, scope, acceptance criteria, dependencies, exclusions, and verification.
- Broad roadmap issues are parents, not automatically executable tasks. Before
  implementing one, split it into focused child issues where needed, preserve
  parent acceptance coverage, and identify the next unblocked vertical slice.
  Do not silently drop release requirements while splitting work.
- Use a branch and linked pull request for Summit changes. Sync from `main`,
  keep one issue per coherent change, and use Conventional Commits with
  `(#<issue>)`. Publish a draft when evidence or review is pending. The owner
  configures CodeRabbit and decides when to merge.
- Agents may create/update issues, labels, milestones, branches, commits, pushes,
  and draft/ready PRs. Merge, releases, deployments, paid services, and declaring
  0.1.0 reached remain human decisions. Never force-push or delete `main`.
- Record reproducible bugs, missing acceptance coverage, separate architecture
  problems, material technical debt, and platform blockers as actionable issues.
  Include evidence and verification; do not file speculative spam.
- Keep GitHub pipelines off at the owner's request. Run local verification and
  follow actual PR review comments. Reapply the affected checks after review
  changes and keep separate worktrees for unrelated pending PRs.

## Mandatory execution and review gates

- Every implementation task must read and apply `matrix-architecture` and
  `matrix-verify`, including ordinary features and bug fixes. Every UI task must
  also read and apply `matrix-ui`.
- `matrix-issue-to-pr` composes those gates for the PR path, and
  `matrix-follow-pr` must reapply affected gates after PR fixes. A routing-table
  entry alone is not evidence that the procedures are implemented or followed.
- Before adding code, search for existing behavior and its owner. Before review,
  inspect the entire diff and affected callers; account for reuse, new
  abstractions/dependencies, removed obsolete code, and remaining debt.
- In each PR, briefly record those codebase-health findings and link significant
  unrelated debt to an issue. Do not mark the change ready with known duplication,
  dead code, or unfinished refactoring introduced by the change.
- Use separate reviewer context when available. Record whether review was
  independent or self-review; absence of posted review findings is not proof
  that a review happened.
- Verify referenced skill files and check implementations, not merely their
  existence or Markdown structure. Report missing behavior as a workflow gap.

## Required checks

During draft implementation, run the fast local gate for compact feedback:

```sh
cargo xtask fast
```

Before declaring 0.1.0 ready, or when the owner requests the complete gate, run:

```sh
cargo xtask ci
```

The fast gate covers formatting, native workspace compilation, skill/router
validation, and Cargo dependency-boundary checks. Use narrower checks during
ordinary development. The complete gate covers
formatting, Clippy with warnings denied, workspace tests, skill/router
validation, stable-Rust WASM compilation, and dependency-boundary checks. Inspect
the actual implementation before claiming coverage; skill/router validation alone
does not establish skill behavior. Cargo dependency checks cannot prove semantic
ownership or lack of duplication. Platform compilation and runtime evidence
remain distinct; follow [matrix-verify](.agents/skills/matrix-verify/SKILL.md).
A manual GitHub CI run adds the macOS gate plus Linux and Windows compilation;
GitHub workflow execution stays off until the owner explicitly requests it.
A green build does not prove maintainability: the explicit codebase-health review
above is also mandatory.

A compiled WASM library is not a runnable web client. Foundation acceptance must
include browser startup and representative input/rendering behavior; Matrix,
encryption, and persistence require their own real integration evidence. Keep
unverified criteria visible and linked to the responsible issue.

## Skill router

Read and follow the matching `SKILL.md`; compose them when the task spans phases.
Track unavailable workflow material in [issue #5](https://github.com/mijelsma/summit/issues/5)
and record exactly which checks could run.
These are project instructions, not application commands or guaranteed automatic
triggers. Discovery details are in [.agents/skills/README.md](.agents/skills/README.md).

| Work | Skill |
| --- | --- |
| Discover, refine, prioritize, or create issues | `matrix-plan-work` |
| Use the explicit branch/PR path for an issue | `matrix-issue-to-pr` |
| Design, refactor, dependency boundaries, health review | `matrix-architecture` |
| Design or review workspace UI, components, states, and responsiveness | `matrix-ui` |
| Automated tests, runtime checks, platform/Matrix evidence | `matrix-verify` |
| Follow a pushed PR through CI and review | `matrix-follow-pr` |
| Own one task end to end through verified integration | `matrix-full-stop` |

Maintain `README.md`, `CONTRIBUTING.md`, `docs/architecture.md`, the GitHub-backed
roadmap index, consequential decisions, and `docs/handoff.md`. Keep implemented,
compiled, runtime-verified, merged, and released status distinct.
