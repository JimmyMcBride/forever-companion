"""Regenerate after npm ci, using locked Rust metadata for both delivery targets."""
from collections import defaultdict
from pathlib import Path
import json
import subprocess

root = Path(__file__).resolve().parent.parent
texts = defaultdict(set)
inventory = {}
supplements = {name: entry for entry in json.loads((root/'packaging/supplemental-notices.json').read_text())
               for name in entry['packages']}
def record(name, license_id, folder, url):
    found = False
    for f in sorted(folder.iterdir()):
        if f.is_file() and f.name.upper().startswith(('LICENSE','LICENCE','COPYING','UNLICENSE','NOTICE')):
            text = f.read_text(encoding='utf-8',errors='replace').strip()
            if text:
                texts[text].add(name)
                found = True
    if not found and name in supplements:
        entry = supplements[name]
        texts[entry['text']].add(name)
        url += " | " + entry['source']
        found = True
    inventory[name] = f"{name} | {license_id or 'see upstream'} | {url}" + ('' if found else ' | review upstream notice')

for target in ['x86_64-unknown-linux-gnu','x86_64-pc-windows-msvc']:
    result = subprocess.check_output(['cargo','metadata','--locked','--format-version','1','--filter-platform',target],cwd=root/'src-tauri')
    for pkg in json.loads(result)['packages']:
        if pkg['source']:
            name, ver = pkg['name'],pkg['version']
            record(f"cargo {name} {ver}",pkg['license'],Path(pkg['manifest_path']).parent,f"https://crates.io/crates/{name}/{ver}")
for key, pkg in json.loads((root/'package-lock.json').read_text())['packages'].items():
    if key and not pkg.get('dev'):
        name, ver = key.split('node_modules/')[-1], pkg['version']
        record(f"npm {name} {ver}",pkg.get('license'),root/key,f"https://www.npmjs.com/package/{name}/v/{ver}")

with (root/'THIRD_PARTY_NOTICES.txt').open('w',encoding='utf-8',newline='\n') as out:
    print("Forever Companion | Third-party components\n",file=out)
    print("Locked Linux and Windows Cargo dependencies (including build tools) and production npm packages.\nComponents retain their own terms. Platform runtimes and repackaged shared libraries require separate review.\n",file=out)
    print(*sorted(inventory.values()),sep='\n',file=out)
    for body,names in sorted(texts.items(),key=lambda entry: (sorted(entry[1]),entry[0])):
        print("\n---\n",', '.join(sorted(names)),body,sep='\n',file=out)

if any('review upstream notice' in row for row in inventory.values()):
    raise SystemExit('Resolve missing license notices before bundling.')
