#!/usr/bin/env python3
"""Read-only, owner-private Linux provider attempt journal inspector.

No remote calls, credential reads, journal mutation, or automatic reconciliation.
The shared directory lease conflicts with the exclusive native writer lease.
"""
import argparse
import collections
import fcntl
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
import unittest

KEY = re.compile(r"[0-9a-f]{64}")
MEMBER = re.compile(r"([0-9a-f]{64})\.(attempt|complete)")
LIMIT = 32768


def identity(fd):
    info = os.fstat(fd)
    with open(f"/proc/self/fdinfo/{fd}", encoding="ascii") as stream:
        mount = next(line.split(":", 1)[1].strip()
                     for line in stream if line.startswith("mnt_id:"))
    return info.st_dev, info.st_ino, mount


def private(info, directory=False):
    return ((stat.S_ISDIR(info.st_mode) if directory else
             stat.S_ISREG(info.st_mode) and info.st_nlink == 1)
            and info.st_uid == os.geteuid() and not info.st_mode & 0o077)


def read_member(directory, name, maximum):
    fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC,
                 dir_fd=directory)
    try:
        before = os.fstat(fd)
        if not private(before) or before.st_size > maximum or identity(fd)[2] != identity(directory)[2]:
            raise ValueError("unsafe member")
        result = bytearray()
        while len(result) <= maximum:
            chunk = os.read(fd, min(4096, maximum + 1 - len(result)))
            if not chunk:
                break
            result.extend(chunk)
        after = os.fstat(fd)
        current = os.stat(name, dir_fd=directory, follow_symlinks=False)
        if (len(result) != before.st_size or len(result) > maximum or
                (before.st_dev, before.st_ino, before.st_size, before.st_mtime_ns, before.st_ctime_ns)
                != (after.st_dev, after.st_ino, after.st_size, after.st_mtime_ns, after.st_ctime_ns)
                or (current.st_dev, current.st_ino) != (before.st_dev, before.st_ino)):
            raise ValueError("changed member")
        return bytes(result)
    finally:
        os.close(fd)


