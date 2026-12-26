"""assets/room.bin: a room with speakers around you, for 72 directions of your head.
Ears: MIT KEMAR (Gardner & Martin, MIT Media Lab), from libmysofa. 72 x [L,R in] x [l,r ear] x 2048 taps, i16."""
import h5py,numpy as np
from scipy.signal import resample_poly,butter,sosfilt,fftconvolve
FS=48000; N=2048; Y=72
f=h5py.File('/usr/share/libmysofa/default.sofa'); ir=f['Data.IR'][:]; pos=f['SourcePosition'][:]; fs=float(f['Data.SamplingRate'][0])
dl=f['Data.Delay'][:] if 'Data.Delay' in f else np.zeros((1,2))
print('ears',ir.shape,fs,'delay',dl.shape,dl.max())
H=resample_poly(ir,480,441,axis=2)[:,:,:256] if fs==44100 else ir[:,:,:256]
H=H*np.concatenate([np.ones(H.shape[2]-32),np.linspace(1,0,32)])
az,el=np.radians(pos[:,0]),np.radians(pos[:,1]); V=np.stack([np.cos(el)*np.cos(az),np.cos(el)*np.sin(az),np.sin(el)],1)
# take out what is the same from everywhere (the dummy's ear canal), or it all sounds coloured
F=np.fft.rfft(H,4096,axis=2); fr=np.fft.rfftfreq(4096,1/FS); w=np.cos(el)+.02
P=(w[:,None,None]*abs(F)**2).sum((0,1))/w.sum()/2
S=np.array([P[(fr>=q/2**(1/6))&(fr<=q*2**(1/6))].mean() if q>20 else P[1] for q in fr])
g=-10*np.log10(S); ref=g[(fr>300)&(fr<1500)].mean(); g=np.clip(g-ref,-12,12)
g=np.interp(fr,[0,80,130,14000,17000,24000],[0,0,1,1,0,0])*g
c=np.fft.irfft(g*np.log(10)/20); c[1:2048]*=2; c[2049:]=0
eq=np.fft.irfft(np.exp(np.fft.rfft(c)))[:384]
H=fftconvolve(H,eq[None,None,:],axes=2)*10**(ref/20)
def ear(v):
    v=np.asarray(v,float); return H[np.argmax(V@(v/np.linalg.norm(v)))]
def at(a,e=0,d=2.0):
    a,e=np.radians(a),np.radians(e); return d*np.array([np.cos(e)*np.cos(a),np.cos(e)*np.sin(a),np.sin(e)])
# images of a speaker in the walls: x ahead, y left, z up; you sit a little off the middle
R=np.array([6.4,5.2,2.9]); ME=np.array([2.7,2.45,1.2])
def images(p):
    p=ME+p; o=[]
    for nx in range(-2,3):
        for ny in range(-2,3):
            for nz in range(-1,2):
                n=np.array([nx,ny,nz]); b=abs(n).sum()
                if b>3: continue
                q=np.where(n%2==0,n*R+p,(n+1)*R-p); o.append((q-ME,b))
    return o
sos=butter(2,130,'high',fs=FS,output='sos'); sol=butter(2,130,'low',fs=FS,output='sos')
def lr4(x,s): return sosfilt(s,sosfilt(s,x))
dull=[np.array([1.])]
for b in range(3):
    k=np.zeros(64); k[0]=.45; k=k[0]*(.55**np.arange(64)); dull.append(np.convolve(dull[-1],k)[:96])
lead=int(np.median([np.argmax(abs(h[0])) for h in H[abs(el)<.1]])); print('lead',lead)
# as loud as the plain song: pink noise, half shared by both sides, bass left out of the count
q=np.fft.rfftfreq(4096,1/FS); pw=np.where((q>200)&(q<12000),1/np.maximum(q,1),0)
def loud(M):
    A=np.fft.rfft(M,4096,axis=2); return np.array([(pw*(abs(A[0,e])**2+abs(A[1,e])**2+2*.5*(A[0,e]*A[1,e].conj()).real)).sum() for e in(0,1)]).mean()/pw.sum()
