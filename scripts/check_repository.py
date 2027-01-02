#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
"""Static repository checks that run without building the firmware.

Validates Python/Shell syntax, YAML/JSON files, version metadata, Markdown
links and anchors, tracked secrets and executable bits so pull requests fail
fast.
"""
from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
IGNORED_DIRS = {'.git', '__pycache__', 'artifacts', 'logs', 'evidence', 'analysis', 'sources'}
SECRET_PATTERNS = (
    re.compile(r'(^|/)[^/]*\.key$'),
    re.compile(r'(^|/)id_(rsa|dsa|ecdsa|ed25519)(\.pub)?$'),
    re.compile(r'\.(p12|pfx|keystore|jks)$'),
)
MAX_TRACKED_BYTES = 5 * 1024 * 1024

errors: list[str] = []
notes: list[str] = []


def fail(message: str) -> None:
    errors.append(message)


def note(message: str) -> None:
    notes.append(message)


def tracked_files() -> list[str]:
    try:
        output = subprocess.run(
            ['git', '-C', str(ROOT), 'ls-files', '-z'],
            check=True, capture_output=True,
        ).stdout
        return [p for p in output.decode('utf-8').split('\0') if p]
    except (OSError, subprocess.CalledProcessError):
        files = []
        for path in sorted(ROOT.rglob('*')):
            if path.is_file() and not (IGNORED_DIRS & set(path.relative_to(ROOT).parts)):
                files.append(path.relative_to(ROOT).as_posix())
        return files


def index_modes() -> dict[str, str]:
    try:
        output = subprocess.run(
            ['git', '-C', str(ROOT), 'ls-files', '-s', '-z'],
            check=True, capture_output=True,
        ).stdout.decode('utf-8')
    except (OSError, subprocess.CalledProcessError):
        return {}
    modes = {}
    for entry in output.split('\0'):
        if entry:
            meta, name = entry.split('\t', 1)
            modes[name] = meta.split()[0]
    return modes


def read_text(path: Path) -> str | None:
    try:
        data = path.read_bytes()
    except OSError:
        return None
    if b'\0' in data[:4096]:
        return None
    return data.decode('utf-8', errors='replace')


def check_python(files: list[str]) -> None:
    checked = 0
    for name in files:
        if not name.endswith('.py'):
            continue
        source = read_text(ROOT / name)
        if source is None:
            continue
        try:
            compile(source, name, 'exec')
        except SyntaxError as error:
            fail(f'python syntax: {name}:{error.lineno}: {error.msg}')
        checked += 1
    note(f'python syntax: {checked} files')


def check_shell(files: list[str]) -> None:
    shell = shutil.which('sh')
    if shell is None:
        note('shell syntax: sh not available, skipped')
        return
    checked = 0
    for name in files:
        path = ROOT / name
        text = read_text(path)
        if text is None or not text.startswith('#!'):
            continue
        shebang = text.splitlines()[0]
        if not re.search(r'\b(sh|ash|bash)\b', shebang):
            continue
        result = subprocess.run([shell, '-n', str(path)], capture_output=True, text=True)
        if result.returncode != 0:
            detail = (result.stderr or result.stdout).strip().splitlines()
            fail(f'shell syntax: {name}: {detail[0] if detail else "sh -n failed"}')
        checked += 1
    note(f'shell syntax: {checked} files')


def check_yaml(files: list[str]) -> None:
    try:
        import yaml  # type: ignore[import-not-found]
    except ImportError:
        note('yaml: PyYAML not installed, skipped')
        return
    checked = 0
    for name in files:
        if not name.lower().endswith(('.yml', '.yaml')):
            continue
        text = read_text(ROOT / name)
        if text is None:
            continue
        try:
            yaml.safe_load(text)
        except yaml.YAMLError as error:
            fail(f'yaml: {name}: {error}')
        checked += 1
    note(f'yaml: {checked} files')


def check_json(files: list[str]) -> None:
    checked = 0
    for name in files:
        if not name.endswith('.json'):
            continue
        text = read_text(ROOT / name)
        if text is None:
            continue
        try:
            json.loads(text)
        except json.JSONDecodeError as error:
            fail(f'json: {name}: {error}')
        checked += 1
    note(f'json: {checked} files')


def check_version(files: list[str]) -> None:
    version_file = ROOT / 'VERSION'
    if not version_file.is_file():
        fail('version: VERSION file is missing')
        return
    version = version_file.read_text(encoding='utf-8').strip()
    if not re.fullmatch(r'\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?', version):
        fail(f'version: VERSION has unexpected format: {version!r}')
        return
    notes_text = read_text(ROOT / 'RELEASE_NOTES.md') or ''
    headings = [line[3:].strip() for line in notes_text.splitlines() if line.startswith('## ')]
    matches = [h for h in headings if h == f'v{version}']
    if len(matches) != 1:
        fail(f'version: RELEASE_NOTES.md must contain exactly one "## v{version}" section')
    if f'v{version}' not in (read_text(ROOT / 'README.md') or ''):
        fail(f'version: README.md does not mention v{version}')
    note(f'version: {version}')


