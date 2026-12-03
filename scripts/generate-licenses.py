#!/usr/bin/env python3
"""Generate an exact all-features inventory and redistributable license texts."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
HEADER = '''# Third-party notices

Codex Mini's original code and icon are MIT-licensed. Dependencies, fonts and vendored
materials retain their own licenses; the root MIT license does not relicense them.

The inventory below is generated from `cargo metadata --locked --all-features`
and includes optional GPU, build, test and platform-specific dependencies.
The default build uses Iced with tiny-skia software rendering and no browser.

## Bundled font

Unmodified Pretendard 1.3.9 Regular and Bold are embedded for Korean and English
text. Copyright (c) 2021, Kil Hyung-jin, with Reserved Font Name Pretendard.
SIL Open Font License 1.1. [Full license](licenses/Pretendard-1.3.9-OFL.txt).
[Source](https://github.com/orioncactus/pretendard/tree/5c41199ea0024a9e0b2cb31735265056e5472d76/packages/pretendard/dist/public/static).

Release archives contain `THIRD_PARTY_LICENSES.html` with the selected dependency
license texts and a copy of the font license. Keep these with redistributed apps.

## Vendored source

Patched winit 0.30.13 retains its Apache-2.0 license. Patched iced_tiny_skia 0.14.1
and iced_renderer 0.14.0 retain their Iced MIT copyright and license. [Patch provenance](vendor/README.md).
Modified Apache files identify the Codex Mini changes in their headers.

The documentation-only `vendor/winit/docs/res/keyboard_*.svg` images are
**CC BY-SA 4.0**, not MIT or Apache-2.0. Their creator Tomiĉo and derivative author
John Nunley, original source, modification notice and license link are preserved
in [the upstream attribution](vendor/winit/docs/res/ATTRIBUTION.md).
These images are not embedded in the application or included in binary packages.

## Optional RTK executable

The installer downloads the unmodified OSS build of
[RTK 1.2.0](https://github.com/rtk-ai/rtk/releases/tag/v1.2.0).
Apache-2.0. [License](licenses/RTK-1.2.0-APACHE-2.0.txt).
RTK is a separate optional process and is not bundled in Codex Mini release archives.

## Resolved packages

| Package | Version | License |
| --- | --- | --- |
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cargo-about', default='cargo-about')
    parser.add_argument('--inventory-only', action='store_true')
    parser.add_argument('--check-inventory', action='store_true')
    parser.add_argument('--offline', action='store_true')
    args = parser.parse_args()
    command = ['cargo', 'metadata', '--locked', '--all-features', '--format-version', '1']
    if args.offline:
        command.append('--offline')
    packages = json.loads(subprocess.check_output(command, cwd=ROOT))['packages']
    rows = []
    for package in sorted(packages, key=lambda p: (p['name'], p['version'])):
        if package['name'] == 'codex-mini':
            continue
        if not package['license']:
            raise ValueError('Missing license for ' + package['name'])
        name = package['name']
        if package.get('repository'):
            name = f"[{name}]({package['repository']})"
        rows.append(f"| {name} | {package['version']} | {package['license']} |\n")
    inventory = HEADER + ''.join(rows)
    target = ROOT / 'THIRD_PARTY_NOTICES.md'
    if args.check_inventory:
        if target.read_text() != inventory:
            raise ValueError('Stale inventory. Run scripts/generate-licenses.py --inventory-only.')
    else:
        target.write_text(inventory)
    if args.inventory_only:
        return
    (ROOT / 'dist').mkdir(exist_ok=True)
    subprocess.run([args.cargo_about, 'generate', '--locked', '--all-features', '--fail',
                    'about.hbs', '-o', 'dist/THIRD_PARTY_LICENSES.html'], cwd=ROOT, check=True)
    subprocess.run([sys.executable, 'scripts/release-inputs.py', '--record-licenses'], cwd=ROOT, check=True)


if __name__ == '__main__':
    main()
