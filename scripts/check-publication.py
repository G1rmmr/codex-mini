#!/usr/bin/env python3
"""Offline publication gate. Report locations/categories, never matched values."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import zipfile

SECRET = re.compile(rb"(?:sk-(?:proj-|svcacct-)?[A-Za-z0-9_-]{24,}|gh[pousr]_[A-Za-z0-9_]{30,}|github_pat_[A-Za-z0-9_]{30,}|AKIA[0-9A-Z]{16}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----|eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})")
HOME = re.compile(rb"(?:[A-Za-z]:[\\/]+Users[\\/]+[^\\/\x00\r\n\t \"<>]+|(?<![A-Za-z0-9_./-])/(?:Users|home)/[A-Za-z0-9_.-]+)")
EMAIL = re.compile(rb"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}")
# Preserve upstream author metadata; it is attribution, not the maintainer's data.
UPSTREAM_EMAIL_FILES = {
    "vendor/winit/Cargo.toml", "vendor/winit/Cargo.toml.orig",
    "vendor/iced_tiny_skia/Cargo.toml", "vendor/iced_tiny_skia/Cargo.toml.orig",
}
PRIVATE_FILE = re.compile(r"(?:^|/)(?:auth\.json|settings\.json|\.env(?:\..*)?|[^/]+\.(?:bundle|pem|key|p12|pfx|log|sqlite3?|db)(?:-[^/]*)?)$", re.I)


def git(*args):
    return subprocess.check_output(["git", *args])


def public_email(email):
    return email.endswith(b"@users.noreply.github.com") or email == b"noreply@github.com"


def inspect_source():
    issues = []
    files = git("ls-files", "--cached", "--others", "--exclude-standard", "-z").decode().split("\0")
    for name in files:
        path = Path(name)
        if not path.is_file():
            continue
        if PRIVATE_FILE.search(name) and path.name != ".env.example":
            issues.append(f"{name}: private/local file must not be published")
        data = path.read_bytes()
        for label, pattern in [("credential/private-key format", SECRET), ("personal home path", HOME)]:
            for match in pattern.finditer(data):
                issues.append(f"{name}:{data[:match.start()].count(bytes([10])) + 1}: {label}")
        if (path.suffix.lower() in {".otf", ".png", ".rgba"}
                or name.startswith("licenses/") or name in UPSTREAM_EMAIL_FILES):
            continue
        for match in EMAIL.finditer(data):
            email = match.group()
            domain = email.split(b"@")[-1]
            if not public_email(email) and domain not in {b"example.com", b"example.org", b"example.net"}:
                issues.append(f"{name}:{data[:match.start()].count(bytes([10])) + 1}: non-noreply email")
    return issues


def inspect_history(all_refs=False):
    issues = []
    # A release publishes HEAD's ancestry. Audit every local ref explicitly when
    # cleaning old branches/tags; private local backups do not enter a push.
    revision = "--all" if all_refs else "HEAD"
    for commit in git("rev-list", revision).decode().splitlines():
        data = git("show", "-s", "--format=%an%x00%ae%x00%cn%x00%ce%x00%B", commit)
        author, email, committer, committer_email, body = data.split(b"\0", 4)
        if not public_email(email) or not public_email(committer_email):
            issues.append(f"commit {commit[:12]}: author/committer email is not noreply")
        if not all(re.fullmatch(rb"[A-Za-z0-9_.\[\]-]+", name) for name in (author, committer)):
            issues.append(f"commit {commit[:12]}: use a public handle instead of a personal name")
        if any(not public_email(m.group()) for m in EMAIL.finditer(body)):
            issues.append(f"commit {commit[:12]}: non-noreply email in commit message")
    for row in git("rev-list", "--objects", revision).splitlines():
        oid, _, name = row.partition(b" ")
        if git("cat-file", "-t", oid.decode()).strip() != b"blob":
            continue
        if SECRET.search(git("cat-file", "blob", oid.decode())):
            issues.append(f"history blob {oid[:12].decode()} ({name.decode(errors='replace')}): credential/private-key format")
    return issues


def inspect_binary_data(name, data):
    issues = []
    for encoding in ("utf-8", "utf-16le"):
        decoded = data if encoding == "utf-8" else data.decode(encoding, errors="ignore").encode("utf-8")
        if HOME.search(decoded):
            issues.append(f"{name}: personal home path in {encoding} binary strings")
    if SECRET.search(data):
        issues.append(f"{name}: credential/private-key format in binary")
    return issues


def inspect_binary(path):
    return inspect_binary_data(path.name, path.read_bytes())


def inspect_archive(path):
    issues = []
    if path.suffix == ".zip":
        with zipfile.ZipFile(path) as archive:
            entries = {n: archive.read(n) for n in archive.namelist() if not n.endswith("/")}
    else:
        with tarfile.open(path) as archive:
            entries = {n.name: archive.extractfile(n).read() for n in archive.getmembers() if n.isfile()}
    for name, data in entries.items():
        if Path(name).name in {"codex-mini", "codex-mini.exe"}:
            issues.extend(inspect_binary_data(f"{path.name}/{name}", data))
        elif SECRET.search(data):
            issues.append(f"{path.name}/{name}: credential/private-key format")
    required = {"LICENSE", "README.md", "THIRD_PARTY_NOTICES.md", "THIRD_PARTY_LICENSES.html", "licenses/Pretendard-1.3.9-OFL.txt", "BUILD_INFO.json", "LICENSES_INFO.json"}
    for name in required:
        if not any(n.endswith("/" + name) for n in entries):
            issues.append(f"{path.name}: missing {name}")
    binaries = [data for name, data in entries.items() if Path(name).name in {"codex-mini", "codex-mini.exe"}]
    for manifest, field, payloads in [
        ("BUILD_INFO.json", "binary_sha256", binaries),
        ("LICENSES_INFO.json", "html_sha256", [data for name, data in entries.items() if name.endswith("/THIRD_PARTY_LICENSES.html")]),
    ]:
        records = [data for name, data in entries.items() if name.endswith("/" + manifest)]
        if len(records) != 1 or len(payloads) != 1:
            issues.append(f"{path.name}: expected one {manifest} and its payload")
            continue
        try:
            expected = json.loads(records[0])[field]
        except (ValueError, KeyError, TypeError):
            issues.append(f"{path.name}: invalid {manifest}")
            continue
        if expected != hashlib.sha256(payloads[0]).hexdigest():
            issues.append(f"{path.name}: {manifest} payload hash mismatch")
    return issues


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--history", action="store_true")
    parser.add_argument("--all-refs", action="store_true", help="also audit old local branches and tags")
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--archive", type=Path)
    args = parser.parse_args()
    issues = inspect_source()
    if args.history:
        issues.extend(inspect_history(args.all_refs))
    if args.binary:
        issues.extend(inspect_binary(args.binary))
    if args.archive:
        issues.extend(inspect_archive(args.archive))
    if issues:
        print("Publication check failed:", file=sys.stderr)
        for issue in sorted(set(issues)):
            print(f"  {issue}", file=sys.stderr)
        return 1
    print("Publication privacy check passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
