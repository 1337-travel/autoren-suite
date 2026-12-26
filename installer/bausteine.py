#!/usr/bin/env python3
"""Stückliste (CycloneDX) der ausgelieferten Bausteine schreiben und bekannte Sicherheitslücken prüfen.
Zählt nur, was wirklich ins jeweilige Paket kommt. Bricht ab, wenn eine neue Lücke dabei ist."""
import json, subprocess, sys, os
R = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = R + '/app/src-tauri'
# Bewusst hingenommen, mit Grund:
# Only allow reviewed advisories while the dependency has its original single consumer.
import tomllib
packages = tomllib.loads(open(os.path.join(T, 'Cargo.lock'), encoding='utf8').read())['package']
def exception(name, version, advisory):
    rules = {
        ('quick-xml','0.38.4'): ('citationberg', {'RUSTSEC-2026-0194','RUSTSEC-2026-0195'},
            'citationberg liest nur die mitgelieferten Zitierstile'),
        ('zip','8.6.0'): ('harper-core', {
            'RUSTSEC-2026-0367','RUSTSEC-2026-0368','RUSTSEC-2026-0369','RUSTSEC-2026-0429',
            'RUSTSEC-2026-0545','RUSTSEC-2026-0546','RUSTSEC-2026-0547','RUSTSEC-2026-0548'},
            'harper-core liest nur die eigenen mitgelieferten Regeln')
    }
    if (name,version) not in rules: return None
    consumer, known, reason = rules[(name,version)]
    parents = {pkg['name'] for pkg in packages for dep in pkg.get('dependencies', [])
               if dep.split()[:2] in ([name], [name,version])}
    return reason if parents == {consumer} and advisory in known else None
def run(*a, cwd=T):
    result = subprocess.run(a, cwd=cwd, capture_output=True, text=True)
    if not result.stdout.strip(): raise RuntimeError(result.stderr or str(a))
    return result.stdout
tree = run('cargo', 'tree', '--locked', '--target', os.environ.get('SUITE_TARGET', 'x86_64-pc-windows-gnu'), '-e', 'normal', '--prefix', 'none', '--format', '{p}|{l}')
used = {}
for z in tree.splitlines():
    p, l = z.replace(' (*)', '').split('|')
    n, v = p.split()[:2]
    if not n.startswith(('suite-', 'autoren-suite')):
        used[(n, v[1:])] = l
npm = json.load(open(R + '/app/package-lock.json'))['packages']
ver = json.load(open(T + '/tauri.conf.json'))['version']
comp = [{'type': 'library', 'name': n, 'version': v, 'purl': f'pkg:cargo/{n}@{v}', 'licenses': [{'expression': l}] if l else []} for (n, v), l in sorted(used.items())]
for k, x in sorted(npm.items()):
    if k and not x.get('dev') and not x.get('devOptional') and x.get('version'):
        n = k.split('node_modules/')[-1]
        if not x.get('license') and (n,x['version']) in [('fuzzy','0.1.3'),('khroma','2.1.0')]:
            x['license']='MIT'
        comp.append({'type': 'library', 'name': n, 'version': x['version'], 'purl': f"pkg:npm/{n.replace('@', '%40')}@{x['version']}", 'licenses': [{'expression': x['license']}] if isinstance(x.get('license'), str) else []})
os.makedirs(R + '/dist', exist_ok=True)
json.dump({'bomFormat': 'CycloneDX', 'specVersion': '1.5', 'version': 1, 'metadata': {'component': {'type': 'application', 'name': 'Autoren-Suite', 'version': ver}}, 'components': comp}, open(R + '/installer/Lizenzen/Stueckliste.cdx.json', 'w'), indent=1, ensure_ascii=False)
print(len(comp), 'Bausteine in der Stückliste')
if '--inventory-only' in sys.argv:
    sys.exit(0)
a = json.loads(run('cargo', 'audit', '--json') or '{}')
bad = 0
for v in a.get('vulnerabilities', {}).get('list', []):
    p, i = v['package'], v['advisory']['id']
    if (p['name'], p['version']) not in used:
        continue
    why = exception(p['name'], p['version'], i)
    print('hingenommen' if why else 'LÜCKE', p['name'], p['version'], i, why or v['advisory']['title'])
    bad += not why
old = sorted({f"{w['package']['name']} {w['package']['version']} ({k})" for k, l in a.get('warnings', {}).items() for w in l if (w['package']['name'], w['package']['version']) in used})
print('Hinweise:', ', '.join(old) or 'keine')
n = json.loads(run('npm', 'audit', '--json', '--omit=dev', cwd=R + '/app') or '{}').get('metadata', {}).get('vulnerabilities', {})
print('npm:', n)
bad += n.get('high', 0) + n.get('critical', 0) + n.get('moderate', 0)
sys.exit(1 if bad else 0)
