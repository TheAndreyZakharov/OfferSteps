# Running OfferSteps

Install Node.js with npm, stable Rust with Cargo and the
[Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/).
Run these commands from the repository root.

```sh
npm ci
npm run tauri -- dev
```

The desktop command starts Vite on 127.0.0.1:1420 and opens the Tauri window.
Opening Vite alone does not provide the Rust commands or database.

On macOS, build the ad hoc signed application and verify its signature:

```sh
npm run tauri -- build --bundles app
codesign --verify --deep --strict src-tauri/target/release/bundle/macos/OfferSteps.app
```

The default hot-reload command uses the production identifier and normal
local database. On macOS its path is
`~/Library/Application Support/com.theandreyzakharov.offersteps/offersteps.sqlite3`.
For synthetic data, use `npm run build:dev` and open
`dev/OfferSteps DEV.app` instead. This dedicated arm64 app uses a separate
identifier and persistent local profile; it never shares the normal database.
See the [DEV guide](../dev/). For automated storage tests run
`cargo test --manifest-path src-tauri/Cargo.toml` with in-memory fixtures.

## Editor checks

Run `npx playwright install chromium` once, then `npm run test:ui`.
The test loads built assets in Chromium with a simulated Tauri bridge and
synthetic records. Rust tests separately exercise the editor payload against
SQLite in memory. Check the native WebView separately before distributing.

## Synthetic workload

Run the following command from the project root. Add `--release` before the
test name for optimized Rust and SQLite timings.

```sh
cargo test --manifest-path src-tauri/Cargo.toml measure_local_workload -- --ignored --nocapture
```

The test creates a temporary database with 10,000 applications, 100,000
status events and 10,000 stage snapshots. It checks result counts and prints
median times across seven runs per operation. It excludes frontend rendering,
IPC, production disk access patterns and WebView startup.

See [Packaging OfferSteps](packaging.md) for the ad hoc macOS app and DMG,
Windows and Linux packaging, and the manual artifact workflow.

For safe native smoke tests and measured query timings, follow the
[isolated macOS QA procedure](native-qa.md) rather than opening the normal
application with fixtures.

## Local checks and contributions

Run the following at the repository root before committing a change:

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

Use synthetic fixtures only. Keep the app offline, never commit personal
records, secrets, databases or generated packages, and preserve the owner
identity and commit conventions in the [product plan](plan.md) (section 12).
