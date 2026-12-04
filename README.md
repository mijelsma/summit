# Matrix Workspace Client

A fast, native, desktop-first Matrix client with a familiar workspace interface. The application is written in Rust with GPUI, GPUI Kit, and matrix-rust-sdk. It does not use a browser engine, React, Tauri, Electron, or a webview.

## Current status

This repository is at its first bootstrap milestone. It currently provides:

- runnable native and browser GPUI applications;
- a Slack-style workspace and conversation shell;
- shared UI tokens/components, responsive desktop/narrow layouts, and a real
  multiline GPUI Kit composer;
- a virtualized synthetic-data timeline and lightweight component gallery;
- a UI-independent Rust domain model with tests;
- credential-free homeserver and supported sign-in-method discovery from the
  workspace shell, backed by matrix-rust-sdk;
- password authentication through an application-owned boundary; and
- encrypted persistent Matrix SDK stores, including native OS-credential storage
  and same-origin browser session restoration backed by IndexedDB.

Synchronization, message sending, SSO, and production encryption/recovery are not
implemented yet. Ordinary sign-out keeps the encrypted SDK store. On desktop and
in the browser, a separate explicitly confirmed action removes only the validated
last signed-out account store. Browser persistence is less isolated than an OS
keychain; its security and clearing behavior are documented in
[docs/architecture.md](docs/architecture.md). GitHub
[Milestones](https://github.com/mijelsma/matrix-workspace-client/milestones) and
linked Issues are the planning source of truth; [docs/roadmap.md](docs/roadmap.md)
is a navigation index.

## Technology

- Rust 1.100.1 (pinned)
- [GPUI Kit 0.12.0](https://github.com/longbridge/gpui-kit), which supplies its compatible GPUI version
- [matrix-rust-sdk 0.20.0](https://github.com/matrix-org/matrix-rust-sdk) for Matrix infrastructure

## Run locally

Install Rust with `rustup`, then run:

```sh
cargo run -p matrix-workspace-shell
```

On macOS, use a consistently signed local app for a remembered Matrix session.
If you have one Apple Development signing identity installed, build it with:

```sh
cargo xtask mac-dev --sign "Apple Development"
open target/macos-dev/Summit.app
```

With more than one matching identity, pass the full name of the one you want.
Reopen the same app for everyday use and rebuild it with the same identity when
you want newer code. macOS may ask you to authorize the newly signed app on
first use. The bare Cargo executable is ad-hoc signed, so approval need not
survive a rebuild. No Matrix storage or access controls are changed by either
build command.

Select **Sign in** on the welcome screen to open the Matrix sign-in dialog.
Enter your homeserver and select **Check server**. Summit offers the browser
providers advertised by the homeserver. A Matrix password is available on
password-only servers and as a fallback after browser sign-in fails on servers
that also support passwords.

After signing in, use the sidebar for joined channels, direct messages, and
groups. The workspace switcher shows each saved account's homeserver and
Matrix ID and marks the active workspace. A loaded account photo remains
available in the switcher for recently used workspaces while Summit is running.
Accounts without a loaded photo use initials. **Add workspace** opens the same
sign-in dialog for another account.

Select your avatar to open **Profile and account**, edit your display name or
profile picture, and manage your Matrix account. In **Notifications** you can
pause alerts, resume them, and edit your daily working hours. Settings apply
locally per account. Previous versions still use the same alert opt-in but
cannot apply pause or working-hours settings. Those settings remain available
when you return to a version that supports them.

Use the development views to inspect the synthetic workspace and shared components.

```sh
cargo run -p matrix-workspace-shell -- --preview
cargo run -p matrix-workspace-shell -- --preview --narrow
cargo run -p matrix-workspace-shell -- --gallery
cargo run -p matrix-workspace-shell -- --gallery --narrow
```

Probe Matrix homeserver discovery without credentials:

```sh
cargo run -p matrix-workspace-matrix --example probe_homeserver -- matrix.org
```

Run the same workspace shell in a browser with
[Trunk](https://trunkrs.dev/):

```sh
cargo install trunk --locked
trunk serve --open
```

The browser opens the same Rust/GPUI Matrix workspace. Append `?preview=1` to the
local URL to open the synthetic workspace. The preview has no Matrix account
or network services.

To build a local static web candidate from the committed revision:

```sh
cargo xtask web-package --help
cargo xtask web-package --base-path /summit/
```

The archive and `SHA256SUMS` are written under `target/candidates/`. Extract
the package into the matching path of a static HTTPS origin, with
`application/wasm` for WASM. Omit `--base-path` to build for the origin root.
The command does not publish or deploy the bundle.

The current UI direction and feedback questions are in
[docs/design/ui-direction.md](docs/design/ui-direction.md).

Use the fast local gate during development. The complete gate is reserved for
the 0.1.0 release-readiness check or an explicit owner request while automatic
CI is paused:

```sh
cargo xtask fast
cargo xtask ci
```

The fast command checks formatting, native workspace compilation, the skill/router structure, and Cargo dependency boundaries. The full command additionally verifies Clippy, workspace tests, and stable-Rust WASM compilation before a pull request is marked ready. Neither replaces target-specific runtime checks. See [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md), and [docs/architecture.md](docs/architecture.md) before making a change.

## License

Matrix Workspace Client is free software licensed under the GNU Affero General Public License v3.0 only (`AGPL-3.0-only`).

The browser bundle includes Noto Sans CJK under the SIL Open Font License 1.1.
Its license and pinned source details are in
[`crates/shell/assets/fonts`](crates/shell/assets/fonts).