def room(side,back,top,wall,mid):
    """side: angle of the speakers; back, top: how loud the sound behind and above is; wall: how much a wall
    gives back; mid: how much of what both sides share gets a speaker of its own in front."""
    mix=[] # (direction, delay s, gain, bounces, from L, from R)
    for v,b in images(at(0)):
        d=np.linalg.norm(v); mix.append((v,(d-2)/343,mid*2/d*wall**b,b,.5,.5))
    for s,(l,r) in((1,(1,-mid/2)),(-1,(-mid/2,1))):
        for v,b in images(at(side*s)):
            d=np.linalg.norm(v); mix.append((v,(d-2)/343,2/d*wall**b,b,l,r))
        a,b=(1,-.65) if s>0 else (-.65,1)
        mix.append((at(125*s,5),.013,back,1,a,b)); mix.append((at(60*s,55),.021,top,1,a,b))
    T=np.zeros((Y,2,2,N))
    for y in range(Y):
        t=np.radians(y*360/Y); rot=np.array([[np.cos(t),np.sin(t),0],[-np.sin(t),np.cos(t),0],[0,0,1]]) # head turned left by t
        for v,d,g,b,l,r in mix:
            n=int(round(d*FS)); 
            if n<0 or n>N-700: continue
            h=np.array([np.convolve(e,dull[b]) for e in ear(rot@v)])*g; m=min(h.shape[1],N-n)
            for i,q in((0,l),(1,r)): T[y,i,:,n:n+m]+=q*h[:,:m]
        T[y]=lr4(T[y],sos)
    imp=np.zeros(N); imp[lead]=1; low=lr4(imp,sol)
    k=1/np.sqrt(loud(T[0])); T*=k
    T[:,0,0]+=low; T[:,1,1]+=low
    # last, the whole room's own colour, evened out the same way for every direction
    A=np.fft.rfft(T[0],8192,axis=2); q8=np.fft.rfftfreq(8192,1/FS)
    P=(abs(A[0])**2+abs(A[1])**2+2*.5*(A[0]*A[1].conj()).real).mean(0)
    S=np.array([P[(q8>=v/2**(1/4))&(q8<=v*2**(1/4))].mean() if v>30 else P[5] for v in q8]); g=np.clip(-10*np.log10(S),-9,9)
    g*=np.interp(q8,[0,1000,2000,14000,18000,24000],[1,1,.75,.75,0,0])
    c=np.fft.irfft(g*np.log(10)/20); c[1:4096]*=2; c[4097:]=0; eq=np.fft.irfft(np.exp(np.fft.rfft(c)))[:1024]
    T=fftconvolve(T,eq[None,None,None,:],axes=3)[...,:N]
    T/=np.sqrt(loud(T[0]))
    T[...,-256:]*=np.linspace(1,0,256)
    return T
SIZES=[room(30,.5,.34,.62,0),room(52,.95,.65,.74,.3),room(78,1.35,1.0,.82,.55)]
T=np.concatenate(SIZES)
s=abs(T).max(); print('biggest',round(s,2))
open('assets/room.bin','wb').write(np.float32(s/32767).tobytes()+np.round(T/s*32767).astype('<i2').tobytes())
# the long echo after the room's first 43 ms: soft noise, duller as it fades, different in each ear
rng=np.random.default_rng(3); n=16384; t=np.arange(n)/FS; E=np.zeros((2,2,n))
for i in range(2):
    for e in range(2):
        x=rng.normal(size=n)
        E[i,e]=(sosfilt(butter(1,[200,1800],'band',fs=FS,output='sos'),x)*10**(-3*t/.75)+.45*sosfilt(butter(1,[1800,7000],'band',fs=FS,output='sos'),x)*10**(-3*t/.4))*np.minimum(1,t/.01)
E[...,-1024:]*=np.linspace(1,0,1024); E/=np.sqrt(loud(E)*(1)) if False else np.sqrt((E**2).sum(2).mean())
s=abs(E).max(); open('assets/tail.bin','wb').write(np.float32(s/32767).tobytes()+np.round(E/s*32767).astype('<i2').tobytes())
db=lambda x:10*np.log10((x**2).sum())
q=np.fft.rfftfreq(4096,1/FS)
for z,T in enumerate(SIZES):
    A=abs(np.fft.rfft(T[0],4096,axis=2)); B=20*np.log10(np.sqrt((A**2).sum(0)))
    print('size',z,'left ear minus right: %.1f dB, head left 90: %.1f'%(db(T[0,0,0])-db(T[0,0,1]),db(T[18,0,0])-db(T[18,0,1])),'tone',{h:round(float(B[0][(q>h/1.2)&(q<h*1.2)].mean()),1) for h in(50,100,200,500,1000,2000,4000,8000)})
