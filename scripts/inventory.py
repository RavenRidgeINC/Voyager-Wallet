"""Check the Cargo source policy and produce a Linux Cargo CycloneDX inventory."""
import json
import re
import subprocess
import tomllib
from pathlib import Path

registry = 'registry+https://github.com/rust-lang/crates.io-index'
workspace = {'voyager-core', 'voyager-formats', 'voyager-drawing', 'voyager-live',
             'voyager-desktop', 'voyager-android-jni', 'voyager-web', 'voyager-review', 'voyager-seed'}
lock = tomllib.loads(Path('Cargo.lock').read_text())['package']
hashes = {}
for item in lock:
    name, version = item['name'], item['version']
    if name in workspace and 'source' not in item:
        continue
    if item.get('source') != registry or not re.fullmatch('[a-f0-9]{64}', item.get('checksum', '')):
        raise SystemExit(f'Unapproved source or missing archive checksum for {name}')
    hashes[(name, version)] = item['checksum']

data = json.loads(subprocess.check_output([
    'cargo', 'metadata', '--format-version', '1', '--frozen',
    '--filter-platform', 'x86_64-unknown-linux-gnu',
]))
refs = {}
components = []
for package in data['packages']:
    name, version = package['name'], package['version']
    # Check direct edges of every package, including target-specific edges.
    # No application or intermediate library may import the isolated generator.
    for dependency in package['dependencies']:
        if dependency['name'] == 'voyager-seed' or (dependency['name'] == 'bip39' and name != 'voyager-seed'):
            raise SystemExit(f'Unexpected recovery dependency in {name}')
    if name == 'voyager-core' and package['dependencies']:
        raise SystemExit('Core must stay independent of the UI and third-party packages')
    ref = f'{name}@{version}'
    refs[package['id']] = ref
    component = {'bom-ref': ref, 'name': name, 'version': version,
                 'type': 'application' if name == 'voyager-desktop' else 'library'}
    if package['source'] == registry:
        component['purl'] = 'pkg:cargo/' + ref.replace('+', '%2B')
        component['hashes'] = [{'alg': 'SHA-256', 'content': hashes[(name, version)]}]
    elif package['id'] not in data['workspace_members'] or name not in workspace:
        raise SystemExit(f'Unexpected local dependency {name}')
    components.append(component)

edges = [{'ref': refs[n['id']], 'dependsOn': sorted(refs[d] for d in n['dependencies'])}
         for n in data['resolve']['nodes']]
output = Path('target/voyager-linux.cdx.json')
output.parent.mkdir(exist_ok=True)
output.write_text(json.dumps({
    'bomFormat': 'CycloneDX', 'specVersion': '1.5', 'version': 1,
    'components': sorted(components, key=lambda c: c['bom-ref']),
    'dependencies': sorted(edges, key=lambda edge: edge['ref']),
}, indent=2) + '\n')
print(f'{len(components)} packages in the resolved Linux Cargo graph. Inventory at {output}')
