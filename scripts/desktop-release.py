"""Collect, verify and download OfferSteps desktop release artifacts.

Only native runners create packages. Verification uses fixed entry names and
canonical SHA-256 manifests; archives never supply filesystem destinations.
"""
import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import stat
import struct
import subprocess
import sys
import tempfile
import zipfile
import zlib

ROOT = Path(__file__).resolve().parents[1]
REPO = "TheAndreyZakharov/OfferSteps"
WORKFLOW = "desktop-packages.yml"
PLATFORMS = ("Linux-x64", "Windows-x64", "macOS-universal")
SUMS = "SHA256SUMS.txt"
META = "PLATFORM.json"
RELEASE = "RELEASE.json"
EXECUTABLE = "OfferSteps.app/Contents/MacOS/offersteps"
EXECUTABLE_SUM = "APP_EXECUTABLE_SHA256.txt"
MAX_MEMBER = 512 * 1024 * 1024
MAX_TOTAL = 2 * 1024 * 1024 * 1024


def require(ok, message):
    if not ok:
        raise ValueError(message)


def run(*args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def output(*args):
    return run(*args, stdout=subprocess.PIPE, text=True).stdout.strip()


def github(*args):
    return json.loads(output("gh", "api", *args))


def identity(version, source):
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?", version) is not None,
            "Invalid version")
    require(re.fullmatch(r"[0-9a-f]{40}", source) is not None, "Invalid source SHA")
    return version, source


def current():
    version = json.loads((ROOT / "package.json").read_text())["version"]
    source = output("git", "-C", str(ROOT), "rev-parse", "HEAD")
    return identity(version, source)


def base(platform, version, source):
    identity(version, source)
    require(platform in PLATFORMS, "Unknown platform")
    return f"OfferSteps-{version}-{platform}-{source[:12]}"


def layout(platform, version, source):
    name = base(platform, version, source)
    files = {
        "macOS-universal": [name + ".dmg", EXECUTABLE_SUM],
        "Windows-x64": [name + "-setup.exe", name + "-portable.exe"],
        "Linux-x64": [name + ".AppImage", name + ".deb", name + ".rpm"],
    }[platform]
    return name + ".zip", files


def metadata(platform, version, source):
    return {"platform": platform, "version": version, "source": source}


def json_bytes(value):
    return (json.dumps(value, indent=2, sort_keys=True, ensure_ascii=True) + "\n").encode()


def hash_stream(stream):
    digest = hashlib.sha256()
    for chunk in iter(lambda: stream.read(1024 * 1024), b""):
        digest.update(chunk)
    return digest.hexdigest()


def digest(path):
    require(path.is_file() and not path.is_symlink(), f"Not a regular file: {path.name}")
    with path.open("rb") as stream:
        return hash_stream(stream)


def manifest(root, names):
    # Names originate from the known release schema, never from checksum files.
    return "".join(f"{digest(root / name)}  {name}\n" for name in sorted(names)).encode()


def regular_tree(directory, names):
    require(directory.is_dir() and not directory.is_symlink(), f"Invalid directory: {directory.name}")
    require({p.name for p in directory.iterdir()} == set(names), f"Unexpected or missing files: {directory.name}")
    for name in names:
        p = directory / name
        require(p.is_file() and not p.is_symlink(), f"Invalid file: {name}")


def archive_entries(z):
    result, folded, total = {}, set(), 0
    for entry in z.infolist():
        name = entry.filename
        path = name[:-1] if name.endswith("/") else name
        parts = path.split("/")
        require(path and all(p not in ("", ".", "..") for p in parts)
                and not any(c in path for c in "\\:\0") and not path.startswith("/")
                and all(ord(c) >= 32 for c in path), f"Unsafe archive path: {name!r}")
        require(path.casefold() not in folded, f"Duplicate archive path: {name}")
        folded.add(path.casefold())
        kind = stat.S_IFMT(entry.external_attr >> 16)
        require(kind in (0, stat.S_IFREG, stat.S_IFDIR), f"Special archive entry: {name}")
        require(not entry.flag_bits & 1, "Encrypted archive member")
        require(entry.file_size <= MAX_MEMBER, "Archive member exceeds limit")
        total += entry.file_size
        require(total <= MAX_TOTAL, "Archive exceeds expanded size limit")
        if not entry.is_dir():
            result[name] = entry
    # Reject paths nested inside other file paths before any extraction.
    for name in result:
        parts = name.split("/")
        require(all("/".join(parts[:i]) not in result for i in range(1, len(parts))),
                f"Conflicting archive paths: {name}")
    return result


