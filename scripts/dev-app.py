"""Build a signed, separate Apple silicon DEV app without touching user profiles."""
import ctypes
import importlib.util
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

spec = importlib.util.spec_from_file_location("desktop_release", Path(__file__).with_name("desktop-release.py"))
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)
ROOT = release.ROOT
NAME = "OfferSteps DEV.app"
IDENTIFIER = "com.theandreyzakharov.offersteps.dev"
PRODUCT = "OfferSteps DEV"
MARKER = "OFFERSTEPS_DEV_BUILD.json"
FEATURE = "demo"


def metadata(version, source):
    release.identity(version, source)
    return {"identifier": IDENTIFIER, "feature": FEATURE, "version": version,
            "source": source, "purpose": "synthetic-development", "schema": 1}


def verify_minimum_os(info):
    minimum = info.get("LSMinimumSystemVersion")
    release.require(isinstance(minimum, str) and re.fullmatch(r"[0-9]+(?:\.[0-9]+){0,3}", minimum)
                    and int(minimum.split(".")[0]) >= 14,
                    "DEV requires macOS 14 or later in its signed Info.plist")


def verify_dev(app, expected=None):
    release.require(app.is_dir() and not app.is_symlink(), "Not a real DEV application bundle")
    plist = app / "Contents/Info.plist"
    with plist.open("rb") as stream:
        info = release.plistlib.load(stream)
    release.require(info["CFBundleIdentifier"] == IDENTIFIER and info["CFBundleName"] == PRODUCT,
                    "Not an OfferSteps DEV bundle")
    verify_minimum_os(info)
    marker = app / "Contents/Resources" / MARKER
    release.require(marker.is_file() and not marker.is_symlink(), "Missing signed DEV provenance; refusing replacement")
    provenance = json.loads(marker.read_text(encoding="utf-8"))
    release.require(provenance == metadata(provenance["version"], provenance["source"])
                    and info["CFBundleShortVersionString"] == provenance["version"], "Invalid DEV provenance")
    if expected is not None:
        release.require(provenance == expected, "DEV bundle source revision differs")
    executable = app / "Contents/MacOS/offersteps"
    release.require(release.output("lipo", "-archs", str(executable)) == "arm64", "DEV app is not Apple silicon")
    release.run("codesign", "--verify", "--deep", "--strict", str(app))
    signature = release.run("codesign", "--display", "--verbose=4", str(app),
                            stderr=subprocess.PIPE, text=True)
    release.require("Signature=adhoc" in signature.stderr.splitlines(), "Expected ad hoc DEV signing")
    return provenance, release.digest(executable)


def rename_atomic(source, destination, swap=False):
    # Darwin renamex_np supports an atomic directory exchange. A plain rename
    # cannot replace a nonempty .app directory, and removing it first would
    # leave a window where the app disappears. EXCL refuses any new occupant.
    rename = ctypes.CDLL(None, use_errno=True).renamex_np
    rename.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    flag = 0x00000002 if swap else 0x00000004  # RENAME_SWAP / RENAME_EXCL
    if rename(os.fsencode(source), os.fsencode(destination), flag):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), str(destination))


def install(candidate, destination, expected, prior):
    verify_dev(candidate, expected)
    if prior is not None:
        # Candidate already lives at its permanent archive location. The
        # atomic exchange puts the previous verified app there directly:
        # no post-swap move or temporary cleanup can destroy it.
        release.require(verify_dev(destination) == prior, "Existing DEV app changed during build")
        rename_atomic(candidate, destination, swap=True)
    else:
        rename_atomic(candidate, destination)
    provenance, digest = verify_dev(destination, expected)
    print(f"DEV application: {destination}\nIdentifier: {IDENTIFIER}\n"
          f"Source: {provenance['source']}\nExecutable SHA-256: {digest}", flush=True)


def build():
    release.local_arm_mac()
    version, source = release.current()
    release.clean_source(version, source)
    dev = ROOT / "dev"
    archive = dev / "builds"
    destination = dev / NAME
    release.require(not dev.is_symlink() and not archive.is_symlink(), "Unexpected DEV folder link")
    config = ROOT / "src-tauri/tauri.demo.conf.json"
    config_data = json.loads(config.read_text())
    release.require(config_data["productName"] == PRODUCT and config_data["identifier"] == IDENTIFIER,
                    "Unexpected DEV configuration")
    expected = metadata(version, source)
    # Use the existing native arm64 Cargo cache. The distinct product name
    # produces a distinct signed app, copied out before a production rebuild.
    # The common local lock prevents release:macos/release:all collisions.
    with release.release_lock():
        archive.mkdir(parents=True, exist_ok=True)
        prior = verify_dev(destination) if destination.is_symlink() or destination.exists() else None
        production = ROOT / "src-tauri/target/release/bundle/macos/OfferSteps.app"
        prior_production_sha = None
        if production.exists():
            with (production / "Contents/Info.plist").open("rb") as stream:
                prior_version = release.plistlib.load(stream)["CFBundleShortVersionString"]
            release.verify_app(production, prior_version)
            prior_production_sha = release.digest(production / "Contents/MacOS/offersteps")
        with tempfile.TemporaryDirectory(dir=dev, prefix=".staging-") as temp:
            scratch = Path(temp)
            marker = scratch / MARKER
            marker.write_bytes(release.json_bytes(expected))
            override = json.dumps({"bundle": {"resources": {str(marker): MARKER}}})
            env = os.environ.copy()
            for key in ("TAURI_CONFIG", "TAURI_BUNDLER_DMG_IGNORE_CI", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET",
                        "GITHUB_SHA"):
                env.pop(key, None)
            env["CI"] = "true"
            release.run("npm", "run", "tauri", "--", "build", "--ci", "--bundles", "app", "--features", FEATURE,
                        "--config", str(config), "--config", override, "--", "--locked", cwd=ROOT, env=env)
            release.clean_source(version, source)
            built = ROOT / "src-tauri/target/release/bundle/macos" / NAME
            verify_dev(built, expected)
            # Copy into a unique permanent archive location. When swapping,
            # the existing app automatically takes this path and remains safe
            # even if a subsequent verification or the process is interrupted.
            retained = prior[0]["source"] if prior is not None else source
            candidate = archive / f"OfferSteps-DEV-{retained[:12]}-{scratch.name.split('-')[-1]}.app"
            release.require(not candidate.exists() and not candidate.is_symlink(), "DEV generation already exists")
            release.run("ditto", str(built), str(candidate))
            if prior_production_sha is not None:
                release.verify_app(production, prior_version)
                release.require(release.digest(production / "Contents/MacOS/offersteps") == prior_production_sha,
                                "DEV build unexpectedly changed the existing production app")
            install(candidate, destination, expected, prior)
            release.clean_source(version, source)


if __name__ == "__main__":
    try:
        release.require(sys.argv[1:] in ([], ["--all"]), "Use npm run build:dev or npm run build:everything")
        expected = release.current()
        build()
        if sys.argv[1:] == ["--all"]:
            release.clean_source(*expected)
            release.start(expected=expected)
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError) as exc:
        sys.exit(f"DEV build: {exc}")