def unique_pairs(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError("duplicate key")
        result[key] = value
    return result


def target_key(target):
    # Rust uses ASCII-only case folding, not Unicode lowercasing.
    return hashlib.sha256(target.translate(str.maketrans(
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz")).encode("utf-8")).hexdigest()


def attempt_record(directory, key):
    record = json.loads(read_member(directory, key + ".attempt", 8192),
                        object_pairs_hook=unique_pairs)
    if not isinstance(record, dict) or set(record) != {"schema", "target", "sha256", "bytes"}:
        raise ValueError("malformed record")
    target, digest, count = record["target"], record["sha256"], record["bytes"]
    if (type(record["schema"]) is not int or record["schema"] != 1
            or not isinstance(target, str) or not target or len(target.encode("utf-8")) > 2048
            or any(ord(char) < 32 or 127 <= ord(char) <= 159 for char in target)
            or target_key(target) != key or not isinstance(digest, str)
            or not KEY.fullmatch(digest) or type(count) is not int
            or not 1 <= count <= 2**64 - 1):
        raise ValueError("invalid record")
    return digest


def inspect(path):
    if not os.path.isabs(path) or os.path.realpath(path) != path:
        raise ValueError("canonical absolute path required")
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
    try:
        if not private(os.fstat(fd), directory=True):
            raise ValueError("private owner-only journal required")
        fcntl.flock(fd, fcntl.LOCK_SH | fcntl.LOCK_NB)
        start = identity(fd)
        records = collections.defaultdict(set)
        unknown = 0
        with os.scandir(fd) as entries:
            for index, entry in enumerate(entries):
                if index >= LIMIT:
                    raise ValueError("journal entry bound exceeded")
                match = MEMBER.fullmatch(entry.name)
                if match is None:
                    unknown += 1
                    continue
                records[match[1]].add(match[2])
        issues = []
        verified = 0
        for key, members in sorted(records.items()):
            try:
                if "attempt" not in members:
                    status = "orphan_completion"
                else:
                    digest = attempt_record(fd, key)
                    if "complete" not in members:
                        status = "unresolved"
                    elif read_member(fd, key + ".complete", 64) != digest.encode("ascii"):
                        status = "completion_mismatch"
                    else:
                        verified += 1
                        continue
            except (OSError, ValueError, UnicodeError, StopIteration, RecursionError):
                status = "invalid_record"
            issues.append({"key": key, "status": status})
        current = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC)
        try:
            if identity(current) != start or not private(os.fstat(current), directory=True):
                raise ValueError("journal identity changed")
        finally:
            os.close(current)
        return {"schema": 1, "completed_record_pairs": verified, "unknown_entries": unknown,
                "issues": issues, "journal_consistent": not issues and unknown == 0,
                "remote_state_verified": False, "mutation_performed": False}
    finally:
        os.close(fd)


class InspectorTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.path = os.path.realpath(self.temp.name)
        self.addCleanup(self.temp.cleanup)

    def put(self, name, content):
        fd = os.open(os.path.join(self.path, name), os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "wb") as stream:
            stream.write(content)

    def pair(self, target, complete=True):
        key = target_key(target)
        digest = "a" * 64
        self.put(key + ".attempt", json.dumps(
            {"schema": 1, "target": target, "sha256": digest, "bytes": 1}).encode())
        if complete:
            self.put(key + ".complete", digest.encode())
        return key

    def test_completed_and_unresolved(self):
        self.pair("private:Done")
        key = self.pair("private:Pending", False)
        result = inspect(self.path)
        self.assertEqual(result["completed_record_pairs"], 1)
        self.assertEqual(result["issues"], [{"key": key, "status": "unresolved"}])
        self.assertFalse(result["journal_consistent"])
        self.assertNotIn("private:", json.dumps(result))

    def test_unknown_orphan_symlink_and_tampering(self):
        self.put("unknown", b"x")
        self.put("b" * 64 + ".complete", b"b" * 64)
        self.pair("completed")
        key = self.pair("tampered")
        with open(os.path.join(self.path, key + ".complete"), "wb") as stream:
            stream.write(b"c" * 64)
        key2 = target_key("symlink")
        os.symlink("/dev/null", os.path.join(self.path, key2 + ".attempt"))
        result = inspect(self.path)
        self.assertEqual(result["unknown_entries"], 1)
        self.assertEqual({issue["status"] for issue in result["issues"]},
                         {"orphan_completion", "completion_mismatch", "invalid_record"})

    def test_exclusive_writer_lease_blocks_inspection(self):
        fd = os.open(self.path, os.O_RDONLY | os.O_DIRECTORY)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            with self.assertRaises(BlockingIOError):
                inspect(self.path)
        finally:
            os.close(fd)
        self.assertTrue(inspect(self.path)["journal_consistent"])

    def test_owner_permissions_and_hardlink_rejected(self):
        key = self.pair("hardlink")
        os.link(os.path.join(self.path, key + ".attempt"), os.path.join(self.path, "extra"))
        self.assertEqual(inspect(self.path)["issues"][0]["status"], "invalid_record")
        # Group read alone violates the private directory policy. No need
        # to grant directory traversal to group or other users.
        os.chmod(self.path, 0o740)
        with self.assertRaises(ValueError):
            inspect(self.path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("journal", nargs="?")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        if args.journal:
            parser.error("--self-test does not take a journal")
        return 0 if unittest.TextTestRunner().run(
            unittest.defaultTestLoader.loadTestsFromTestCase(InspectorTests)).wasSuccessful() else 1
    if not args.journal:
        parser.error("journal directory required")
    try:
        report = inspect(args.journal)
    except (OSError, ValueError, StopIteration, RecursionError):
        print(json.dumps({"journal_consistent": False, "inspection_available": False,
                          "remote_state_verified": False, "mutation_performed": False}))
        return 3
    print(json.dumps(report, sort_keys=True))
    return 0 if report["journal_consistent"] else 2


if __name__ == "__main__":
    sys.exit(main())
