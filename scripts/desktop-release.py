"""Collect, verify and download OfferSteps desktop release artifacts.

Only native runners create packages. Verification uses fixed entry names and
canonical SHA-256 manifests; archives never supply filesystem destinations.
"""
from contextlib import contextmanager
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
REMOTE = ("Linux-x64", "Windows-x64")
MAC = "macOS-arm64"
PLATFORMS = (*REMOTE, MAC)
PAYLOAD_SUMS = "PAYLOAD_SHA256SUMS.txt"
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
        MAC: [name + ".dmg", EXECUTABLE_SUM],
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
        if platform == MAC:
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
    require(not (app / "Contents/Resources/OFFERSTEPS_DEV_BUILD.json").exists(),
            "DEV resources in production app")
    require(meta["CFBundleShortVersionString"] == version, "App version mismatch")
    binary = app / "Contents/MacOS/offersteps"
    require(set(output("lipo", "-archs", str(binary)).split()) == {"arm64"}, "Not an Apple silicon Mac binary")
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
    if platform == MAC:
        bundle = target / "release/bundle"
        app = bundle / "macos/OfferSteps.app"
        binary_sha = verify_app(app, version)
        (directory / EXECUTABLE_SUM).write_bytes(f"{binary_sha}  {EXECUTABLE}\n".encode("ascii"))
        dmg = directory / files[0]
        shutil.copy2(exact_file(bundle / "dmg", f"OfferSteps_{version}_aarch64.dmg"), dmg)
        run("hdiutil", "verify", str(dmg))
        run("ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", str(app), str(directory / archive_name))
        with tempfile.TemporaryDirectory(dir=directory.parent, prefix=".verify-") as scratch:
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


def release_metadata(version, source, platforms=PLATFORMS):
    identity(version, source)
    return {"version": version, "source": source, "platforms": list(platforms)}


def payload_names(directory, version, source, platforms):
    names = [RELEASE]
    for platform in platforms:
        names += verify_platform(directory / platform, platform, version, source)
    return names


def complete_name(version, source):
    return f"OfferSteps-{version}-all-platforms-{source[:12]}.zip"


def assemble_remote(directory):
    version, source = current()
    require({p.name for p in directory.iterdir()} == set(REMOTE), "Expected exactly Windows and Linux artifacts")
    (directory / RELEASE).write_bytes(json_bytes(release_metadata(version, source, REMOTE)))
    names = payload_names(directory, version, source, REMOTE)
    (directory / SUMS).write_bytes(manifest(directory, names))
    verify_set(directory, version, source, REMOTE)
    print(f"Verified Windows and Linux for {source}")


def verify_set(directory, version, source, platforms=PLATFORMS):
    require(directory.is_dir() and not directory.is_symlink(), "Not a release folder")
    extras = {PAYLOAD_SUMS, complete_name(version, source)} if platforms == PLATFORMS else set()
    require({p.name for p in directory.iterdir()} == {*platforms, RELEASE, SUMS, *extras}, "Incomplete release")
    for name in (RELEASE, SUMS, *extras):
        require((directory / name).is_file() and not (directory / name).is_symlink(), "Invalid set metadata")
    require((directory / RELEASE).read_bytes() == json_bytes(release_metadata(version, source, platforms)),
            "Mixed release provenance")
    names = payload_names(directory, version, source, platforms)
    if platforms == PLATFORMS:
        require((directory / PAYLOAD_SUMS).read_bytes() == manifest(directory, names), "Payload checksum mismatch")
        names.append(PAYLOAD_SUMS)
        archive = complete_name(version, source)
        with zipfile.ZipFile(directory / archive) as z:
            entries = archive_entries(z)
            require(set(entries) == set(names), "Combined archive has unexpected contents")
            for name in names:
                with z.open(entries[name]) as stream:
                    require(hash_stream(stream) == digest(directory / name), f"Combined archive mismatch: {name}")
        names.append(archive)
    require((directory / SUMS).read_bytes() == manifest(directory, names), "Aggregate checksum mismatch")


