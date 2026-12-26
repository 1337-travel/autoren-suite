import urllib.request,urllib.parse,os,sys
from concurrent.futures import ThreadPoolExecutor
C='ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9'
def h(p):
    z='ttf/'+p
    if os.path.exists(z): return 1
    for i in range(3):
        try:
            d=urllib.request.urlopen(f'https://raw.githubusercontent.com/google/fonts/{C}/{urllib.parse.quote(p)}',timeout=40).read(); os.makedirs(os.path.dirname(z),exist_ok=True); open(z,'wb').write(d); return 1
        except Exception as e: x=e
    print(p,str(x)[:80]); return 0
P=[x[10:] for x in open('ps').read().split('\n') if x]
with ThreadPoolExecutor(24) as e: print(sum(e.map(h,P)),'von',len(P))