def verify_zip(directory, platform, archive_name, files):
    with zipfile.ZipFile(directory / archive_name) as z:
        entries = archive_entries(z)
        if platform == "macOS-universal":
            require(EXECUTABLE in entries, "ZIP has no app executable")
            require(all(n.startswith("OfferSteps.app/") or n.startswith("__MACOSX/OfferSteps.app/") for n in entries),
                    "Unexpected file in macOS ZIP")
            require("OfferSteps.app/Contents/Info.plist" in entries, "Missing app metadata")
            with z.open(entries[EXECUTABLE]) as stream:
                line = f"{hash_stream(stream)}  {EXECUTABLE}\n".encode()
            require((directory / EXECUTABLE_SUM).read_bytes() == line, "App executable checksum mismatch")
        else:
            require(set(entries) == set(files), "ZIP contents differ from shipped packages")
            for file in files:
                with z.open(entries[file]) as stream:
                    require(hash_stream(stream) == digest(directory / file), f"ZIP payload mismatch: {file}")
            if platform == "Linux-x64":
                image = next(f for f in files if f.endswith(".AppImage"))
                require(entries[image].external_attr >> 16 & 0o111, "AppImage ZIP lost executable mode")
        require(z.testzip() is None, "Archive CRC failure")


def verify_platform(directory, platform, version, source):
    archive_name, files = layout(platform, version, source)
    names = [archive_name, *files, META]
    regular_tree(directory, [*names, SUMS])
    require((directory / META).read_bytes() == json_bytes(metadata(platform, version, source)),
            "Unexpected platform provenance")
    require((directory / SUMS).read_bytes() == manifest(directory, names), "Platform checksum mismatch")
    verify_zip(directory, platform, archive_name, files)
    return [f"{platform}/{name}" for name in sorted([*names, SUMS])]


def finalize_platform(directory, platform, version, source):
    archive_name, files = layout(platform, version, source)
    (directory / META).write_bytes(json_bytes(metadata(platform, version, source)))
    (directory / SUMS).write_bytes(manifest(directory, [archive_name, *files, META]))
    verify_platform(directory, platform, version, source)


def exact_file(directory, pattern):
    matches = sorted(directory.glob(pattern))
    require(len(matches) == 1 and matches[0].is_file() and not matches[0].is_symlink(),
            f"Expected exactly one {pattern} in {directory}")
    return matches[0]


def verify_app(app, version):
    with (app / "Contents/Info.plist").open("rb") as stream:
        meta = plistlib.load(stream)
    require(meta["CFBundleIdentifier"] == "com.theandreyzakharov.offersteps", "Not production app")
    require(meta["CFBundleShortVersionString"] == version, "App version mismatch")
    binary = app / "Contents/MacOS/offersteps"
    require(set(output("lipo", "-archs", str(binary)).split()) == {"arm64", "x86_64"}, "Not a universal Mac binary")
    run("codesign", "--verify", "--deep", "--strict", str(app))
    signature = run("codesign", "--display", "--verbose=4", str(app), stderr=subprocess.PIPE, text=True)
    require("Signature=adhoc" in signature.stderr.splitlines(), "Expected ad hoc signing")
    return digest(binary)


def pe_machine(path):
    with path.open("rb") as stream:
        head = stream.read(64)
        require(len(head) == 64 and head[:2] == b"MZ", "Not a Windows executable")
        offset = struct.unpack_from("<I", head, 60)[0]
        stream.seek(offset)
        header = stream.read(6)
        require(len(header) == 6 and header[:4] == b"PE\0\0", "Invalid PE executable")
        return struct.unpack_from("<H", header, 4)[0]


