# Verifying a macOS desktop build

## Keep fixtures out of the user's installation

Do **not** launch the normal development or release app with synthetic records
on a machine already used for job tracking. Give the QA app a different
bundle identifier, window title, product name **and** an empty application
data directory. A database backup is not a substitute for isolation.

1. Create a new private directory under the ignored project-local `target/`
   (one directory per run). Create a private, empty profile there. Refuse to
   use an existing profile. Run `npm run build` and copy `dist/` to a
   separate `www/` directory inside this run.
2. Write a local Tauri config override for the QA build. Set
   `productName` to `OfferSteps QA`, `identifier` to
   `com.theandreyzakharov.offersteps.qa`, `build.frontendDist` to the
   absolute copied directory, `build.beforeBuildCommand` to an empty
   string and `app.appDirectoriesOverride` to the fresh absolute profile
   directory. Under `app.windows`, copy the **entire** current macOS window
   definition and change only `title` and `incognito` (true) for the probe.
   Configuration arrays are replaced rather than appended. Keep this override
   and any probe instrumentation out of version control.
3. Build with `npm run tauri -- build --ci --bundles app --config
   /absolute/path/to/qa-config.json`. Use the same Cargo target as production
   but never build the two configurations concurrently. Copy the resulting
   **OfferSteps QA.app** into the run directory. Verify its Info.plist bundle
   identifier, configured profile path and `codesign --verify --strict --deep`
   before opening it. Never read or move the real database.
4. Launch this exact copied bundle with `open -n -W`. Match the live process
   by both the QA identifier and its bundle URL. Exercise create/edit/search,
   archive/restore and snapshot recovery with synthetic records; check
   persistence after relaunch. A private WebView intentionally does not test
   persistent WebView preferences or interrupted-session drafts: those are
   covered separately by the persistent Chromium context tests.
5. Close only the verified QA process. Keep or remove only the uniquely
   created run directory. Rebuild all production packages **without**
   `--config`. The QA bundle and its synthetic profile must never be shipped.

## Measuring performance

Use `cargo test --locked --release --manifest-path src-tauri/Cargo.toml
measure_local_workload -- --ignored --nocapture` for native query timings.
The fixture contains 10,000 applications, 100,000 status events and 10,000
stage snapshots; each figure is the median of seven calls. One Apple M2 run (8 CPU cores, 8 GiB unified memory)
on macOS 27.0.1 measured 0.92 ms for the first table page, 18.72 ms for
Cyrillic search, 84.23 ms for the basic funnel, 89.71 ms for the dashboard,
and **1.94 s for the full detailed cohort report**. These are database-layer
measurements, not an end-to-end UI latency or a guarantee on other hardware.

For a launch measurement, instrument only the copied QA frontend before its
entry script. Record launch-to-visible-table from the launch request until
the heading and the first page (or empty state) are present, plus two
animation frames. Measure empty first run, persisted reopen, and populated
10k/100k runs separately. Report warm launches as warm; do not label a
first launch on an already running Mac as a cold-disk measurement. Report
WebView memory separately from the main process when attributable. A clean
Apple silicon run does not establish older WebKit, Windows or Linux
compatibility. Intel Mac is outside the release scope.

A release QA build from these sources measured **2.06 s** to the empty table
on a fresh profile, missing the one-second goal. Reopening a persisted small
fixture took **0.55 s**. Three launches on the 10,000-application profile
took **0.58, 0.56 and 0.60 s**. The OS caches were not purged. The SQLite
database was 11,165,696 bytes, and both integrity checks passed. A 60-second
idle sample of the host process measured 0.18% of one core and 22.7 MiB RSS.
This does not establish the whole-app 80 MiB target: WebKit processes were
not reliably attributable. These results are specific to this Mac and build.
