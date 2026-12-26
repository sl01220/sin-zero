"""Bakes the screen fonts from art/fonts -> assets/fonts.bin. Run: python3 tools/fonts.py
Six fonts: cap u8, mono u8, count u16, then per glyph cp u32, advance u8, w u8, h u8, x i8, y i8 (from the top of the capitals), rows.
Then GNU Unifont for letters the others lack: count u32, sorted cp u32 | wide << 31, where the rows of each start u32, then 16 or 32 bytes each."""
import sys,struct,unicodedata,os
os.chdir(os.path.dirname(os.path.abspath(__file__))+'/..'); sys.path.insert(0,'art')
import numpy as np, kit
def where(u):
    q,o=0,b''
    for _,h in u: o+=struct.pack('<I',q); q+=len(h)//2
    return o
def rows(g): return np.packbits(g,axis=1).tobytes()
o=b''
for f in (kit.T14,kit.T16,kit.J10,kit.J15,kit.J20,kit.J25):
    psf=isinstance(f,kit.Psf); cs=sorted(f.g) if psf else [chr(c) for c in sorted(f.map) if c>=32]; q=b''; n=0
    for c in cs:
        if len(c)!=1: continue
        if psf: g,top,adv=f.g[c],f.top,f.w
        else: g,top=np.array(f._im(c)),f.top; adv=round(f.f.getlength(c,mode='1'))
        ys,xs=np.nonzero(g)
        if len(ys): x0,y0=int(xs.min()),int(ys.min()); g=g[y0:ys.max()+1,x0:xs.max()+1]
        else: x0=y0=0; top=0; g=np.zeros((0,0),bool)
        q+=struct.pack('<IBBBbb',ord(c),adv,g.shape[1],g.shape[0],x0,y0-top)+(rows(g) if g.size else b''); n+=1
    o+=struct.pack('<BBH',f.cap,f.w if psf else 0,n)+q; print(f.name,n,'glyphs, capitals',f.cap,'px')
kit.fallback('a'); u=[(c,h) for c,h in sorted(kit._uni.items()) if c>=0x80 and unicodedata.category(chr(c))[0] in 'LN' and len(h) in (32,64)]
o+=struct.pack('<I',len(u))+b''.join(struct.pack('<I',c|(len(h)==64)<<31) for c,h in u)+where(u)+b''.join(bytes.fromhex(h) for _,h in u)
open('assets/fonts.bin','wb').write(o); print(len(u),'more letters,',len(o)//1024,'KB')
