#!/usr/bin/env python3
"""Bind package inputs to source and license hashes; never publish build paths."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / 'dist'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def source_digest():
    names = subprocess.check_output(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '-z'], cwd=ROOT).decode().split('\0')
    result = hashlib.sha256()
    for name in sorted(set(names)):
        path = ROOT / name
        if not name or not path.is_file():
            continue
        result.update(name.encode() + b'\0' + path.read_bytes() + b'\0')
    return result.hexdigest()


def license_inputs():
    names = ['Cargo.toml', 'Cargo.lock', 'about.toml', 'about.hbs', 'THIRD_PARTY_NOTICES.md']
    names += [p.relative_to(ROOT).as_posix() for p in (ROOT / 'licenses').rglob('*') if p.is_file()]
    names += ['vendor/winit/LICENSE', 'vendor/iced_tiny_skia/LICENSE', 'vendor/iced_renderer/LICENSE', 'vendor/winit/docs/res/ATTRIBUTION.md']
    return {name: digest(ROOT / name) for name in sorted(names)}


def record_build(binary, output=None):
    data = {
        'name': 'codex-mini',
        'version': tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version'],
        'binary_sha256': digest(binary),
        'source_sha256': source_digest(),
    }
    (output or DIST / 'BUILD_INFO.json').write_text(json.dumps(data, indent=2) + '\n')


def record_licenses():
    data = {'inputs': license_inputs(), 'html_sha256': digest(DIST / 'THIRD_PARTY_LICENSES.html')}
    (DIST / 'LICENSES_INFO.json').write_text(json.dumps(data, indent=2) + '\n')


def check(binary):
    build = json.loads((DIST / 'BUILD_INFO.json').read_text())
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    if (build['version'] != version or build['binary_sha256'] != digest(binary)
            or build['source_sha256'] != source_digest()):
        raise ValueError('Build inputs changed. Rebuild with scripts/build.sh or scripts/build.ps1.')
    licenses = json.loads((DIST / 'LICENSES_INFO.json').read_text())
    if (licenses['inputs'] != license_inputs()
            or licenses['html_sha256'] != digest(DIST / 'THIRD_PARTY_LICENSES.html')):
        raise ValueError('License inputs changed. Run scripts/generate-licenses.py first.')
    spec = importlib.util.spec_from_file_location('publication', ROOT / 'scripts/check-publication.py')
    gate = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gate)
    issues = gate.inspect_binary(binary)
    if issues:
        raise ValueError('\n'.join(issues))
    print('Release inputs match the source and generated licenses.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--record-build', type=Path)
    group.add_argument('--record-licenses', action='store_true')
    group.add_argument('--check', type=Path)
    parser.add_argument('--build-info', type=Path, help='destination for --record-build')
    args = parser.parse_args()
    DIST.mkdir(exist_ok=True)
    if args.record_build:
        record_build(args.record_build, args.build_info)
    elif args.record_licenses:
        record_licenses()
    else:
        check(args.check)


if __name__ == '__main__':
    main()
