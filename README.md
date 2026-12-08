# Summit

A Matrix workspace client for desktop and web, built in Rust with GPUI, GPUI Kit,
and matrix-rust-sdk.

## Current status

- Home, DMs and Activity in a responsive workspace shell.
- Homeserver discovery, Matrix password sign-in and advertised browser sign-in.
- Joined channels, DMs, message synchronization, a multiline composer and
  attachments.
- Encrypted Matrix SDK stores with native credential storage and same-origin
  browser session restoration.
- Local message alerts with per-account working hours, sound, and preview
  preferences. Preferences can send a test notification. Message text previews
  are opt-in and limited to unencrypted rooms. On macOS, the Dock can show
  unread activity and bounce for incoming alerts.

Ordinary sign-out retains the encrypted Matrix store on this device. The account
menu has a separate, confirmed action for removing retained data for a
signed-out account.

GitHub is the source of truth for scope and progress.
[Issues](https://github.com/mijelsma/summit/issues) ·
[Milestones](https://github.com/mijelsma/summit/milestones) ·
[Release verification](https://github.com/mijelsma/summit/issues/31)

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
providers advertised by the homeserver. When the server supports both methods,
select **Use a Matrix password** to open the password form. The form opens
directly on servers that only support password sign-in.

After signing in, use the sidebar for joined channels, direct messages, and
groups. The workspace switcher shows each saved account's homeserver and
Matrix ID and marks the active workspace. A recently loaded photo can be restored
after a restart. Accounts with an unavailable photo use initials. **Add
workspace** opens the sign-in dialog for another account.

Select your avatar to open **Profile and account**, edit your display name or
profile picture, and manage your Matrix account. **Edit status** lets you change
availability or set and clear a status message on homeservers that support it.
Open **Preferences** from your
avatar, the workspace header, or with Command+, on macOS and Ctrl+, on other
platforms. **Availability** lets you choose notification days and hours for the
active account on this device. **Notifications**
contains this device’s alert controls and the current conversation’s Matrix
notification rule. Use the avatar’s Notifications menu to pause or resume
alerts. **Appearance** saves Light, Dark or System on this device. Controls for
upcoming features are disabled.

### Search messages in a conversation

Open the search button in the conversation header and submit a search term.
Results include older messages available to your account. Scroll through the
results to load more, and select a message to open it in context.

Summit searches unencrypted conversations on the Matrix homeserver. Summit
Desktop searches encrypted conversations in an encrypted local index. On a
fresh install, available encrypted history becomes searchable as Summit
downloads and decrypts it in the background. Use Desktop to search encrypted
messages. Clear local message history to remove the local index.

### GIFs

To search for animated GIFs, open **Preferences → Messages & media**, enable
online GIF search, and save your own [GIPHY API key](https://developers.giphy.com/).
Summit ships without a key and starts with online GIF search disabled. The
preference is local to your desktop installation or browser origin. Open **GIF**
in the composer and type a search. Results appear one second after you stop
typing. Press Enter to search immediately. Scroll down for another page, or scroll back up
through the same results. Choose a tile and select **Attach GIF**. Send the staged
file as a Matrix image. Recipients use their Matrix client to open it and need
no GIPHY key.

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
the package into the matching path of a static HTTPS origin. Serve WASM as
`application/wasm` and the manifest as `application/manifest+json`. Omit
`--base-path` to build for the origin root.

On HTTPS, use the browser’s install command for Summit. Choose the window
launch mode in the browser app settings when offered. Each deployment path
has its own installation. Keep the path the same across updates to preserve
the installed app’s identity.

The workspace UI direction and delivery plan are tracked in GitHub.
[Workspace UI](https://github.com/mijelsma/summit/issues/13)

Use the fast local gate during development. The complete gate is reserved for
the 0.1.0 release-readiness check or an explicit owner request while automatic
CI is paused:

```sh
cargo xtask fast
cargo xtask ci
```

The fast gate checks formatting, native workspace compilation, skill/router
structure and Cargo dependency boundaries. The complete gate adds Clippy,
workspace tests and stable-Rust WASM compilation. Record platform runtime
verification in the relevant pull request. The availability of workflow
materials is tracked in GitHub. [Contributing](CONTRIBUTING.md) ·
[Agent instructions](AGENTS.md) ·
[Workflow materials](https://github.com/mijelsma/summit/issues/5)

## License

Summit is free software licensed under the GNU Affero General Public License v3.0 only (`AGPL-3.0-only`).

The browser bundle includes Noto Sans CJK under the SIL Open Font License 1.1.
Its license and pinned source details are in
[`crates/shell/assets/fonts`](crates/shell/assets/fonts).