def heading_slug(heading: str) -> str:
    """Approximate GitHub's heading anchor slug for Chinese and ASCII titles."""
    text = re.sub(r'`([^`]*)`', r'\1', heading.strip())
    text = re.sub(r'<[^>]+>', '', text).lower()
    chars = []
    for char in text:
        if char.isalnum() or char in '-_':
            chars.append(char)
        elif char.isspace():
            chars.append('-')
    return ''.join(chars)


def heading_anchors(text: str) -> set[str]:
    anchors: set[str] = set()
    seen: dict[str, int] = {}
    for line in text.splitlines():
        match = re.match(r'^#{1,6}\s+(.*?)\s*#*\s*$', line)
        if not match:
            continue
        slug = heading_slug(match.group(1))
        count = seen.get(slug, 0)
        seen[slug] = count + 1
        anchors.add(slug if count == 0 else f'{slug}-{count}')
    return anchors


def local_link_targets(text: str) -> list[str]:
    targets = []
    for match in re.finditer(r'!?\[[^\]]*\]\(([^)\s]+)(?:\s+"[^"]*")?\)', text):
        target = match.group(1).strip('<>')
        if target and not target.startswith(('http://', 'https://', 'mailto:', 'ftp://')):
            targets.append(target)
    for match in re.finditer(r'<a\s[^>]*href="([^"]+)"', text, re.IGNORECASE):
        target = match.group(1)
        if target and not target.startswith(('http://', 'https://', 'mailto:', 'ftp://')):
            targets.append(target)
    return targets


def check_local_links(files: list[str]) -> None:
    markdown = {name: read_text(ROOT / name) for name in files if name.lower().endswith('.md')}
    anchors = {name: heading_anchors(text) for name, text in markdown.items() if text is not None}
    checked = 0
    for name, text in markdown.items():
        if text is None:
            continue
        for raw in local_link_targets(text):
            checked += 1
            target, _, fragment = raw.partition('#')
            fragment = urllib.parse.unquote(fragment)
            if not target:
                if fragment and fragment not in anchors[name]:
                    fail(f'links: {name} references missing anchor: #{fragment}')
                continue
            path = urllib.parse.unquote(target.split('?', 1)[0])
            resolved = ((ROOT / name).parent / path).resolve()
            try:
                relative = resolved.relative_to(ROOT.resolve()).as_posix()
            except ValueError:
                fail(f'links: {name} points outside the repository: {raw}')
                continue
            if not resolved.exists():
                fail(f'links: {name} references missing path: {raw}')
            elif fragment and relative in anchors and fragment not in anchors[relative]:
                fail(f'links: {name} references missing anchor: {raw}')
    note(f'links: {checked} local Markdown/HTML links across {len(markdown)} files')


def check_markers(files: list[str]) -> None:
    for name in files:
        text = read_text(ROOT / name)
        if text is None:
            continue
        for number, line in enumerate(text.splitlines(), 1):
            if line.startswith('<<<<<<< ') or line.startswith('>>>>>>> '):
                fail(f'conflict marker: {name}:{number}')
                break


def check_secrets_and_sizes(files: list[str]) -> None:
    for name in files:
        for pattern in SECRET_PATTERNS:
            if pattern.search(name):
                fail(f'secrets: tracked private key material: {name}')
        path = ROOT / name
        try:
            size = path.stat().st_size
        except OSError:
            continue
        if size > MAX_TRACKED_BYTES:
            fail(f'size: {name} is {size / 1048576:.1f} MiB (limit {MAX_TRACKED_BYTES // 1048576} MiB)')


def check_executable_bits(files: list[str]) -> None:
    modes = index_modes()
    checked = 0
    for name in files:
        if not name.startswith(('scripts/', 'port/scripts/', 'tools/')):
            continue
        text = read_text(ROOT / name)
        if text is None or not text.startswith('#!'):
            continue
        shebang = text.splitlines()[0]
        if not re.search(r'\b(sh|ash|bash)\b', shebang):
            continue
        checked += 1
        if modes:
            executable = modes.get(name) == '100755'
        else:
            executable = (ROOT / name).stat().st_mode & 0o111 != 0
        if not executable:
            fail(f'executable bit missing in git index: {name}')
    note(f'executable bits: {checked} scripts')


def main() -> int:
    files = tracked_files()
    if not files:
        fail('no tracked files found')
        return 1
    check_python(files)
    check_shell(files)
    check_yaml(files)
    check_json(files)
    check_version(files)
    check_local_links(files)
    check_markers(files)
    check_secrets_and_sizes(files)
    check_executable_bits(files)

    for line in notes:
        print(f'  {line}')
    if errors:
        print(f'\n{len(errors)} problem(s) found:')
        for line in errors:
            print(f'  - {line}')
        return 1
    print(f'\nRepository checks passed ({len(files)} tracked files).')
    return 0


if __name__ == '__main__':
    sys.exit(main())
