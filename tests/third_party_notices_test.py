#!/usr/bin/env python3
"""Tests for scripts/third_party_notices.py, on invented crates and packages."""
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'scripts/third_party_notices.py'
REGISTRY = 'registry+https://example.com/index'


class Notices(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.top = Path(scratch.name).resolve()
        self.ui = self.top / 'ui'
        self.packages, self.nodes, self.members = [], {}, []
        self.crate('voice-app', source=None)
        self.crate('voice-cli', source=None)
        self.npm(self.ui, 'screens', dependencies={})

    def crate(self, name, version='1.0.0', source=REGISTRY, files=None, folder=None, **fields):
        folder = folder or self.top / 'cargo' / f'{name}-{version}'
        folder.mkdir(parents=True, exist_ok=True)
        for file, text in (files or {}).items():
            (folder / file).write_text(text)
        key = f'{name}@{version}#{source}'
        self.packages.append({'id': key, 'name': name, 'version': version, 'source': source, 'license': 'MIT',
                              'license_file': None, 'repository': None,
                              'manifest_path': str(folder / 'Cargo.toml'), **fields})
        self.nodes[key] = []
        if source is None:
            self.members.append(key)
        return key

    def needs(self, parent, child, *kinds):
        parent = next((key for key in self.nodes if key.startswith(f'{parent}@')))
        self.nodes[parent].append({'pkg': child, 'dep_kinds': [{'kind': kind} for kind in kinds or (None,)]})

    def npm(self, folder, name, version='1.0.0', files=None, **fields):
        folder.mkdir(parents=True, exist_ok=True)
        (folder / 'package.json').write_text(json.dumps({'name': name, 'version': version, 'license': 'MIT', **fields}))
        for file, text in (files or {}).items():
            (folder / file).write_text(text)

    def run_script(self):
        metadata = self.top / 'metadata.json'
        metadata.write_text(json.dumps({
            'packages': self.packages, 'workspace_members': self.members,
            'resolve': {'nodes': [{'id': key, 'deps': deps} for key, deps in self.nodes.items()]}}))
        self.out = self.top / 'NOTICES'
        return subprocess.run([sys.executable, '-I', str(SCRIPT), str(metadata), str(self.ui), str(self.out)],
                              capture_output=True, text=True, env={**os.environ, 'HOME': str(self.top / 'home')})

    def written(self):
        result = self.run_script()
        self.assertEqual(result.returncode, 0, result.stderr)
        return self.out.read_text()

    def refused(self, message):
        result = self.run_script()
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(message, result.stderr)
        self.assertFalse(self.out.exists())

    def test_crates_the_app_and_the_command_link_are_listed_with_their_texts(self):
        core = self.crate('voice-core', source=None)
        deep = self.crate('deep', '2.1.0', files={'LICENSE-MIT': "deep's terms\n", 'NOTICE': "deep's notice",
                                                  'README.md': 'not a licence\n'},
                          license='MIT OR Apache-2.0', repository='https://example.com/deep')
        cli = self.crate('cli-only', files={'COPYING': 'cli terms\n'})
        self.needs('voice-app', core)
        self.needs('voice-core', deep)
        self.needs('voice-cli', cli)
        text = self.written()
        self.assertIn('deep 2.1.0\nLicence: MIT OR Apache-2.0\nSource: ' + REGISTRY
                      + '\nRepository: https://example.com/deep\nFiles: LICENSE-MIT, NOTICE\n', text)
        self.assertIn("--- LICENSE-MIT ---\ndeep's terms\n--- NOTICE ---\ndeep's notice\n", text)
        self.assertIn('--- COPYING ---\ncli terms\n', text)
        self.assertNotIn('not a licence', text)
        self.assertNotIn('voice-core', text)
        self.assertIn('2 Rust crates and 0 packages', text)

    def test_build_and_test_only_crates_are_left_out(self):
        both = self.crate('both', files={'LICENSE': 'both terms\n'})
        for name, kind in (('builder', 'build'), ('tester', 'dev')):
            self.needs('voice-app', self.crate(name, files={'LICENSE': f'{name} terms\n'}), kind)
        self.needs('voice-app', both, 'dev', None)
        text = self.written()
        self.assertIn('both terms', text)
        self.assertNotIn('builder terms', text)
        self.assertNotIn('tester terms', text)

    def test_a_crate_without_a_licence_file_is_named_and_counted(self):
        self.needs('voice-app', self.crate('bare', license='Zlib', repository='two\nlines'))
        text = self.written()
        self.assertIn('bare 1.0.0\nLicence: Zlib\n', text)
        self.assertIn('Repository: two lines\nFiles: none in the package\n', text)
        self.assertIn('1 of them ship no licence file', text)

    def test_a_crate_inside_a_repository_uses_the_repositorys_licence(self):
        repo = self.top / 'cargo' / 'git-repo'
        (repo / 'crates' / 'inner').mkdir(parents=True)
        (repo / '.cargo-ok').write_text('')
        (repo / 'LICENSE').write_text('repository terms\n')
        (repo.parent / 'LICENSE').write_text("somebody else's terms\n")
        self.needs('voice-app', self.crate('inner', source='git+https://example.com/repo', folder=repo / 'crates' / 'inner'))
        text = self.written()
        self.assertIn('repository terms', text)
        self.assertNotIn("somebody else's terms", text)

    def test_a_crate_inside_a_repository_keeps_its_own_licence(self):
        repo = self.top / 'cargo' / 'git-repo'
        self.needs('voice-app', self.crate('own', source='git+https://example.com/repo', folder=repo / 'own',
                                           files={'LICENSE': 'own terms\n'}))
        (repo / '.cargo-ok').write_text('')
        (repo / 'LICENSE').write_text('repository terms\n')
        text = self.written()
        self.assertIn('own terms', text)
        self.assertNotIn('repository terms', text)

    def test_a_licence_file_the_manifest_names_is_included(self):
        self.needs('voice-app', self.crate('named', files={'terms.txt': 'named terms\n'}, license_file='terms.txt'))
        self.assertIn('--- terms.txt ---\nnamed terms\n', self.written())

    def test_licence_files_below_a_crates_top_folder_are_included_but_not_code(self):
        folder = self.top / 'cargo' / 'copied-1.0.0'
        (folder / 'src' / 'vendored').mkdir(parents=True)
        (folder / 'src' / 'vendored' / 'LICENSE-OTHER').write_text('vendored terms\n')
        (folder / 'src' / 'copying.rs').write_text('fn copying() {}\n')
        (folder / 'third_party').mkdir()
        self.needs('voice-app', self.crate('copied', files={'LICENSE': 'copied terms\n'}))
        text = self.written()
        self.assertIn('Files: LICENSE, src/vendored/LICENSE-OTHER\n', text)
        self.assertIn('vendored terms', text)

    def test_a_licence_file_over_the_limit_is_refused(self):
        self.needs('voice-app', self.crate('long', files={'LICENSE': 'x' * (256 * 1024 + 1)}))
        self.refused('LICENSE of long 1.0.0 is over 256 KiB')

    def test_the_screens_packages_are_listed_through_their_own_dependencies(self):
        store = self.ui / 'node_modules' / '.store'
        self.npm(self.ui, 'screens', dependencies={'shown': '1'}, devDependencies={'tool': '1'})
        self.npm(self.ui / 'node_modules' / 'tool', 'tool', files={'LICENSE': 'tool terms\n'})
        self.npm(store / 'shown' / 'node_modules' / 'shown', 'shown', files={'LICENSE.md': 'shown terms\n'},
                 dependencies={'@scope/below': '3'}, repository={'url': 'https://example.com/shown'})
        self.npm(store / 'shown' / 'node_modules' / '@scope' / 'below', '@scope/below', '3.0.0',
                 files={'LICENSE': 'below terms\n'}, dependencies={'shown': '1'})
        (self.ui / 'node_modules' / 'shown').symlink_to(store / 'shown' / 'node_modules' / 'shown')
        text = self.written()
        self.assertIn('shown 1.0.0\nLicence: MIT\nRepository: https://example.com/shown\nFiles: LICENSE.md\n', text)
        self.assertIn('@scope/below 3.0.0\n', text)
        self.assertIn('below terms', text)
        self.assertNotIn('tool terms', text)
        self.assertIn('0 Rust crates and 2 packages', text)

    def test_the_screens_build_tools_are_listed_without_their_own_dependencies(self):
        self.npm(self.ui, 'screens', devDependencies={'vite': '1', '@vitejs/plugin-vue': '1', 'tool': '1'})
        for tool in ('vite', '@vitejs/plugin-vue'):
            self.npm(self.ui / 'node_modules' / tool, tool, files={'LICENSE.md': f'{tool} terms\n'}, dependencies={'absent': '1'})
        text = self.written()
        self.assertIn('vite terms', text)
        self.assertIn('@vitejs/plugin-vue terms', text)
        self.assertIn('0 Rust crates and 2 packages', text)

    def test_a_build_tool_that_is_also_a_dependency_brings_its_own(self):
        self.npm(self.ui, 'screens', dependencies={'vite': '1'}, devDependencies={'vite': '1'})
        self.npm(self.ui / 'node_modules' / 'vite', 'vite', dependencies={'below': '1'})
        self.npm(self.ui / 'node_modules' / 'below', 'below', files={'LICENSE': 'below terms\n'})
        text = self.written()
        self.assertIn('below terms', text)
        self.assertIn('0 Rust crates and 2 packages', text)

    def test_the_order_does_not_depend_on_the_metadata(self):
        for name in ('zeta', 'alpha', 'midway'):
            self.needs('voice-app', self.crate(name, files={'LICENSE': f'{name} terms\n'}))
        first = self.written()
        self.out.unlink()
        self.packages.reverse()
        self.nodes['voice-app@1.0.0#None'].reverse()
        self.assertEqual(first, self.written())
        self.assertLess(first.index('alpha terms'), first.index('midway terms'))
        self.assertLess(first.index('midway terms'), first.index('zeta terms'))

    def test_a_licence_file_that_leads_outside_its_package_is_refused(self):
        secret = self.top / 'secret'
        secret.write_text('private\n')
        key = self.crate('linked')
        (self.top / 'cargo' / 'linked-1.0.0' / 'LICENSE').symlink_to(secret)
        self.needs('voice-app', key)
        self.refused('LICENSE of linked 1.0.0 leads outside its package')

    def test_a_licence_file_the_manifest_names_outside_its_package_is_refused(self):
        self.needs('voice-app', self.crate('outside', license_file='../../secret'))
        (self.top / 'secret').write_text('private\n')
        self.refused('secret of outside 1.0.0 leads outside its package')

    def test_the_repositorys_own_git_folder_is_never_read(self):
        repo = self.top / 'cargo' / 'git-repo'
        (repo / '.git' / 'logs').mkdir(parents=True)
        (repo / '.git' / 'logs' / 'HEAD').write_text('who cloned it\n')
        (repo / '.git' / 'LICENSE').write_text('a branch name\n')
        (repo / '.cargo-ok').write_text('')
        key = self.crate('repo', source='git+https://example.com/repo', folder=repo, files={'COPYING': 'repo terms\n'})
        self.needs('voice-app', key)
        self.assertIn('Files: COPYING\n', self.written())
        self.out.unlink()
        # A Mac's disk opens .git by any case.
        for name in ('.git', '.GIT'):
            with self.subTest(name=name):
                (repo / 'LICENSE').unlink(missing_ok=True)
                (repo / 'LICENSE').symlink_to(repo / name / 'logs' / 'HEAD')
                self.refused('LICENSE of repo 1.0.0 leads outside its package')

    def test_a_named_licence_file_does_not_replace_the_one_at_the_top(self):
        folder = self.top / 'cargo' / 'two-1.0.0'
        (folder / 'sub').mkdir(parents=True)
        (folder / 'sub' / 'LICENSE').write_text('sub terms\n')
        self.needs('voice-app', self.crate('two', files={'LICENSE': 'top terms\n'}, license_file='./sub/LICENSE'))
        text = self.written()
        self.assertIn('Files: LICENSE, sub/LICENSE\n', text)
        self.assertIn('top terms', text)

    def test_a_package_name_that_is_a_path_is_refused(self):
        self.npm(self.top / 'private', 'private', files={'LICENSE': 'private\n'})
        for name in (str(self.top / 'private'), '../../private', 'shown/../../../private', '..', '@scope/..', '@../private'):
            with self.subTest(name=name):
                self.npm(self.ui, 'screens', dependencies={name: '1'})
                self.refused('is not a package name')

    def test_a_licence_file_the_manifest_names_that_is_missing_is_refused(self):
        self.needs('voice-app', self.crate('gone', license_file='terms.txt'))
        self.refused('terms.txt of gone 1.0.0 is missing')

    def test_a_crate_from_a_folder_on_this_computer_is_refused(self):
        self.needs('voice-app', self.crate('local', source=None))
        self.members.pop()
        self.refused('local 1.0.0 comes from a folder on this computer')

    def test_a_package_that_is_not_installed_is_refused(self):
        self.npm(self.ui, 'screens', dependencies={'absent': '1'})
        self.refused('absent is not installed')

    def test_no_path_from_this_computer_reaches_the_file(self):
        key = self.crate('leaky')
        self.needs('voice-app', key)
        for folder in ('home', 'ui'):
            with self.subTest(folder=folder):
                (self.top / 'cargo/leaky-1.0.0/LICENSE').write_text(f'built in {self.top}/{folder}/src\n')
                self.refused('the notices hold a path from this computer')

    def test_an_existing_file_is_left_alone(self):
        (self.top / 'NOTICES').write_text('mine\n')
        self.assertEqual(self.run_script().returncode, 1)
        self.assertEqual((self.top / 'NOTICES').read_text(), 'mine\n')

    def test_metadata_without_the_command_is_refused(self):
        self.packages.pop()
        self.members.pop()
        self.refused('voice-cli is not in the cargo metadata')

    def test_wrong_arguments_print_the_usage(self):
        result = subprocess.run([sys.executable, '-I', str(SCRIPT)], capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn('Usage:', result.stderr)


if __name__ == '__main__':
    unittest.main()
