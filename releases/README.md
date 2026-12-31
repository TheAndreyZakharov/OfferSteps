# Local releases

Run from the repository root on macOS, after committing your changes:

```sh
npm ci
npm run release:macos
```

The command builds the **current Mac's architecture** from the clean current
Git commit. It creates a signed app bundle, ZIP (with macOS resource metadata
preserved), and DMG; verifies the app and disk image; extracts the ZIP and
checks its app signature and executable hash; and publishes the verified
files in this directory. It does not install, launch or notarize the app.

Open `latest/` in Finder for the most recent successful local
release:

- `OfferSteps-<version>-macOS-<arch>-<commit>.zip` — zipped application.
- Matching `.dmg` — optional drag-to-Applications installer.
- `SHA256SUMS.txt` — SHA-256 checksums of the ZIP and DMG.
- `APP_EXECUTABLE_SHA256.txt` — checksum of the executable *inside* the app,
  not of the app directory.
- `RELEASE.txt` — version, architecture, full source commit, and packaging
  time in UTC.

Verify both downloads:

```sh
cd releases/latest
shasum -a 256 -c SHA256SUMS.txt
```

Extract the ZIP with Finder or `ditto -x -k`. From the directory containing
the extracted `OfferSteps.app`, use `shasum -a 256 -c` with the absolute
path to `APP_EXECUTABLE_SHA256.txt` and run:

```sh
codesign --verify --strict --deep OfferSteps.app
```

`latest` points to a complete generation under `builds/`. A successful
release atomically advances that link, keeping older generations; a failed
build never replaces it. Do not build concurrently. If an interrupted
command leaves `.publish.lock`, check no release is running before removing
the empty lock directory. Once you have retained any archives you need, you
can remove older generations not referenced by `latest`.

The app is ad hoc signed and not notarized. See [packaging guidance](../docs/packaging.md)
for Gatekeeper and other platforms. Generated releases are ignored by Git;
use the ZIP/DMG and checksum manifest when you intentionally publish a
GitHub Release. Merely packaging locally does not publish anything.
