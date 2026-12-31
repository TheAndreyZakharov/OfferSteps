"""Synthetic release manifests and archives. No real app or private data."""
import importlib.util
from pathlib import Path
import stat
import tempfile
import unittest
import warnings
import zipfile

spec = importlib.util.spec_from_file_location("desktop_release", Path(__file__).resolve().parents[1] / "scripts/desktop-release.py")
release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(release)
VERSION, SOURCE = "0.1.0", "0123456789abcdef0123456789abcdef01234567"


def create_platform(root, platform):
    folder = root / platform
    folder.mkdir()
    archive, files = release.layout(platform, VERSION, SOURCE)
    if platform == release.MAC:
        import hashlib
        binary = b"synthetic Mach-O"
        (folder / files[0]).write_bytes(b"synthetic DMG")
        (folder / release.EXECUTABLE_SUM).write_bytes(
            f"{hashlib.sha256(binary).hexdigest()}  {release.EXECUTABLE}\n".encode("ascii"))
        with zipfile.ZipFile(folder / archive, "w") as z:
            z.writestr(release.EXECUTABLE, binary)
            z.writestr("OfferSteps.app/Contents/Info.plist", b"synthetic")
    else:
        with zipfile.ZipFile(folder / archive, "w") as z:
            for f in files:
                data = ("synthetic " + f).encode()
                (folder / f).write_bytes(data)
                item = zipfile.ZipInfo(f)
                item.create_system = 3
                item.external_attr = (stat.S_IFREG | 0o755) << 16
                z.writestr(item, data)
    release.finalize_platform(folder, platform, VERSION, SOURCE)
    return folder


def create_remote(root):
    for p in release.REMOTE:
        create_platform(root, p)
    (root / release.RELEASE).write_bytes(release.json_bytes(release.release_metadata(VERSION, SOURCE, release.REMOTE)))
    names = [release.RELEASE]
    for p in release.REMOTE:
        names.extend(release.verify_platform(root / p, p, VERSION, SOURCE))
    (root / release.SUMS).write_bytes(release.manifest(root, names))


def create_set(root):
    create_remote(root)
    with tempfile.TemporaryDirectory() as scratch:
        mac = create_platform(Path(scratch), release.MAC)
        release.assemble_hybrid(root, mac, VERSION, SOURCE)


