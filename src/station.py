"""Asks radio-browser.info for stations, once, for Sin Zero. It gets the search words or the id of a station, and nothing about the user.
Arguments: name and version of the app, the server from last time or nothing, then "top", "find WORDS" or "count ID".
Out, a line each with tabs: "S server", "R id name url country tags codec bitrate works ssl_error" ..., "E" at the end, "X net" or "X server"."""
import sys,re,json,random,socket,ssl,signal,errno,http.client
from urllib.parse import urlencode
# whatever hangs, this ends
signal.alarm(25); socket.setdefaulttimeout(8)
app,old,what,q=(sys.argv[1:]+['']*4)[:4]
def say(*a): print('\t'.join(re.sub(r'[\x00-\x1f\x7f]+',' ',str('' if x is None else x)) for x in a))
class Away(Exception): pass
def ours(h): return re.fullmatch(r'[a-z0-9-]+\.api\.radio-browser\.info',h or '')
def servers():
    """As its documentation asks: all addresses behind one name, and then the name of each."""
    if ours(old): yield old
    try: ips=list({a[4][0] for a in socket.getaddrinfo('all.api.radio-browser.info',443,type=socket.SOCK_STREAM)})
    except OSError: raise Away()
    random.shuffle(ips); had={old}
    for i in ips[:4]:
        try: h=socket.gethostbyaddr(i)[0]
        except OSError: continue
        if ours(h) and h not in had: had.add(h); yield h
    if had=={old}: yield 'all.api.radio-browser.info'
def ask(c,path):
    c.request('GET',path,headers={'User-Agent':app,'Accept':'application/json'}); r=c.getresponse(); b=r.read(8<<20)
    if r.status!=200: raise OSError('status %d'%r.status)
    return json.loads(b)
def search(c,**k): return ask(c,'/json/stations/search?'+urlencode(dict(k,order='clickcount',reverse='true',hidebroken='true',limit=40)))
def get(c):
    if what=='count': ask(c,'/json/url/'+q); return []
    if what=='top': return search(c)
    # the name first, then what it plays and where it is from
    w=q.lower(); v=search(c,name=q)+search(c,tag=w)+(search(c,country=q) if len(q)>3 else [])
    seen=set(); v=[s for s in v if not (s.get('stationuuid') in seen or seen.add(s.get('stationuuid')))]
    begins=lambda s: (s.get('name') or '').strip().lower().startswith(w)
    return sorted(v,key=lambda s: (not begins(s),-(s.get('clickcount') or 0)))[:80]
wrong='server'
try:
    for h in servers():
        c=http.client.HTTPSConnection(h,timeout=8,context=ssl.create_default_context())
        try: v=get(c)
        except (OSError,http.client.HTTPException,ValueError) as x:
            wrong='net' if getattr(x,'errno',0) in (errno.ENETUNREACH,errno.EHOSTUNREACH,errno.ENETDOWN) or isinstance(x,socket.gaierror) else 'server'; continue
        finally: c.close()
        say('S',h)
        for s in v:
            if isinstance(s,dict): say('R',s.get('stationuuid'),s.get('name'),s.get('url_resolved') or s.get('url'),s.get('country'),s.get('tags'),s.get('codec'),s.get('bitrate'),s.get('lastcheckok'),s.get('ssl_error'))
        say('E'); break
    else: say('X',wrong)
except Away: say('X','net')
