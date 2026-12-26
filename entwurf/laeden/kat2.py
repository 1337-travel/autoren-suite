import json,io,sys,csv,collections,math,re
from multiprocessing import Pool
from fontTools.ttLib import TTFont
from fontTools import subset
from fontTools.varLib import instancer
from fontTools.pens.areaPen import AreaPen
import logging; logging.disable(50)
K=json.load(open('k1.json'))
DE='äöüÄÖÜß„“‚‘’»«›‹–—…€'
SATZ='Der Regen hörte auf, „ẞß“'
def eins(k):
    try:
        f=TTFont('ttf/'+k['dir']+'/'+k['reg'],lazy=False); cm=f.getBestCmap(); o=f['OS/2']
        r={'de':[c for c in DE if ord(c) not in cm],'gross':0x1E9E in cm,'fs':o.fsType,'xh':0,'feat':[],'upm':f['head'].unitsPerEm}
        gs=f.getGlyphSet(); 
        def hoehe(c):
            from fontTools.pens.boundsPen import BoundsPen
            b=BoundsPen(gs); gs[cm[ord(c)]].draw(b); return b.bounds[3] if b.bounds else 0
        try: r['xh']=round(hoehe('x')/f['head'].unitsPerEm,3); r['H']=round(hoehe('H')/f['head'].unitsPerEm,3); r['n']=round(sum(gs[cm[ord(c)]].width for c in 'etaoinshrdlu')/12/f['head'].unitsPerEm,3)
        except Exception: pass
        # alte Ziffern als Grundform: die 3 hängt unter die Linie
        try:
            from fontTools.pens.boundsPen import BoundsPen
            b=BoundsPen(gs); gs[cm[ord('3')]].draw(b); r['mz']=b.bounds[1]< -0.08*f['head'].unitsPerEm
        except Exception: r['mz']=False
        if 'GSUB' in f and f['GSUB'].table.FeatureList: r['feat']=sorted({x.FeatureTag for x in f['GSUB'].table.FeatureList.FeatureRecord}&{'smcp','onum','liga','c2sc','swsh','ss01','dlig','locl'})
        r['v']='fvar' in f; r['size']=__import__('os').path.getsize('ttf/'+k['dir']+'/'+k['reg'])
        if r['v']: f=instancer.instantiateVariableFont(f,{a.axisTag:(400 if a.axisTag=='wght' and a.minValue<=400<=a.maxValue else a.defaultValue) for a in f['fvar'].axes})
        op=subset.Options(); op.flavor='woff2'; op.hinting=False; op.layout_features=['kern','liga','calt','ccmp','locl','mark']; op.name_IDs=[]; op.notdef_outline=False; op.glyph_names=False; op.drop_tables+=['STAT','DSIG','gasp','meta','MATH','fpgm','prep','cvt ']; op.desubroutinize=True
        s=subset.Subsetter(op); s.populate(text=k['name']+SATZ); s.subset(f); f.flavor='woff2'
        b=io.BytesIO(); f.save(b); return k['dir'],r,b.getvalue()
    except Exception as e: return k['dir'],{'x':repr(e)[:120]},b''
if __name__=='__main__':
    P={};R={}
    with Pool(4) as p:
        for d,r,b in p.imap_unordered(eins,K,chunksize=8): R[d]=r; P[d]=b
    import pickle; pickle.dump((R,P),open('k2.pkl','wb'))
    print(len(R),sum(map(len,P.values()))/1e6,'MB',[ (d,r['x']) for d,r in R.items() if 'x' in r][:6], sum('x' in r for r in R.values()))
    L=sorted(P,key=lambda d:-len(P[d])); print([(d,len(P[d])) for d in L[:12]], sorted(map(len,P.values()))[len(P)//2])
    print('Deutsch vollständig',sum(not r.get('de',1) for r in R.values()),'fsType≠0',collections.Counter(r.get('fs') for r in R.values()))