class ReleaseTests(unittest.TestCase):
    def test_all_platforms_and_manifest_stability(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            create_set(root)
            release.verify_set(root, VERSION, SOURCE)
            lines = (root / release.SUMS).read_text().splitlines()
            names = [line.split("  ", 1)[1] for line in lines]
            self.assertEqual(names, sorted(names))
            self.assertEqual(release.manifest(root, reversed(names)), (root / release.SUMS).read_bytes())
            archive = root / release.complete_name(VERSION, SOURCE)
            with zipfile.ZipFile(archive) as z:
                entries = release.archive_entries(z)
                self.assertIn(release.PAYLOAD_SUMS, entries)
                self.assertNotIn(release.SUMS, entries)
                self.assertEqual(z.read(release.PAYLOAD_SUMS), (root / release.PAYLOAD_SUMS).read_bytes())

    def test_remote_download_combines_only_with_matching_mac(self):
        with tempfile.TemporaryDirectory() as path:
            parent = Path(path)
            remote = parent / "remote"
            remote.mkdir()
            create_remote(remote)
            archive = parent / "remote.zip"
            with zipfile.ZipFile(archive, "w") as z:
                for file in remote.rglob("*"):
                    if file.is_file():
                        z.write(file, file.relative_to(remote).as_posix())
            downloaded = parent / "download"
            downloaded.mkdir()
            release.extract_remote(archive, downloaded, VERSION, SOURCE)
            with tempfile.TemporaryDirectory() as scratch:
                mac = create_platform(Path(scratch), release.MAC)
                meta = mac / release.META
                old = meta.read_bytes()
                meta.write_bytes(release.json_bytes(release.metadata(release.MAC, VERSION, "f" * 40)))
                with self.assertRaises(ValueError):
                    release.assemble_hybrid(downloaded, mac, VERSION, SOURCE)
                self.assertFalse((downloaded / release.MAC).exists())
                meta.write_bytes(old)
                release.assemble_hybrid(downloaded, mac, VERSION, SOURCE)
                release.verify_set(downloaded, VERSION, SOURCE)

    def test_corruption_missing_extra_and_duplicate_checksum(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            create_set(root)
            for platform in release.PLATFORMS:
                folder = root / platform
                archive, _ = release.layout(platform, VERSION, SOURCE)
                file = folder / archive
                original = file.read_bytes()
                file.write_bytes(original + b"broken")
                with self.assertRaises(ValueError):
                    release.verify_set(root, VERSION, SOURCE)
                file.write_bytes(original)
            linux = root / "Linux-x64"
            sums = linux / release.SUMS
            original = sums.read_bytes()
            sums.write_bytes(original + original.splitlines(keepends=True)[0])
            with self.assertRaises(ValueError):
                release.verify_set(root, VERSION, SOURCE)
            sums.write_bytes(original)
            other = linux / "unwanted.txt"
            other.write_text("unexpected")
            with self.assertRaises(ValueError):
                release.verify_set(root, VERSION, SOURCE)
            other.unlink()
            sums.unlink()
            with self.assertRaises(ValueError):
                release.verify_set(root, VERSION, SOURCE)

    def test_combined_zip_corruption_and_safe_pointer(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            create_set(root)
            complete = root / release.complete_name(VERSION, SOURCE)
            original = complete.read_bytes()
            complete.write_bytes(original + b"corrupt")
            with self.assertRaises(ValueError):
                release.verify_set(root, VERSION, SOURCE)
            complete.write_bytes(original)
            release.verify_set(root, VERSION, SOURCE)

    @unittest.skipIf(__import__("os").name == "nt", "Local publication is macOS only")
    def test_publication_preserves_previous_generation_and_user_directory(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            builds = root / "builds"
            builds.mkdir()
            first = builds / "OfferSteps-old"
            first.mkdir()
            (first / "keep").write_text("previous")
            latest = root / "latest"
            latest.symlink_to("builds/OfferSteps-old", target_is_directory=True)
            scratch = builds / ".scratch"
            scratch.mkdir()
            payload = scratch / "payload"
            payload.mkdir()
            new = builds / "OfferSteps-new"
            release.publish(payload, new, latest, scratch)
            self.assertEqual(latest.resolve(), new.resolve())
            self.assertEqual((first / "keep").read_text(), "previous")
            second_payload = scratch / "unpublished"
            second_payload.mkdir()
            with self.assertRaises(ValueError):
                release.publish(second_payload, new, latest, scratch)
            self.assertEqual(latest.resolve(), new.resolve())
            user_folder = root / "user-folder"
            user_folder.mkdir()
            with self.assertRaises(ValueError):
                release.publish(second_payload, builds / "OfferSteps-third", user_folder, scratch)
            self.assertTrue(second_payload.is_dir())
            self.assertTrue(user_folder.is_dir())

    def test_traversal_duplicate_special_paths_and_conflicts(self):
        for names in [("../escape",), ("/absolute",), ("C:/drive",), ("a\\..\\escape",),
                      ("a//b",), ("a/./b",), ("same", "same"), ("A", "a"), ("file", "file/child")]:
            with tempfile.TemporaryDirectory() as path:
                archive = Path(path) / "bad.zip"
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", UserWarning)
                    with zipfile.ZipFile(archive, "w") as z:
                        for name in names:
                            z.writestr(name, b"synthetic")
                with zipfile.ZipFile(archive) as z, self.assertRaises(ValueError):
                    release.archive_entries(z)
        with tempfile.TemporaryDirectory() as path:
            archive = Path(path) / "link.zip"
            with zipfile.ZipFile(archive, "w") as z:
                item = zipfile.ZipInfo("symlink")
                item.create_system = 3
                item.external_attr = (stat.S_IFLNK | 0o777) << 16
                z.writestr(item, "outside")
            with zipfile.ZipFile(archive) as z, self.assertRaises(ValueError):
                release.archive_entries(z)

    def test_readable_zip_with_wrong_payload_is_rejected(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            platform = "Windows-x64"
            folder = create_platform(root, platform)
            archive, files = release.layout(platform, VERSION, SOURCE)
            with zipfile.ZipFile(folder / archive, "w") as z:
                for f in files:
                    z.writestr(f, b"wrong")
            (folder / release.SUMS).write_bytes(release.manifest(folder, [archive, *files, release.META]))
            with self.assertRaises(ValueError):
                release.verify_platform(folder, platform, VERSION, SOURCE)

    def test_wrong_source_and_incomplete_download(self):
        with tempfile.TemporaryDirectory() as path:
            root = Path(path)
            create_set(root)
            with self.assertRaises(ValueError):
                release.verify_set(root, VERSION, "f" * 40)
            with tempfile.TemporaryDirectory() as destination:
                archive = Path(destination) / "bad.zip"
                with zipfile.ZipFile(archive, "w") as z:
                    z.write(root / release.RELEASE, release.RELEASE)
                output = Path(destination) / "output"
                output.mkdir()
                with self.assertRaises(ValueError):
                    release.extract_remote(archive, output, VERSION, SOURCE)
                self.assertEqual(list(output.iterdir()), [])


class DevBuildTests(unittest.TestCase):
    def test_provenance_requires_a_full_source_sha(self):
        dev_spec = importlib.util.spec_from_file_location("dev_app", Path(__file__).resolve().parents[1] / "scripts/dev-app.py")
        dev = importlib.util.module_from_spec(dev_spec)
        dev_spec.loader.exec_module(dev)
        meta = dev.metadata(VERSION, SOURCE)
        self.assertEqual(meta["identifier"], "com.theandreyzakharov.offersteps.dev")
        self.assertEqual(meta["feature"], "demo")
        dev.verify_minimum_os({"LSMinimumSystemVersion": "14.0"})
        for bad in ("13.6", "14.oh", None):
            with self.assertRaises(ValueError):
                dev.verify_minimum_os({"LSMinimumSystemVersion": bad})
        with self.assertRaises(ValueError):
            dev.metadata(VERSION, SOURCE[:12])

    @unittest.skipUnless(__import__("sys").platform == "darwin", "Darwin atomic exchange")
    def test_dev_directory_swap_and_no_overwrite(self):
        dev_spec = importlib.util.spec_from_file_location("dev_app", Path(__file__).resolve().parents[1] / "scripts/dev-app.py")
        dev = importlib.util.module_from_spec(dev_spec)
        dev_spec.loader.exec_module(dev)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "candidate.app"
            dest = root / "existing.app"
            source.mkdir()
            dest.mkdir()
            (source / "new").write_text("new")
            (dest / "old").write_text("old")
            with self.assertRaises(OSError):
                dev.rename_atomic(source, dest)
            self.assertTrue((source / "new").exists())
            self.assertTrue((dest / "old").exists())
            dev.rename_atomic(source, dest, swap=True)
            self.assertTrue((source / "old").exists())
            self.assertTrue((dest / "new").exists())
            dev.rename_atomic(source, root / "archive.app")
            self.assertTrue((root / "archive.app/old").exists())


if __name__ == "__main__":
    unittest.main()