def assemble_hybrid(directory, mac, version, source):
    verify_set(directory, version, source, REMOTE)
    verify_platform(mac, MAC, version, source)
    shutil.copytree(mac, directory / MAC)
    (directory / RELEASE).write_bytes(json_bytes(release_metadata(version, source)))
    names = payload_names(directory, version, source, PLATFORMS)
    (directory / PAYLOAD_SUMS).write_bytes(manifest(directory, names))
    names.append(PAYLOAD_SUMS)
    archive = complete_name(version, source)
    # Payloads already contain compressed installers and ZIPs. Store them
    # unchanged; include an internal manifest and hash the entire final ZIP
    # separately in the outer manifest, avoiding a self-referential checksum.
    with zipfile.ZipFile(directory / archive, "w", zipfile.ZIP_STORED) as z:
        for name in sorted(names):
            z.write(directory / name, name)
    names.append(archive)
    (directory / SUMS).write_bytes(manifest(directory, names))
    verify_set(directory, version, source)


def extract_remote(archive, destination, version, source):
    with zipfile.ZipFile(archive) as z:
        entries = archive_entries(z)
        require(RELEASE in entries and entries[RELEASE].file_size < 4096, "Missing remote metadata")
        meta = json.loads(z.read(entries[RELEASE]))
        require(meta == release_metadata(version, source, REMOTE), "Downloaded artifact is for another release")
        names = {RELEASE, SUMS}
        for platform in REMOTE:
            archive_name, files = layout(platform, version, source)
            names.update(f"{platform}/{n}" for n in [archive_name, *files, META, SUMS])
        require(set(entries) == names, "Unexpected or missing artifact files")
        for name in sorted(names):
            path = destination / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with z.open(entries[name]) as stream, path.open("xb") as dest:
                shutil.copyfileobj(stream, dest)
    verify_set(destination, version, source, REMOTE)


def clean_source(version, source):
    require(current() == (version, source), "Source commit changed")
    require(not output("git", "-C", str(ROOT), "status", "--porcelain"), "Commit source changes first")


def local_arm_mac():
    require(sys.platform == "darwin" and os.uname().machine == "arm64",
            "Local macOS releases require an Apple silicon process (arm64)")


@contextmanager
def release_lock():
    local_arm_mac()
    releases = ROOT / "releases"
    builds = releases / "builds"
    require(not releases.is_symlink() and not builds.is_symlink(), "Unexpected release directory link")
    builds.mkdir(parents=True, exist_ok=True)
    lock = releases / ".publish.lock"
    lock.mkdir(mode=0o700)
    try:
        yield releases, builds
    finally:
        lock.rmdir()


def publish(payload, generation, pointer_path, scratch):
    require(not generation.exists() and not generation.is_symlink(), "Generation already exists")
    require(not pointer_path.exists() or pointer_path.is_symlink(), "Refusing to replace user directory")
    if pointer_path.is_symlink():
        require(os.readlink(pointer_path).startswith("builds/OfferSteps-"), "Unexpected latest link")
    payload.rename(generation)
    pointer = scratch / "pointer"
    pointer.symlink_to(f"builds/{generation.name}", target_is_directory=True)
    os.replace(pointer, pointer_path)


def build_mac(version, source):
    local_arm_mac()
    clean_source(version, source)
    with release_lock() as (releases, builds):
        with tempfile.TemporaryDirectory(dir=builds, prefix=".macos-") as temp:
            scratch = Path(temp)
            environment = os.environ.copy()
            for key in ("TAURI_CONFIG", "TAURI_BUNDLER_DMG_IGNORE_CI", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET",
                        "GITHUB_SHA"):
                environment.pop(key, None)
            environment["CI"] = "true"
            run("npm", "run", "tauri", "--", "build", "--ci", "--bundles", "app,dmg", "--", "--locked",
                cwd=ROOT, env=environment)
            clean_source(version, source)
            payload = scratch / "macos"
            collect(MAC, payload)
            clean_source(version, source)
            generation = builds / f"{base(MAC, version, source)}-{scratch.name.split('-')[-1]}"
            publish(payload, generation, releases / "latest-macos", scratch)
            print(f"Verified local Apple silicon release: {releases / 'latest-macos'}", flush=True)
            return generation


def matching_mac(version, source):
    latest = ROOT / "releases/latest-macos"
    builds = ROOT / "releases/builds"
    require(not builds.is_symlink(), "Unexpected release directory link")
    if latest.is_symlink():
        target = os.readlink(latest)
        require(target.startswith("builds/OfferSteps-"), "Unexpected latest-macos link")
        directory = latest.resolve()
        if directory.parent == builds.resolve() and directory.name.startswith(base(MAC, version, source) + "-"):
            try:
                verify_platform(directory, MAC, version, source)
                return directory
            except (ValueError, OSError):
                pass
    if builds.exists():
        for directory in sorted(builds.glob(base(MAC, version, source) + "-*")):
            try:
                verify_platform(directory, MAC, version, source)
                return directory
            except (ValueError, OSError):
                continue
    return build_mac(version, source)


