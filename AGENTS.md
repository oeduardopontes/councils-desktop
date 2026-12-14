# Councils Desktop — Agent Handoff

Last updated: 2026-12-14. The web repo has the fuller project handoff at
https://github.com/oeduardopontes/councils/blob/main/AGENTS.md.

## What this is

A local-first macOS app for building a council of minds and asking them for advice. Tauri 2 + Rust + React/Vite. No Node process, no local HTTP server, no account.

The user's current scope:

- Ask for a name and a Gemini API key on first run. No email or password.
- One fixed table, **The Long View**: Marcus Aurelius, Ada Lovelace, Niccolò Machiavelli.
- Stream three openings, one rebuttal each, then a synthesis with consensus, fault lines, “what moved”, the sharpest objection, recommendation, next actions, and open questions.
- Local SQLite history and settings.
- Persona/table CRUD, other providers, Windows/Linux, signing, and notarization are later.
- **No Keychain for now.** The key is a private `0600` file.

## Current state

- Version **0.1.4**, last functional commit `a141f02`.
- CI green on `macos-latest`; 9 Rust tests.
- Build output, Rust toolchains, `node_modules`, and test data were removed to shrink the project. Reinstall before running.
- App artifact (ignored by git): `artifacts/Councils-0.1.4-aarch64.zip` if present locally, or the CI artifact / release asset.
- The folder is small (about 13 MB for both repos) and the working trees are clean.
- **Not yet confirmed:** a successful real Gemini round after 0.1.4. The user's last reports were a 404 for a retired model, a 503 capacity error, and a Keychain prompt. All three have fixes; the live round still needs confirmation.

## Architecture

```
src/                     React 19 + Vite + Tailwind 4
  screens/               Onboarding, Table, Session, Settings
  components/            Seal, TurnBlock, SynthesisPanel
  lib/                   types, IPC wrappers, browser-only dev mock
src-tauri/src/
  db.rs                  schema, queries, default model + migration
  seed.rs, personas.json three seated personas
  gemini.rs              SSE streaming, JSON mode, model list, retries
  council.rs             prompts, parallel rounds, synthesis
  commands.rs            Tauri command surface
  state.rs               SQLite, key, running tasks
  secrets.rs             gemini.key (0600) in the app data folder
  selftest.rs            debug-only IPC/DOM self-test
```

- The webview talks to Rust through `invoke` and listens on `council://event` (NDJSON-like event stream over Tauri events).
- SQLite: `~/Library/Application Support/com.councils.desktop/councils.db`.
- Key file: `~/Library/Application Support/com.councils.desktop/gemini.key`, mode `0600`.
- App identifier `com.councils.desktop`; product name `Councils`.
- Default model: `gemini-3.8-flash`. Old `gemini-2.5-flash` settings migrate automatically.
- Model discovery: `list_gemini_models` calls `GET /v1beta/models?pageSize=200` and filters to `generateContent`.
- Gemini 3.x thinking tokens count against the output budget; current limits are 3000 / 2000 / 6000 tokens for openings / rebuttals / synthesis.
- 429/500/502/503/504 are retried three times with exponential backoff and jitter before surfacing an error.
- `MAX_TOKENS` is a partial answer, not an error.

## Commands

```bash
pnpm install
./node_modules/.bin/tauri dev          # use the direct binary
./node_modules/.bin/tauri build --bundles app
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml
```

- Rust must be installed via rustup; it is not in this cleaned workspace.
- Node 24+, pnpm 11, Xcode CLI tools.
- `pnpm tauri ...` mangles arguments under pnpm 11; use `./node_modules/.bin/tauri`.
- Building a DMG (`tauri build` without `--bundles app`) failed inside the DSH sandbox at `hdiutil create`; it should work in a normal macOS shell.

### Dev helpers

```bash
# Debug mock, no Gemini key needed
COUNCILS_MOCK=1 COUNCILS_DATA_DIR="$PWD/.data" ./node_modules/.bin/tauri dev

# Debug self-test of state + council + webview IPC/DOM
COUNCILS_MOCK=1 COUNCILS_SELFTEST=1 COUNCILS_DATA_DIR="$PWD/.data-test" \
  ./node_modules/.bin/tauri dev
```

- The self-test writes `selftest.json` and `ipc-probe.txt` into the data dir, then exits.
- The Vite UI has a browser-only mock in `src/lib/mock.ts` for design work; in a plain browser, IPC calls use that instead of Tauri.
- Use `COUNCILS_DATA_DIR` in the sandbox; the real app defaults to Application Support.
- Never commit `.data*`, `artifacts`, `node_modules`, `src-tauri/target`, `.cargo`, `.rustup`, or `gemini.key`.

## Packaging

1. Bump the version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json`.
2. Run `pnpm build`, `cargo test`, and `./node_modules/.bin/tauri build --bundles app`.
3. Zip:
   ```bash
   ditto -c -k --norsrc --keepParent \
     src-tauri/target/release/bundle/macos/Councils.app \
     artifacts/Councils-<version>-aarch64.zip
   ```
4. Commit and push. The macOS workflow builds the app and uploads `Councils.app`.
5. The zip is ignored by git and belongs in a GitHub release.

## Gotchas

- **Keychain was deliberately removed.** Unsigned/ad-hoc builds triggered a login keychain password prompt on every launch. The key file is `0600`; do not bring Keychain back until the app has a stable signature, and make it an option if you do.
- **CI runner:** use `macos-latest`; `macos-14` was rejected by the current runner configuration.
- **Node 20 deprecation notices** in CI are annotations, not failures.
- **Seed has 3 personas, not 5.** The plan mentions five; only the seated three are in `personas.json`.
- **`ipc_probe` remains in release** for the debug self-test's use. Harmless local file write; remove it if you want a smaller surface.
- **The browser mock is debug-only** and must not mask real IPC regressions; the self-test covers the real path.
- **No sharing or auto-update.**

## Next steps

1. Get a confirmed live Gemini round on 0.1.4. If 503s persist, try another Flash model from the in-app full list. If a listed model still 404s, capture the exact model id + error.
2. Persona/table CRUD and a seat picker. The schema supports multiple councils/personas already; seed Seneca and Mary Wollstonecraft too.
3. Provider abstraction for Anthropic/OpenAI/OpenRouter/Ollama.
4. Windows/Linux builds (key file permissions, `open` command, app paths, Tauri bundles).
5. Signing/notarization, then optionally return the key to Keychain.
6. DMG/auto-update, then sharing/sync only if asked.

## References

- Web project handoff: https://github.com/oeduardopontes/councils/blob/main/AGENTS.md
- Web app: https://github.com/oeduardopontes/councils
- Plan: https://github.com/oeduardopontes/councils/blob/main/docs/DESKTOP_PLAN.md
- Screenshots: `docs/screenshots/`
