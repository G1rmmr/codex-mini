"""Privacy regressions: upstream attribution, old credentials and release binaries."""
import importlib.util
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
import zipfile

SPEC = importlib.util.spec_from_file_location('gate', Path(__file__).resolve().parents[1] / 'scripts/check-publication.py')
GATE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(GATE)


class PublicationTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix='codex-mini-publication-')
        self.previous = Path.cwd()
        os.chdir(self.directory.name)
        self.git('init', '-b', 'main')
        self.git('config', 'user.name', 'tester')
        self.git('config', 'user.email', 'tester@users.noreply.github.com')

    def tearDown(self):
        os.chdir(self.previous)
        self.directory.cleanup()

    def git(self, *args):
        return subprocess.check_output(['git', *args], stderr=subprocess.DEVNULL)

    def commit(self, name):
        self.git('add', '.')
        self.git('commit', '-m', name)

    def test_upstream_author_email_is_preserved_but_other_files_still_fail(self):
        upstream = Path('vendor/winit/Cargo.toml')
        upstream.parent.mkdir(parents=True)
        email = 'upstream@' + 'mail.invalid'
        upstream.write_text('authors = ["' + email + '"]\n')
        self.assertEqual(GATE.inspect_source(), [])
        Path('README.md').write_text(email)
        self.assertTrue(any('README.md' in issue for issue in GATE.inspect_source()))

    def test_upstream_allowance_does_not_hide_credentials(self):
        path = Path('vendor/winit/Cargo.toml')
        path.parent.mkdir(parents=True)
        path.write_bytes(b'sk-' + b'x' * 32)
        issues = GATE.inspect_source()
        self.assertTrue(any('credential' in issue for issue in issues))
        self.assertTrue(all('x' * 32 not in issue for issue in issues))

    def test_deleted_historical_credential_is_detected(self):
        Path('README.md').write_bytes(b'sk-' + b'x' * 32)
        self.commit('initial')
        Path('README.md').write_text('clean')
        self.commit('remove credential')
        self.assertEqual(GATE.inspect_source(), [])
        self.assertTrue(any('history blob' in issue for issue in GATE.inspect_history()))

    def test_utf16_binary_build_path_is_detected_without_printing_it(self):
        private_path = '/' + 'home/' + 'private-person/project'
        issues = GATE.inspect_binary_data('codex-mini.exe', private_path.encode('utf-16le'))
        self.assertTrue(any('utf-16le' in issue for issue in issues))
        self.assertTrue(all('private-person' not in issue for issue in issues))

    def test_force_added_private_backup_is_rejected(self):
        Path('private.bundle').write_bytes(b'private backup')
        self.assertTrue(any('private/local file' in issue for issue in GATE.inspect_source()))

    def test_clean_local_binary_passes(self):
        self.assertEqual(GATE.inspect_binary_data('codex-mini', b'ELF synthetic executable'), [])

    def test_signed_executable_must_match_the_archive_manifest(self):
        unsigned = b'Mach-O unsigned executable'
        signed = unsigned + b' ad-hoc signature'
        html = b'<html>Dependency licenses</html>'
        files = {name: b'License or documentation' for name in [
            'LICENSE', 'README.md', 'THIRD_PARTY_NOTICES.md',
            'licenses/Pretendard-1.3.9-OFL.txt',
        ]}
        files['Codex Mini.app/Contents/MacOS/codex-mini'] = signed
        files['THIRD_PARTY_LICENSES.html'] = html
        files['LICENSES_INFO.json'] = json.dumps({'html_sha256': hashlib.sha256(html).hexdigest()}).encode()
        for binary, passes in [(unsigned, False), (signed, True)]:
            files['BUILD_INFO.json'] = json.dumps({'binary_sha256': hashlib.sha256(binary).hexdigest()}).encode()
            archive = Path('release.zip')
            with zipfile.ZipFile(archive, 'w') as package:
                for name, data in files.items():
                    package.writestr('codex-mini-1.0.0/' + name, data)
            issues = GATE.inspect_archive(archive)
            if passes:
                self.assertEqual(issues, [])
            else:
                self.assertTrue(any('BUILD_INFO.json payload hash mismatch' in issue for issue in issues))


if __name__ == '__main__':
    unittest.main()
