# Desktop releases

## Build the complete release from an Apple silicon Mac

After pushing the desired source commit to main, run:

```sh
npm run release:all
```

Requires Node/npm, Rust, the local macOS Tauri prerequisites, Python 3 and
authenticated GitHub CLI. The command builds macOS on this Mac and dispatches
only Windows and Linux to standard GitHub-hosted native runners. Both use
the exact same clean source commit:

| Platform | ZIP contents | Separate packages |
| --- | --- | --- |
| macOS arm64 (local) | OfferSteps.app | DMG |
| Windows x64 (GitHub) | NSIS installer and portable EXE | Both EXEs |
| Linux x64 (GitHub) | AppImage, DEB and RPM | All three packages |

Intel Macs are not a release target. No GitHub macOS runner is used.
To rebuild the isolated local DEV app first, use `npm run build:everything`
from the same clean commit. See the [DEV guide](../dev/). The DEV bundle and
synthetic data are excluded from public distributable packages.
The command prints the workflow URL/run ID before the local build, waits for
both remote jobs, downloads their verified artifact, combines it with the
matching signed local app, and updates `releases/latest/` atomically.

If interrupted, resume the same run after returning to its original clean
commit (without rewriting history):

```sh
npm run release:fetch -- RUN_ID
```

It reuses a verified local Mac package of that exact SHA or builds it,
waits for the successful remote run, and verifies the downloaded ZIP and
checksums before combining. A failed or canceled run never advances
`latest`. Actions retains the Windows/Linux artifacts for seven days; it
never publishes a public GitHub Release or tag.

## Files in the full release

- `macOS-arm64/`, `Windows-x64/`, `Linux-x64/`: versioned platform
  ZIPs, native packages, each platform's `SHA256SUMS.txt` and source
  metadata. macOS also includes the main-executable checksum.
- `OfferSteps-<version>-all-platforms-<sha>.zip`: all three platforms in
  one archive, with source manifest and internal `PAYLOAD_SHA256SUMS.txt`.
- `RELEASE.json`: exact source commit, version and platform list.
- `SHA256SUMS.txt`: outer SHA-256 manifest for every payload file, metadata
  and the complete ZIP. It does not hash itself.

Verify the downloaded release from inside the latest directory:

```sh
cd releases/latest
shasum -a 256 -c SHA256SUMS.txt
```

After extracting the complete ZIP, verify the extracted contents with
`shasum -a 256 -c PAYLOAD_SHA256SUMS.txt`. Individual platform folders can
also be distributed with their own checksum manifest.

## Mac-only release

```sh
npm run release:macos
```

Builds only the local Apple silicon app, ZIP and DMG; verifies its ad hoc
signature, archive extraction, executable checksum and disk image; updates
`latest-macos/` without replacing the complete `latest/`. Older verified
generations remain under `builds/`. Do not run concurrent local releases.
If interrupted with `.publish.lock` remaining, confirm that no release is
running before removing an empty lock directory.

See the [packaging guide](../docs/packaging.md) for platform prerequisites
and installation details. Artifacts are deliberately ignored by Git.
Installing the app or publishing a public GitHub Release is a separate step.
