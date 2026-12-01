#!/usr/bin/env python3
"""Generate and compile every desktop starter without launching or installing apps."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import re
import tomllib

ROOT = Path(__file__).resolve().parents[1]
TEMPLATES = ('minimal', 'navigation', 'mail', 'settings', 'agent')


def check(runner=None, git_source=False):
    target = Path(os.environ.get('CARGO_TARGET_DIR', ROOT / 'target')).resolve()
    runner = Path(runner) if runner else target / 'debug' / ('cargo-volt.exe' if os.name == 'nt' else 'cargo-volt')
    env = dict(os.environ, CARGO_TARGET_DIR=str(target))
    with tempfile.TemporaryDirectory(prefix='volt-starters-') as directory:
        fixture = Path(directory)
        manifest = ['[package]', 'name = "volt-starter-check"', 'version = "0.0.0"',
                    'edition = "2021"', '[workspace]', '[dependencies]']
        if not git_source:
            manifest.append('volt-ui-kit = {path = ' + json.dumps(str(ROOT)) + ', features = ["native-gpu", "native-desktop"]}')
        git_dependency = None
        for kind in TEMPLATES:
            for desktop in (False, True):
                name = kind + ('-desktop' if desktop else '-app')
                project = fixture / name
                command = [str(runner), 'new', str(project)]
                if not git_source:
                    command += ['--kit-path', str(ROOT)]
                command += ['--template', kind]
                if desktop:
                    command.append('--desktop')
                subprocess.run(command, check=True, env=env)
                if git_source:
                    dependency = tomllib.loads((project / 'Cargo.toml').read_text())['dependencies']['volt-ui-kit']
                    source_pin = (dependency.get('git'), dependency.get('rev'))
                    if ('path' in dependency or source_pin[0] != 'https://github.com/danieldear/volt-ui-kit.git'
                            or not re.fullmatch(r'[0-9a-f]{40}', source_pin[1] or '')):
                        raise ValueError(f'{name}: expected a pinned remote dependency, not a checkout')
                    if git_dependency is None:
                        git_dependency = source_pin
                        manifest.append('volt-ui-kit = {git = ' + json.dumps(source_pin[0]) + ', rev = ' + json.dumps(source_pin[1]) + ', features = ["native-gpu", "native-desktop"]}')
                    elif git_dependency != source_pin:
                        raise ValueError('desktop starters disagree on their toolkit revision')
                app_id = 'dev.volt.' + name.replace('-', '_')
                source = (project / 'src/main.rs').read_text(encoding='utf-8')
                launcher = (project / f'packaging/linux/{app_id}.desktop').read_text(encoding='utf-8')
                if f'.app_id("{app_id}")' not in source or f'StartupWMClass={app_id}\n' not in launcher:
                    raise ValueError(f'{name}: app identity does not match the launcher')
                if f'Exec={name}\n' not in launcher or 'Terminal=false\n' not in launcher:
                    raise ValueError(f'{name}: invalid application launcher')
                icon = project / f'packaging/linux/{app_id}.svg'
                if f'Icon={app_id}\n' not in launcher or '<svg' not in icon.read_text(encoding='utf-8'):
                    raise ValueError(f'{name}: missing matching application icon')
                manifest += ['[[bin]]', 'name = ' + json.dumps(name), 'path = ' + json.dumps(str(project / 'src/main.rs'))]
        (fixture / 'Cargo.toml').write_text('\n'.join(manifest) + '\n', encoding='utf-8')
        if git_source:
            subprocess.run(['cargo', 'generate-lockfile', '--manifest-path', str(fixture / 'Cargo.toml')], check=True, env=env)
        else:
            shutil.copyfile(ROOT / 'Cargo.lock', fixture / 'Cargo.lock')
            subprocess.run(['cargo', 'update', '--offline', '--workspace', '--manifest-path', str(fixture / 'Cargo.toml')], check=True, env=env, stdout=subprocess.DEVNULL)
        command = ['cargo', 'check', '--locked', '--all-targets', '--manifest-path', str(fixture / 'Cargo.toml')]
        if not git_source:
            command.append('--offline')
        subprocess.run(command, check=True, env=env)
    print('Checked all 10 desktop starters and matching Linux launchers; no windows opened or launchers installed.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runner', type=Path)
    parser.add_argument('--git', action='store_true', help='fetch and check the default pinned Git dependency outside the checkout')
    args = parser.parse_args()
    check(args.runner, args.git)
