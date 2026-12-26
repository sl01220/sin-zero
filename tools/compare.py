"""Compares the app's pictures with the design. python3 tools/compare.py FOLDER_FROM_--shots"""
import numpy as np,glob,os,sys
from PIL import Image
S=sys.argv[1]; A=os.path.dirname(os.path.abspath(__file__))+'/../art/screens/'
q=lambda a:((a>>3)<<3).astype(int)
for f in sorted(glob.glob(S+'/*.ppm')):
    n=os.path.basename(f)[:-4]; g=A+n+'.png'
    if n.startswith('x-') or not os.path.exists(g): continue
    a,b=np.asarray(Image.open(f)),np.asarray(Image.open(g).convert('RGB')); d=np.abs(q(a)-q(b)).max(2)>8
    if n[:4] in('ring','disc','line') or n=='endless-ring': d&=~((b.max(2)>0)&(a.max(2)==0))  # the spectrum is only in the design picture
    y,x=np.nonzero(d); print(f'{n:16} {d.sum():5}', '' if not len(y) else f'x {x.min()}-{x.max()} y {y.min()}-{y.max()}')
