# Packaging OfferSteps

Builds do not need a paid signing account. Compiling on a clean machine requires
network access for build tools and dependencies; the finished application is
designed to operate offline. Start with the [development setup](development.md)
and the [Tauri host prerequisites](https://v2.tauri.app/start/prerequisites/).
Run `npm ci` at the repository root.

## macOS

Use `npm run release:macos` to create a verified Apple silicon (arm64)
ZIP and DMG with checksums on the local Mac. For the complete release,
`npm run release:all` builds macOS locally and dispatches Windows/Linux
only to GitHub Actions. See the [releases directory](../releases/).
The lower-level build
and signature checks are:

```sh
CI=true npm run tauri -- build --ci --bundles app,dmg -- --locked
codesign --verify --strict --deep src-tauri/target/release/bundle/macos/OfferSteps.app
hdiutil verify src-tauri/target/release/bundle/dmg/*.dmg
```

The explicit CI environment setting also skips Finder automation for custom
icon positioning in the DMG. The app keeps its normal native interface;
packaging does not require permission to control Finder.

Intel Mac is not a release target.

Open the DMG and drag OfferSteps into Applications. The app is ad hoc signed:
its signature can be verified for integrity, but **does not identify a trusted
developer** and the build is not notarized. Gatekeeper may refuse the first
launch of a downloaded copy. Check the download source first. Only if you
trust that specific copy, use Apple's per-app option in **System Settings →
Privacy & Security** after trying to open it. Do not disable Gatekeeper.
See [Apple's guide](https://support.apple.com/en-us/102445).

## Windows and Linux

On a Windows x64 development host, use
`npm run tauri -- build --ci --bundles nsis -- --locked`. The installer is in
`src-tauri/target/release/bundle/nsis/`. The unpackaged `offersteps.exe` in
`src-tauri/target/release/` can run on a machine with the Microsoft Edge
WebView2 Runtime already installed. “Portable” here means no application
installer: it still stores records in the user's OS application-data directory,
not next to the executable. There is no commercial signing certificate.

On a Linux x64 build host with WebKitGTK 4.1 and the packaging prerequisites,
run `npm run tauri -- build --ci --bundles appimage,deb,rpm -- --locked`.
Find outputs in the corresponding subdirectories of
`src-tauri/target/release/bundle/`. Mark an extracted AppImage executable
before opening it. Distribution compatibility depends on system libraries;
test on the oldest distribution you intend to support.

## Inspecting artifacts before distribution

The **Desktop packages** manual GitHub Actions workflow builds only
Windows x64 and Linux x64 using standard native runners. It verifies
their archives and SHA-256 manifests, then uploads one combined remote
artifact for seven days. The local `npm run release:all` command compiles
Apple silicon on the Mac, waits for the remote run, validates the same
source commit on all three platforms, and creates the full local package
in `releases/latest/`. Resume with `npm run release:fetch -- RUN_ID`.
It never creates a public release or tag. Hosted runner usage
may count against the repository's Actions allowance. Only publish artifacts
after testing them on the intended systems, including a first launch with a
fresh OS user, creating a synthetic application, restarting offline, and
restoring a backup. Do not use a live job-search database for smoke tests.
