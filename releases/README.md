# Desktop releases

## Build all three systems together

Push the desired source commit to main. From the repository root, run
`npm run release:all` (requires Python 3 and authenticated GitHub CLI), or
open GitHub → Actions → **Desktop packages** → **Run workflow**. Standard
native GitHub-hosted runners build the same commit in parallel:

| Platform | ZIP contents | Separate packages |
| --- | --- | --- |
| macOS universal | OfferSteps.app (Apple silicon + Intel) | DMG |
| Windows x64 | NSIS installer and portable EXE | Both EXEs |
| Linux x64 | AppImage, DEB and RPM | All three packages |

Every platform publishes a versioned archive, native packages, SHA-256
manifest and full source commit. The macOS archive also has the separate
main-executable checksum. A final job accepts only all three complete,
verified artifacts of the same version and commit. Download the final
**OfferSteps-all-platforms-…** artifact from the successful workflow run.
The workflow only uploads temporary Actions artifacts (7 days), never
creates a public GitHub Release or tag.

Run the following on the Mac, using the numeric run ID from the Actions
run URL, to put the full verified set in this project's release folder:

```sh
npm run release:fetch -- RUN_ID
```

This downloads and validates the complete artifact before advancing
`releases/latest/` atomically. Its subfolders are `macOS-universal/`,
`Windows-x64/` and `Linux-x64/`. `RELEASE.json` records the version and
full Git SHA. `SHA256SUMS.txt` lists all files in the three platform
folders, including their individual checksum manifests. On macOS/Linux,
verify everything from inside this directory:

```sh
cd releases/latest
shasum -a 256 -c SHA256SUMS.txt
```

Each platform folder can be distributed independently with its own
`SHA256SUMS.txt`. The ZIP has the same packages as the individually
available downloads. The macOS app is ad hoc signed and not notarized; the
portable Windows EXE requires an installed WebView2 runtime. Building a
package is not a claim of runtime compatibility on every operating system.

## Build just this Mac

For a quick native-only build without GitHub Actions:

```sh
npm ci
npm run release:macos
```

The script builds the current Mac architecture from clean committed
sources. It verifies the signed app, ZIP and disk image, extracts the ZIP
and checks the main executable hash. It updates `latest-macos/`, not the
combined `latest/`. Older generations are retained under `builds/`.
The first (pre-matrix) local release remains accessible in its generation
folder. A failed or incomplete release never advances the corresponding link.
Do not build concurrently. If interrupted and `.publish.lock` remains,
check that no release is running before removing an empty lock directory.

See the [packaging guide](../docs/packaging.md) for platform installation
details, Gatekeeper and manual builds. Generated packages are ignored by
Git; publishing a local package as a public GitHub Release remains manual.