def fetch(run_id):
    local_arm_mac()
    require(re.fullmatch(r"[1-9][0-9]*", run_id) is not None, "Provide a numeric workflow run ID")
    info = github(f"repos/{REPO}/actions/runs/{run_id}")
    source = info["head_sha"]
    require(info["path"] == f".github/workflows/{WORKFLOW}"
            and info["head_repository"]["full_name"] == REPO, "Not an OfferSteps packaging run")
    version = current()[0]
    clean_source(version, source)
    if info["status"] != "completed":
        matching_mac(version, source)
        run("gh", "run", "watch", run_id, "--repo", REPO, "--interval", "30", "--exit-status", "--compact")
        info = github(f"repos/{REPO}/actions/runs/{run_id}")
    require(info["head_sha"] == source and info["conclusion"] == "success" and info["status"] == "completed",
            "Windows/Linux workflow did not succeed")
    artifact_name = f"OfferSteps-windows-linux-{source}"
    artifacts = github(f"repos/{REPO}/actions/runs/{run_id}/artifacts?name={artifact_name}&per_page=100")["artifacts"]
    matches = [a for a in artifacts if a["name"] == artifact_name and not a["expired"]]
    require(len(matches) == 1 and matches[0]["size_in_bytes"] <= MAX_TOTAL, "Expected one complete, unexpired remote artifact")
    mac = matching_mac(version, source)
    with release_lock() as (releases, builds):
        with tempfile.TemporaryDirectory(dir=builds, prefix=".download-") as temp:
            scratch = Path(temp)
            archive = scratch / "artifact.zip"
            with archive.open("wb") as stream:
                run("gh", "api", f"repos/{REPO}/actions/artifacts/{matches[0]['id']}/zip", stdout=stream)
            require(archive.stat().st_size <= MAX_TOTAL, "Downloaded archive exceeds size limit")
            payload = scratch / "release"
            payload.mkdir()
            extract_remote(archive, payload, version, source)
            assemble_hybrid(payload, mac, version, source)
            clean_source(version, source)
            generation = builds / f"OfferSteps-{version}-all-{source[:12]}-run{run_id}-{scratch.name.split('-')[-1]}"
            publish(payload, generation, releases / "latest", scratch)
            print(f"Verified and published all three platforms locally: {releases / 'latest'}")


def start(expected=None):
    local_arm_mac()
    version, source = current()
    require(expected is None or expected == (version, source), "Source changed since DEV build")
    clean_source(version, source)
    require(output("git", "-C", str(ROOT), "branch", "--show-current") == "main", "Use main")
    info = github(f"repos/{REPO}")
    require(info["visibility"] == "public", "Refusing a potentially billed private-repository build")
    remote = output("git", "-C", str(ROOT), "ls-remote", "--exit-code", "origin", "refs/heads/main").split()[0]
    require(remote == source, "Push the current main first")
    result = output("gh", "workflow", "run", WORKFLOW, "--repo", REPO, "--ref", "main", "-f", f"expected_commit={source}")
    match = re.search(r"https://github\.com/TheAndreyZakharov/OfferSteps/actions/runs/([0-9]+)", result)
    require(match is not None, f"Workflow dispatched; find its numeric run ID in Actions and resume with release:fetch. {result}")
    run_id = match.group(1)
    print(f"Windows/Linux workflow: {match.group(0)}\nResume with npm run release:fetch -- {run_id}", flush=True)
    matching_mac(version, source)
    fetch(run_id)


def main():
    args = sys.argv[1:]
    if len(args) == 3 and args[0] == "collect":
        collect(args[1], Path(args[2]).resolve())
    elif len(args) == 2 and args[0] == "aggregate":
        assemble_remote(Path(args[1]).resolve())
    elif args == ["macos"]:
        build_mac(*current())
    elif args == ["start"]:
        start()
    elif len(args) == 2 and args[0] == "fetch":
        fetch(args[1])
    else:
        raise ValueError("Use collect PLATFORM DIRECTORY, aggregate DIRECTORY, macos, start, or fetch RUN_ID")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError, zipfile.BadZipFile, zlib.error) as error:
        sys.exit(f"Release: {error}")
