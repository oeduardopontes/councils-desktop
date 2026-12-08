# Councils Desktop

A local-first macOS app for convening a council of minds built from what people actually wrote.

This is the native counterpart to the [Councils web app](https://github.com/oeduardopontes/councils). It keeps the same editorial interface and the same idea — personas with evidence, independent openings, one rebuttal each, then a clerk's synthesis — but runs as a small Tauri application with no Node process, no account, and no local web server.

![Onboarding](docs/screenshots/onboarding.png)

## What this build does

- First run: asks for your name and a **Gemini API key**. No email, password, or registration.
- Validates the key, then stores it in a **user-only (0600) key file** — never in the SQLite database.
- Opens **The Long View**: Marcus Aurelius, Ada Lovelace, and Niccolò Machiavelli.
- Ask a question and watch:
  1. three openings stream in parallel,
  2. one rebuttal from each councillor after hearing the room,
  3. a synthesis with consensus, fault lines, **what moved**, the sharpest objection, recommendation, next actions, and open questions.
- Follow-up questions in the same session.
- Local history that survives quit and relaunch.
- Settings for name, key, model (with model discovery), and the data folder.

Everything is local except the calls to Gemini. There is no telemetry.

## What is not here yet

- Persona creation, editing, or deletion.
- Council creation or seat selection — the table is fixed.
- Anthropic, OpenAI, OpenRouter, or Ollama.
- Sharing, sync, or multi-device history.
- Windows or Linux builds.
- Code signing, notarization, or auto-update.
- A DMG in this repository; build it locally with the command below.

## Screens

| The table | A session |
| --- | --- |
| ![The table](docs/screenshots/table.png) | ![A session](docs/screenshots/session.png) |

## Requirements

- macOS 12 or later, Apple Silicon.
- Node.js 24+ and pnpm 11+.
- Rust stable (install with [rustup](https://rustup.rs)).
- Xcode command line tools.

## Development

```bash
pnpm install
./node_modules/.bin/tauri dev
```

> Use the direct binary. `pnpm tauri` can mangle arguments under pnpm 11; `./node_modules/.bin/tauri dev` is reliable.

### Demo mode without a key

Debug builds only:

```bash
COUNCILS_MOCK=1 ./node_modules/.bin/tauri dev
```

`COUNCILS_MOCK` is compiled out of release builds. The mock generates replies from the persona profiles so the interface can be exercised without a Gemini key.

### Development data directory

The packaged app writes to:

```
~/Library/Application Support/com.councils.desktop/councils.db
```

For development or a sandboxed environment, override it:

```bash
COUNCILS_DATA_DIR="$PWD/.data" ./node_modules/.bin/tauri dev
```

The override is available in every build, but the normal app path should be used outside development.

## Build

```bash
pnpm install
./node_modules/.bin/tauri build --bundles app
```

Output:

```
src-tauri/target/release/bundle/macos/Councils.app
```

The app is ad-hoc signed and **not notarized**. On another Mac, macOS may warn; right-click → Open, or:

```bash
xattr -dr com.apple.quarantine /Applications/Councils.app
```

To also produce a DMG on a normal macOS shell:

```bash
./node_modules/.bin/tauri build
```

The DMG is written to `src-tauri/target/release/bundle/dmg/`.

## Tests

```bash
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```

The Rust tests cover:

- schema creation and idempotent seeding of the default council;
- session, turn, reply, rebuttal, and synthesis round-trips;
- history passed into follow-up prompts;
- opening, rebuttal, and synthesis prompt assembly;
- mock rebuttal and synthesis shape.

A debug-only self-test (`COUNCILS_SELFTEST=1`, `COUNCILS_MOCK=1`) exercises the real Tauri state, the council round, and the webview → Rust IPC bridge, writing `selftest.json` into the data directory.

## Architecture

```
src/                     React 19 + Vite + Tailwind 4
  screens/               Onboarding, Table, Session, Settings
  components/            Seal, TurnBlock, SynthesisPanel
  lib/                   typed IPC, event types, dev mock
src-tauri/src/
  db.rs                  schema, queries, sessions/turns
  seed.rs + personas.json
  gemini.rs              streaming + JSON mode
  council.rs             prompts, parallel rounds, synthesis
  secrets.rs             private key file (0600)
  commands.rs            Tauri command surface
  state.rs               SQLite + key + running tasks
```

- No local HTTP server. The webview talks to Rust through `invoke` and listens on `council://event`.
- The Gemini key goes to Rust; the frontend only knows whether a key exists.
- SQLite uses `rusqlite` with bundled SQLite.
- The app is about 16 MB on disk.

## Data and privacy

- Profile, sessions, turns, replies, rebuttals, and syntheses live in one SQLite file.
- The Gemini key lives in `gemini.key` inside the app data folder, readable only by your user (mode `0600`).
- The only network destination is `generativelanguage.googleapis.com`.
- No analytics, crash reporting, or update pings.
- Replies are rendered as plain text, never HTML.

**Why not Keychain?** Early builds stored the key in macOS Keychain. Because the app is unsigned/ad-hoc signed, macOS could not reliably remember the permission and prompted for the login keychain password on launch. For the unsigned build, the key is a user-only file instead; when the app is properly signed, moving it back to Keychain is a small change.

## License

MIT. See [LICENSE](LICENSE).
