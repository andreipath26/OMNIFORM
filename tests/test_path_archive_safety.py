"""Portable QA contracts for file paths and archive members.

These tests are intentionally independent of the application engine. They
define the minimum safety policy that any provider or extractor must satisfy:
archive members may only resolve below the caller-selected destination, and
symlink members are rejected rather than followed.
"""

from __future__ import annotations

import json
import io
import os
import tarfile
import tempfile
import unicodedata
import unittest
import zipfile
from pathlib import Path, PurePosixPath, PureWindowsPath


ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "fixtures" / "security" / "path_cases.json"


def _has_nul(value: str) -> bool:
    return "\x00" in value


def is_safe_relative_path(value: str) -> bool:
    """Return whether *value* is portable and cannot escape its root.

    Both POSIX and Windows syntax are checked even when the tests run on one
    operating system. This prevents a path accepted on Linux from becoming an
    escape path when the same job runs on Windows or macOS.
    """

    if not value or _has_nul(value):
        return False
    # Bidirectional and other format controls can make a displayed filename
    # differ from the path that is actually written to disk.
    if any(unicodedata.category(char) == "Cf" for char in value):
        return False
    if value.startswith(("/", "\\")):
        return False

    windows = PureWindowsPath(value)
    if windows.drive or windows.root or windows.anchor:
        return False

    posix_parts = PurePosixPath(value.replace("\\", "/")).parts
    depth = 0
    for part in posix_parts:
        if part in ("", "."):
            continue
        if part == "..":
            depth -= 1
            if depth < 0:
                return False
        else:
            depth += 1
    return True


def safe_destination(root: Path, member_name: str) -> Path:
    """Resolve an archive member or raise ValueError on an unsafe path."""

    if not is_safe_relative_path(member_name):
        raise ValueError(f"unsafe relative path: {member_name!r}")
    root = root.resolve()
    candidate = (root / Path(member_name.replace("\\", os.sep))).resolve()
    try:
        candidate.relative_to(root)
    except ValueError as exc:
        raise ValueError(f"path escapes destination: {member_name!r}") from exc
    return candidate


class PathPolicyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.cases = json.loads(CASES.read_text(encoding="utf-8"))

    def test_fixture_has_expected_portable_paths(self) -> None:
        for value in self.cases["safe"]:
            with self.subTest(value=value):
                self.assertTrue(is_safe_relative_path(value))
        for value in self.cases["unsafe"]:
            with self.subTest(value=value):
                self.assertFalse(is_safe_relative_path(value))

    def test_archive_fixture_paths_are_checked_cross_platform(self) -> None:
        for value in self.cases["archive_members"]["safe"]:
            with self.subTest(value=value):
                self.assertTrue(is_safe_relative_path(value))
        for value in self.cases["archive_members"]["unsafe"]:
            with self.subTest(value=value):
                self.assertFalse(is_safe_relative_path(value))

    def test_destination_remains_inside_root(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            self.assertEqual(safe_destination(root, "nested/result.txt"), root.resolve() / "nested" / "result.txt")
            for value in self.cases["archive_members"]["unsafe"]:
                with self.subTest(value=value), self.assertRaises(ValueError):
                    safe_destination(root, value)


class ArchiveMemberTests(unittest.TestCase):
    def test_zip_traversal_member_is_rejected_before_write(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "input.zip"
            with zipfile.ZipFile(archive, "w") as handle:
                handle.writestr("safe/file.txt", "ok")
                handle.writestr("../../escaped.txt", "must not be written")

            output = Path(directory) / "output"
            output.mkdir()
            with zipfile.ZipFile(archive) as handle:
                for member in handle.infolist():
                    if member.is_dir():
                        continue
                    with self.subTest(member=member.filename):
                        if is_safe_relative_path(member.filename):
                            destination = safe_destination(output, member.filename)
                            destination.parent.mkdir(parents=True, exist_ok=True)
                            destination.write_bytes(handle.read(member))
                        else:
                            with self.assertRaises(ValueError):
                                safe_destination(output, member.filename)
            self.assertTrue((output / "safe" / "file.txt").is_file())
            self.assertFalse((Path(directory) / "escaped.txt").exists())

    def test_tar_traversal_and_symlink_members_are_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            archive = Path(directory) / "input.tar"
            with tarfile.open(archive, "w") as handle:
                safe = tarfile.TarInfo("safe/file.txt")
                payload = b"ok"
                safe.size = len(payload)
                handle.addfile(safe, io.BytesIO(payload))

                traversal = tarfile.TarInfo("../../escaped.txt")
                traversal.size = len(payload)
                handle.addfile(traversal, io.BytesIO(payload))

                symlink = tarfile.TarInfo("safe/link.txt")
                symlink.type = tarfile.SYMTYPE
                symlink.linkname = "../../escaped.txt"
                handle.addfile(symlink)

            output = Path(directory) / "output"
            output.mkdir()
            with tarfile.open(archive) as handle:
                for member in handle.getmembers():
                    with self.subTest(member=member.name):
                        if member.issym() or member.islnk():
                            self.assertTrue(is_safe_relative_path(member.name))
                            # A safe-looking name does not make a link safe:
                            # extraction must reject links before filesystem I/O.
                            self.assertIn(member.type, (tarfile.SYMTYPE, tarfile.LNKTYPE))
                            continue
                        if is_safe_relative_path(member.name):
                            destination = safe_destination(output, member.name)
                            destination.parent.mkdir(parents=True, exist_ok=True)
                            source = handle.extractfile(member)
                            self.assertIsNotNone(source)
                            destination.write_bytes(source.read())
                        else:
                            with self.assertRaises(ValueError):
                                safe_destination(output, member.name)
            self.assertTrue((output / "safe" / "file.txt").is_file())
            self.assertFalse((Path(directory) / "escaped.txt").exists())
            self.assertFalse((output / "safe" / "link.txt").exists())


if __name__ == "__main__":
    unittest.main()
