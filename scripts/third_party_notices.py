#!/usr/bin/env python3
"""Write the licence notices Voice.app carries for the open source code it is built from.

It covers each crate that the app and the `voice` command reach through normal dependencies, and each
package that the screens reach through their package.json's `dependencies`, which can be more than what the build
links. The screens' build tools are listed too, since they add code of their own; anything else the screens list
only for development is not, so the screens must not import it.
scripts/build-mac-app.sh runs it; the crates come from `cargo metadata`, the texts from the sources
cargo and pnpm have already fetched. It never uses the network.
"""
import json
import os
import re
import sys

USAGE = 'Usage: python3 -I scripts/third_party_notices.py <cargo metadata JSON> <screens folder> <new file>'
ROOTS = ('voice-app', 'voice-cli')
LICENCE_NAME = re.compile(r'(licen[cs]e|copying|notice|unlicense|copyright|third)', re.IGNORECASE)
CODE = ('.c', '.cc', '.cjs', '.css', '.h', '.js', '.json', '.mjs', '.py', '.rs', '.scss', '.svg', '.ts', '.vue')
PACKAGE_NAME = re.compile(r'(@[a-z0-9~-][a-z0-9._~-]*/)?[a-z0-9~-][a-z0-9._~-]*', re.IGNORECASE)
BUILD_TOOLS = ('vite', '@vitejs/plugin-vue')
MAX_FILE = 256 * 1024


def fail(message):
    sys.exit(f'third_party_notices: {message}')


def licence_files(folder):
    """The names of the licence files at the top of a folder."""
    return [name for name in sorted(os.listdir(folder)) if LICENCE_NAME.match(name)
            and not name.lower().endswith(CODE) and not os.path.isdir(os.path.join(folder, name))]


def licence_files_below(folder):
    """A crate compiles its whole folder, copied-in code included, so its licence files can be anywhere in it."""
    names = []
    for parent, folders, _ in os.walk(folder):
        folders[:] = [name for name in folders if name != '.git']
        names += [os.path.relpath(os.path.join(parent, name), folder) for name in licence_files(parent)]
    return names


def entry(heading, facts, root, paths):
    """One crate's or package's block. A licence file must be a real file inside `root`, and not in its
    .git folder, which holds the name of whoever cloned it."""
    block = ['=' * 80, heading, *(f'{name}: {" ".join(str(value or "not stated").split())}' for name, value in facts)]
    texts = []
    for name, path in paths:
        real = os.path.realpath(path)
        if os.path.commonpath([real, root]) != root or '.git' in os.path.relpath(real, root).lower().split(os.sep):
            fail(f'the licence file {name} of {heading} leads outside its package')
        if not os.path.isfile(real):
            fail(f'the licence file {name} of {heading} is missing')
        with open(real, 'rb') as file:
            data = file.read(MAX_FILE + 1)
        if len(data) > MAX_FILE:
            fail(f'the licence file {name} of {heading} is over 256 KiB')
        texts += [f'--- {name} ---', data.decode('utf-8', 'replace').rstrip('\n')]
    block += [f'Files: {", ".join(name for name, _ in paths) or "none in the package"}', '-' * 80, *texts]
    return '\n'.join(block) + '\n', bool(paths)


def crates(metadata):
    packages = {package['id']: package for package in metadata['packages']}
    nodes = {node['id']: node for node in metadata['resolve']['nodes']}
    members = set(metadata['workspace_members'])
    roots = {packages[key]['name']: key for key in members if packages[key]['name'] in ROOTS}
    for name in ROOTS:
        if name not in roots:
            fail(f'{name} is not in the cargo metadata')
    pending, seen = list(roots.values()), set()
    while pending:
        key = pending.pop()
        if key not in seen:
            seen.add(key)
            # A null kind is a normal dependency; the others are only for building or testing.
            pending += [dep['pkg'] for dep in nodes[key]['deps']
                        if any(kind['kind'] is None for kind in dep['dep_kinds'])]
    for key in seen - members:
        package = packages[key]
        heading = f'{package["name"]} {package["version"]}'
        if not package['source']:
            fail(f'the crate {heading} comes from a folder on this computer')
        folder = root = os.path.realpath(os.path.dirname(package['manifest_path']))
        # Cargo marks the top of each download, so a crate inside a repository can use the repository's licence.
        while not os.path.isfile(os.path.join(root, '.cargo-ok')):
            if root == os.path.dirname(root):
                root = folder
                break
            root = os.path.dirname(root)
        paths = {name: os.path.join(folder, name) for name in licence_files_below(folder)}
        if not licence_files(folder):
            paths.update((name, os.path.join(root, name)) for name in licence_files(root))
        if package['license_file']:
            paths[os.path.normpath(package['license_file'])] = os.path.join(folder, package['license_file'])
        facts = [('Licence', package['license']), ('Source', package['source']), ('Repository', package['repository'])]
        yield package['name'], package['version'], entry(heading, facts, root, sorted(paths.items()))


def installed(folder, name):
    """Where a package's own dependency is installed, looked up as Node does."""
    if not PACKAGE_NAME.fullmatch(name):
        fail(f'{name} is not a package name')
    while True:
        found = os.path.join(folder, 'node_modules', name)
        if os.path.isfile(os.path.join(found, 'package.json')):
            return os.path.realpath(found)
        if folder == os.path.dirname(folder):
            fail(f'the package {name} is not installed; run: pnpm -C builder/ui install --frozen-lockfile')
        folder = os.path.dirname(folder)


def package_json(folder):
    with open(os.path.join(folder, 'package.json'), encoding='utf-8') as file:
        return json.load(file)


def screens_packages(screens):
    package = package_json(screens)
    tools = {installed(screens, name) for name in BUILD_TOOLS if name in package.get('devDependencies', {})}
    pending, seen = [*tools, *(installed(screens, name) for name in package.get('dependencies', {}))], set()
    while pending:
        folder = pending.pop()
        if folder in seen:
            continue
        seen.add(folder)
        package = package_json(folder)
        if folder not in tools:
            pending += [installed(folder, name) for name in package.get('dependencies', {})]
        repository = package.get('repository')
        if isinstance(repository, dict):
            repository = repository.get('url')
        facts = [('Licence', package.get('license')), ('Repository', repository)]
        paths = [(name, os.path.join(folder, name)) for name in licence_files(folder)]
        yield package['name'], package['version'], entry(f'{package["name"]} {package["version"]}', facts, folder, paths)


def main(arguments):
    if len(arguments) != 3:
        print(USAGE, file=sys.stderr)
        return 2
    metadata_path, screens, out = arguments
    with open(metadata_path, encoding='utf-8') as file:
        metadata = json.load(file)
    rust, web = sorted(set(crates(metadata))), sorted(set(screens_packages(os.path.realpath(screens))))
    missing = sum(not has_files for _, _, (_, has_files) in rust + web)
    text = f"""Third-party notices for Voice

Voice is built from the open source code below: {len(rust)} Rust crates and {len(web)} packages its screens use. The
list can hold more than the finished app does. Each entry's licence and notice files follow its heading, as its
source ships them; {missing} of them ship no licence file, and their licence is the one their entry names.

Voice's own licence is in LICENSE. Radio comes with Voice as a program of its own; its licence and notices are in the
radio folder. The Rust standard library's licences are those of the Rust project.

""" + ''.join(block for _, _, (block, _) in rust + web)
    if os.path.expanduser('~') in text or os.path.realpath(screens) in text:
        fail('the notices hold a path from this computer')
    with open(out, 'x', encoding='utf-8', newline='\n') as file:
        file.write(text)
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
