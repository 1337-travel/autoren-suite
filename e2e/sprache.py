"""Listet Oberflächentexte ohne englische Fassung."""
import re,glob,os,sys
os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)),'../app'))
en=open('src/en.ts').read()
keys={(m.group(1) or m.group(2)).replace("\\'","'").replace('\\"','"') for m in re.finditer(r"""(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)")\s*:\s*['"]""",en)}|set(re.findall(r'^\s*([\wäöüÄÖÜß]+)\s*:',en,re.M))
miss={m.group(1) for f in glob.glob('src/**/*.ts*',recursive=True) if not f.endswith('en.ts') for m in re.finditer(r"""\bt\(\s*'((?:[^'\\]|\\.)*)'""",open(f).read())}-keys
for k in sorted(miss): print(k)
sys.exit(bool(miss))
