"""YouTube for Sin Zero: searches, and says where the sound of a song is. Nothing is saved. Stays ready while its page is open.
In, a line each: "S words" search, "G id" play, "W id" only look a song up, so that it starts at once.
Out: "I" ready, "T text" what it does now, "R id title channel seconds" (tabs) ..., "E" end of list, "F id link title channel",
"D id link path" (both empty: nothing more comes), "P percent", "X what went wrong", "N" for the log."""
import sys,os,re,time,threading,zipfile,shutil,subprocess,urllib.request,http.client,hashlib,io,glob
H=os.path.expanduser; CACHE=H('~/.cache/sin-zero'); DLP=CACHE+'/yt-dlp'; os.makedirs(DLP,exist_ok=True)
out=threading.Lock()
def say(*a):
    with out: print('\t'.join(str(x).replace('\t',' ').replace('\n',' ') for x in a),flush=True)
def have(): return sorted((d for d in os.listdir(DLP) if re.fullmatch(r'[\d.]+',d)),key=lambda v:[int(x) for x in v.split('.')],reverse=True)
def renew():
    """The newest yt-dlp from its own GitHub, each time: YouTube changes often. Unpacked, as the one-file version is slow to start."""
    c=http.client.HTTPSConnection('github.com',timeout=6); c.request('HEAD','/yt-dlp/yt-dlp/releases/latest'); to=c.getresponse().getheader('Location') or ''; c.close()
    m=re.fullmatch(r'https://github\.com/yt-dlp/yt-dlp/releases/tag/(\d{4}(?:\.\d+){2,3})',to)
    if not m: raise OSError('no version found')
    v=m[1]
    if v in have(): return
    say('T','Getting yt-dlp %s...'%v)
    def get(n):
        with urllib.request.urlopen('https://github.com/yt-dlp/yt-dlp/releases/download/%s/%s'%(v,n),timeout=20) as r: return r.read()
    sums=dict(l.split()[::-1] for l in get('SHA2-256SUMS').decode().splitlines() if len(l.split())==2); b=get('yt-dlp')
    if hashlib.sha256(b).hexdigest()!=sums.get('yt-dlp'): raise OSError('yt-dlp %s arrived damaged'%v)
    new='%s/new-%d'%(DLP,os.getpid()); shutil.rmtree(new,ignore_errors=True); zipfile.ZipFile(io.BytesIO(b)).extractall(new); os.rename(new,DLP+'/'+v)
    # the one before stays, in case the new one doesn't start
    for o in have()[2:]: shutil.rmtree(DLP+'/'+o,ignore_errors=True)
    for o in glob.glob(DLP+'/new-*'): shutil.rmtree(o,ignore_errors=True)
# extras of yt-dlp that are not needed here: without them it starts much sooner
for k in ('Cryptodome','Crypto','requests','urllib3','curl_cffi','websockets','brotli','brotlicffi','mutagen','secretstorage','xattr'): sys.modules[k]=None
late=''
try: renew()
except Exception as x: late=str(x); say('N','yt-dlp is not renewed: %s'%late[:200])
yt_dlp=None
for v in have():
    sys.path.insert(0,DLP+'/'+v)
    try: import yt_dlp; say('N','yt-dlp '+v); break
    except Exception as x:
        say('N','yt-dlp %s does not start: %s'%(v,str(x)[:200])); sys.path.pop(0)
        for k in [k for k in sys.modules if k.startswith('yt_dlp')]: del sys.modules[k]
if yt_dlp is None:
    say('X','No network: yt-dlp is needed first' if late and not have() else 'yt-dlp does not start'); sys.exit(1)
class Quiet:
    def debug(self,m): pass
    info=warning=error=debug
# without a JavaScript tool yt-dlp takes a way that needs none: the other one takes minutes and 250 MB here.
# The lists of other formats are not needed: one request less
BASE=dict(quiet=True,no_warnings=True,noplaylist=True,noprogress=True,logger=Quiet(),js_runtimes={},socket_timeout=15,retries=2,extractor_args={'youtube':{'skip':['hls','dash','translated_subs']}})
GET=dict(BASE,format='ba[ext=m4a]/ba')
find=yt_dlp.YoutubeDL(dict(BASE,extract_flat=True))
had={}; locks={}; guard=threading.Lock()
def lock(k):
    with guard: return locks.setdefault(k,threading.Lock())
def final(x): return any(w in str(x).lower() for w in ('sign in','not a bot','private','unavailable','removed','members'))
def twice(f):
    # a fresh start once, but never against a refusal
    try: return f()
    except Exception as x:
        if final(x): raise
        say('N','again after: %s'%str(x)[:200]); time.sleep(1); return f()
def look(i):
    """Where the sound is and what it is called. Asked once, good for an hour."""
    with lock('look '+i):
        if i not in had or time.time()-had[i][0]>3600:
            had[i]=(time.time(),twice(lambda: yt_dlp.YoutubeDL(dict(GET)).extract_info('https://www.youtube.com/watch?v='+i,download=False)))
        return had[i][1]
def names(r): return r.get('track') or r.get('title') or r['id'], r.get('artist') or r.get('channel') or ''
def due(r):
    # YouTube refuses a new link for its first seconds, and says until when
    w=(r.get('available_at') or 0)-time.time()
    if w>0: time.sleep(min(w,20)+.3)
given=set()
def fresh(i):
    # asked for again: with a new link, the one from before may be refused
    if i in given: had.pop(i,None)
    given.add(i); return look(i)
def play(i): r=fresh(i); due(r); say('F',i,r['url'],*names(r)); say('D',i,'','')
def search(q):
    for r in twice(lambda: find.extract_info('ytsearch15:'+q,download=False))['entries']:
        if r and r.get('duration'): say('R',r['id'],r.get('title') or '',r.get('channel') or '',int(r['duration']))
    say('E')
DO={'S':search,'G':lambda i: play(i),'W':look}
shy=[0]
def do(c,q):
    # YouTube asked for a sign-in: nothing is looked up ahead for a while, only what somebody asks for
    if c=='W' and time.time()<shy[0]: return
    try:
        if c in DO: DO[c](q)
    except Exception as x:
        bot='not a bot' in str(x)
        if bot: shy[0]=time.time()+900
        if c=='W': say('N','%s: %s'%(q,str(x)[:200])); return
        if bot: say('N',str(x)[:300]); say('X','YouTube refuses for now. Try later'); return
        say('N',str(x)[:300]); say('X',str(x).replace('ERROR: ','').split('. ')[0][:120] or type(x).__name__)
def run():
    say('I')
    for l in sys.stdin:
        c,_,q=l.strip().partition(' '); threading.Thread(target=do,args=(c,q),daemon=True).start()