def collect(platform, directory):
    version, source = current()
    expected = os.environ.get("GITHUB_SHA")
    require(not expected or source == expected, "Checkout SHA differs from workflow")
    archive_name, files = layout(platform, version, source)
    require(not directory.exists() and not directory.is_symlink(), "Output already exists")
    directory.mkdir(parents=True)
    target = ROOT / "src-tauri/target"
    if platform == "macOS-universal":
        bundle = target / "universal-apple-darwin/release/bundle"
        app = bundle / "macos/OfferSteps.app"
        binary_sha = verify_app(app, version)
        (directory / EXECUTABLE_SUM).write_text(f"{binary_sha}  {EXECUTABLE}\n", encoding="ascii", newline="\n")
        dmg = directory / files[0]
        shutil.copy2(exact_file(bundle / "dmg", "*.dmg"), dmg)
        run("hdiutil", "verify", str(dmg))
        run("ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", str(app), str(directory / archive_name))
        with tempfile.TemporaryDirectory(prefix="offersteps-verify-") as scratch:
            unpack = Path(scratch) / "archive"
            run("ditto", "-x", "-k", str(directory / archive_name), str(unpack))
            require(verify_app(unpack / "OfferSteps.app", version) == binary_sha, "Extracted app differs")
            mount = Path(scratch) / "image"
            mount.mkdir()
            run("hdiutil", "attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", str(mount), str(dmg))
            try:
                require(verify_app(mount / "OfferSteps.app", version) == binary_sha, "DMG app differs")
                require(os.readlink(mount / "Applications") == "/Applications", "Missing Applications link")
                require(len(list(mount.glob("*.app"))) == 1, "Unexpected app in DMG")
            finally:
                run("hdiutil", "detach", str(mount))
    else:
        release = target / "release"
        bundle = release / "bundle"
        if platform == "Windows-x64":
            inputs = [exact_file(bundle / "nsis", "*.exe"), release / "offersteps.exe"]
            require(pe_machine(inputs[1]) == 0x8664, "Portable EXE is not x64")
            # The NSIS bootstrapper itself can be 32-bit.
            require(pe_machine(inputs[0]) in (0x14C, 0x8664), "Invalid NSIS executable")
        else:
            inputs = [exact_file(bundle / "appimage", "*.AppImage"),
                      exact_file(bundle / "deb", "*.deb"),
                      exact_file(bundle / "rpm", "*.rpm")]
            with inputs[0].open("rb") as stream:
                header = stream.read(20)
            require(header[:6] == b"\x7fELF\x02\x01" and header[18:20] == b"\x3e\x00", "AppImage is not x64")
            require(output("dpkg-deb", "-f", str(inputs[1]), "Architecture") == "amd64", "DEB is not amd64")
            require(output("rpm", "-qp", "--qf", "%{ARCH}", str(inputs[2])) == "x86_64", "RPM is not x64")
        for src, dst in zip(inputs, files):
            require(src.is_file() and not src.is_symlink(), "Invalid package input")
            shutil.copy2(src, directory / dst)
        with zipfile.ZipFile(directory / archive_name, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
            for name in sorted(files):
                z.write(directory / name, name)
    finalize_platform(directory, platform, version, source)
    print(f"Verified {platform}: {directory}")


def release_metadata(version, source):
    identity(version, source)
    return {"version": version, "source": source, "platforms": list(PLATFORMS)}


def collect_set(directory):
    version, source = current()
    require({p.name for p in directory.iterdir()} == set(PLATFORMS), "Expected exactly three platform artifacts")
    for platform in PLATFORMS:
        verify_platform(directory / platform, platform, version, source)
    (directory / RELEASE).write_bytes(json_bytes(release_metadata(version, source)))
    names = [RELEASE]
    for platform in PLATFORMS:
        names += verify_platform(directory / platform, platform, version, source)
    (directory / SUMS).write_bytes(manifest(directory, names))
    verify_set(directory, version, source)
    print(f"Verified complete three-platform release: {source}")


def verify_set(directory, version, source):
    require(directory.is_dir() and not directory.is_symlink(), "Not a release folder")
    require({p.name for p in directory.iterdir()} == {*PLATFORMS, RELEASE, SUMS}, "Incomplete release")
    for name in (RELEASE, SUMS):
        require((directory / name).is_file() and not (directory / name).is_symlink(), "Invalid set metadata")
    require((directory / RELEASE).read_bytes() == json_bytes(release_metadata(version, source)),
            "Mixed release provenance")
    names = [RELEASE]
    for platform in PLATFORMS:
        names += verify_platform(directory / platform, platform, version, source)
    require((directory / SUMS).read_bytes() == manifest(directory, names), "Aggregate checksum mismatch")


def extract_set(archive, destination, source):
    with zipfile.ZipFile(archive) as z:
        entries = archive_entries(z)
        require(RELEASE in entries and entries[RELEASE].file_size < 4096, "Missing release metadata")
        meta = json.loads(z.read(entries[RELEASE]))
        version, source = identity(meta["version"], source)
        require(meta == release_metadata(version, source), "Downloaded artifact is for another release")
        names = {RELEASE, SUMS}
        for platform in PLATFORMS:
            archive_name, files = layout(platform, version, source)
            names.update(f"{platform}/{n}" for n in [archive_name, *files, META, SUMS])
        require(set(entries) == names, "Unexpected or missing artifact files")
        for name in sorted(names):
            path = destination / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with z.open(entries[name]) as stream, path.open("xb") as dest:
                shutil.copyfileobj(stream, dest)
    verify_set(destination, version, source)
    return version


def fetch(run_id):
    require(sys.platform == "darwin", "Local release pointer is supported on macOS")
    require(re.fullmatch(r"[1-9][0-9]*", run_id) is not None, "Provide a numeric workflow run ID")
    info = github(f"repos/{REPO}/actions/runs/{run_id}")
    source = info["head_sha"]
    require(info["conclusion"] == "success" and info["status"] == "completed"
            and info["path"] == f".github/workflows/{WORKFLOW}"
            and info["head_repository"]["full_name"] == REPO, "Not a successful OfferSteps packaging run")
    artifact_name = f"OfferSteps-all-platforms-{source}"
    artifacts = github(f"repos/{REPO}/actions/runs/{run_id}/artifacts?name={artifact_name}&per_page=100")["artifacts"]
    matches = [a for a in artifacts if a["name"] == artifact_name and not a["expired"]]
    require(len(matches) == 1 and matches[0]["size_in_bytes"] <= MAX_TOTAL, "Expected one complete, unexpired artifact")
    releases = ROOT / "releases"
    builds = releases / "builds"
    latest = releases / "latest"
    require(not releases.is_symlink() and not builds.is_symlink(), "Unexpected release directory link")
    builds.mkdir(parents=True, exist_ok=True)
    lock = releases / ".publish.lock"
    lock.mkdir(mode=0o700)
    try:
        with tempfile.TemporaryDirectory(dir=builds, prefix=".download-") as scratch:
            scratch = Path(scratch)
            archive = scratch / "artifact.zip"
            with archive.open("wb") as stream:
                run("gh", "api", f"repos/{REPO}/actions/artifacts/{matches[0]['id']}/zip", stdout=stream)
            require(archive.stat().st_size <= MAX_TOTAL, "Downloaded archive exceeds size limit")
            payload = scratch / "release"
            payload.mkdir()
            version = extract_set(archive, payload, source)
            generation = builds / f"OfferSteps-{version}-all-{source[:12]}-run{run_id}-{scratch.name.split('-')[-1]}"
            require(not generation.exists() and not generation.is_symlink(), "Generation already exists")
            require(not latest.exists() or latest.is_symlink(), "Refusing to replace user directory")
            if latest.is_symlink():
                require(os.readlink(latest).startswith("builds/OfferSteps-"), "Unexpected latest link")
            payload.rename(generation)
            pointer = scratch / "latest"
            pointer.symlink_to(f"builds/{generation.name}", target_is_directory=True)
            os.replace(pointer, latest)
            print(f"Verified and published locally: {latest}")
    finally:
        lock.rmdir()


def start():
    _, source = current()
    require(output("git", "-C", str(ROOT), "branch", "--show-current") == "main", "Use main")
    require(not output("git", "-C", str(ROOT), "status", "--porcelain"), "Commit changes first")
    info = github(f"repos/{REPO}")
    require(info["visibility"] == "public", "Refusing a potentially billed private-repository build")
    remote = output("git", "-C", str(ROOT), "ls-remote", "--exit-code", "origin", "refs/heads/main").split()[0]
    require(remote == source, "Push the current main first")
    run("gh", "workflow", "run", WORKFLOW, "--repo", REPO, "--ref", "main", "-f", f"expected_commit={source}")
    print(f"Follow the run at https://github.com/{REPO}/actions/workflows/{WORKFLOW}")


def main():
    args = sys.argv[1:]
    if len(args) == 3 and args[0] == "collect":
        collect(args[1], Path(args[2]).resolve())
    elif len(args) == 2 and args[0] == "aggregate":
        collect_set(Path(args[1]).resolve())
    elif args == ["start"]:
        start()
    elif len(args) == 2 and args[0] == "fetch":
        fetch(args[1])
    else:
        raise ValueError("Use collect PLATFORM DIRECTORY, aggregate DIRECTORY, start, or fetch RUN_ID")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError, zipfile.BadZipFile, zlib.error) as error:
        sys.exit(f"Release: {error}")
