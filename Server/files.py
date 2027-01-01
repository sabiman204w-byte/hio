#!/usr/bin/python3
"""Luma-Dateidienst. Genau ein Auftrag pro SSH-Sitzung, kein Netzwerklistener."""
import errno, fcntl, hashlib, json, os, pwd, re, secrets, shutil, stat, sys, tempfile, time
from pathlib import Path
from contextlib import contextmanager

DATA = Path('/srv/luma')
ROOT = DATA/'Projekte'
TRASH = DATA/'Papierkorb'
WORK = DATA/'Transfer'
# Optional, deployment-specific read-only sources. Keep both empty until
# the administrator explicitly selects the directories to expose.
LIVE_SOURCES = {}
SOURCE = None
inp, out = sys.stdin.buffer, sys.stdout.buffer
LIMIT = 2 * 1024**3

def reply(**fields):
    out.write(json.dumps(fields, ensure_ascii=True, separators=(',', ':')).encode()+b'\n')
    out.flush()

def read():
    line = inp.readline(65537)
    if not line.endswith(b'\n') or len(line)>65536:
        raise ValueError('Die Übertragung wurde unterbrochen.')
    return json.loads(line)

def guard(ok, message='Dieser Pfad ist nicht verfügbar.'):
    if not ok:
        raise ValueError(message)

def valid(s):
    return (isinstance(s,str) and s not in ('','.','..') and len(s.encode())<=255
            and not any(ord(c)<32 or c in '\\/:*?"<>|' for c in s)
            and not s.endswith(('.', ' '))
            and not re.fullmatch(r'(?i)(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])',s.split('.')[0]))

def parts(value):
    p = value.split('/')
    guard(len(p)<128 and all(valid(i) for i in p), 'Ungültiger Datei- oder Ordnername.')
    return p

def child(path, name, new=False):
    guard(valid(name),'Bitte einen gültigen Namen eingeben.')
    p = path/name
    guard(not p.is_symlink())
    if new:
        guard(not p.exists(), 'Der Name ist bereits vergeben. Vorhandene Dateien bleiben erhalten.')
    else:
        guard(p.is_file() or p.is_dir(), 'Diese Datei oder dieser Ordner ist nicht mehr verfügbar.')
    return p

def writable(key):
    p=parts(key)
    guard(p[0]=='projects','Dieser Bereich ist schreibgeschützt.')
    path=ROOT
    for name in p[1:]:
        path=child(path,name)
    guard(path.is_dir())
    return path

def catalogs():
    # Nur feste, lokale Quellverzeichnisse öffnen. Keine Kontodaten oder Datenbankverzeichnisse.
    apps={'live':dict(LIVE_SOURCES),'staging':{}}
    if SOURCE is not None and SOURCE.is_dir():
        for d in SOURCE.iterdir():
            if d.is_symlink() or not (d/'app').is_dir() or not valid(d.name):continue
            apps['staging'][d.name]=d/'app'
    handles={}
    for group, projects in apps.items():
        handles[group]={}
        for key, path in projects.items():
            try:handles[group][key]=os.open(path,os.O_DIRECTORY|os.O_NOFOLLOW|os.O_RDONLY)
            except OSError:pass
    return handles

def enter():
    os.umask(0o077)
    os.chdir(DATA)
    apps=catalogs()
    user=pwd.getpwnam('luma-data')
    os.setgroups([])
    os.setgid(user.pw_gid)
    os.setuid(user.pw_uid)
    guard(os.geteuid()!=0)
    return apps

def allowed(name):
    low=name.lower()
    return valid(name) and low not in ('.git','.ssh','.claude','.freebuff','.npmrc','.pypirc','node_modules','__pycache__',
        'credentials.json','variables.json','secrets.json','id_rsa','id_ed25519') and not (
        low.startswith('.env') and low!='.env.example' or low.endswith(('.env','.key','.pfx','.pem','.db','.sqlite','.sqlite3','.dump')))

def browse(key,apps):
    bits=parts(key)
    if bits[0]=='projects':return writable(key),False
    guard(bits[0] in apps and len(bits)>=2)
    guard(bits[1] in apps[bits[0]])
    # Der Dateideskriptor erlaubt Lesezugriff ohne Durchgriff auf die übergeordneten Ordner.
    os.fchdir(apps[bits[0]][bits[1]])
    p=Path('.')
    for s in bits[2:]:
        guard(allowed(s))
        p=child(p,s)
    guard(p.is_dir())
    return p,True

def entries(folder,protected):
    for p in folder.iterdir():
        if not valid(p.name) or (protected and not allowed(p.name)) or p.is_symlink():continue
        if p.is_file() or p.is_dir():yield p

def item(p, name=None, key=None, at=None, location=''):
    st=p.stat()
    isdir=stat.S_ISDIR(st.st_mode)
    return dict(name=name or p.name,key=key or p.name,dir=isdir,size=0 if isdir else st.st_size,modified=int(at or st.st_mtime),location=location)

@contextmanager
def lock():
    with (WORK/'lock').open('a') as f:
        fcntl.flock(f,fcntl.LOCK_EX)
        yield

def listing(key,apps):
    rows=[]
    if key in apps:
        for name,fd in apps[key].items():
            rows.append(dict(name=name,key=name,dir=True,size=0,modified=int(os.fstat(fd).st_mtime)))
    elif key=='trash':
        for d in TRASH.iterdir():
            if not (d/'entry.json').is_file() or not (d/'data').exists():continue
            info=json.loads((d/'entry.json').read_text())
            rows.append(item(d/'data',info['name'],d.name,info['when'],info['folder']))
    else:
        path,protected=browse(key,apps)
        rows=[item(p) for p in entries(path,protected)]
    rows.sort(key=lambda i:(not i['dir'],i['name'].casefold()))
    used=shutil.disk_usage(ROOT)
    return dict(items=rows,total=used.total,free=used.free,live=len(apps['live']),staging=len(apps['staging']),
                projects=sum(p.is_dir() for p in entries(ROOT,False)),uptime=int(float(Path('/proc/uptime').read_text().split()[0])))

def stash(p,folder):
    slot=TRASH/secrets.token_hex(16)
    slot.mkdir()
    (slot/'entry.json').write_text(json.dumps(dict(name=p.name,folder=folder,when=int(time.time()))))
    p.rename(slot/'data')
    return slot

def modify(r):
    op,key,name=r['op'],r['path'],r.get('name','')
    with lock():
        if op=='restore':
            guard(key=='trash' and re.fullmatch('[a-f0-9]{32}',name))
            slot=child(TRASH,name)
            meta=json.loads((slot/'entry.json').read_text())
            folder=meta['folder']
            try:dst=writable(folder)
            except ValueError:dst,folder=ROOT,'projects'
            original=meta['name']
            if (dst/original).exists():
                suffix=Path(original).suffix
                original=Path(original).stem+' - Wiederhergestellt '+secrets.token_hex(3)+suffix
            child(slot,'data').rename(child(dst,original,True))
            (slot/'entry.json').unlink()
            slot.rmdir()
            reply(ok=True,folder=folder)
            return
        dst=writable(key)
        if op=='mkdir':child(dst,name,True).mkdir()
        elif op=='rename':child(dst,name).rename(child(dst,r['to'],True))
        elif op=='trash':stash(child(dst,name),key)
        elif op=='move':
            src=child(writable(r['from']),name)
            guard(src!=dst and src not in dst.parents,'Ein Ordner kann nicht in sich selbst verschoben werden.')
            src.rename(child(dst,name,True))
        else:raise ValueError('Unbekannte Aktion.')
        reply(ok=True)

def upload(r):
    dst=writable(r['path'])
    ident=(dst.stat().st_dev,dst.stat().st_ino)
    total=r['size']
    guard(type(total)==int and 0<=total<=shutil.disk_usage(WORK).free-LIMIT,'Nicht genug freier Speicher auf dem Server.')
    roots=r['roots']
    guard(roots and len(roots)==len(set(roots)) and len(roots)<=1000)
    for name in roots:child(dst,name,True)
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        base=Path(tmp)
        reply(ready=True)
        amount=0
        count=0
        while True:
            frame=read()
            if frame.get('end'):break
            bits=parts(frame['name'])
            guard(bits[0] in roots)
            p=base.joinpath(*bits)
            count+=1
            if frame['dir']:
                p.mkdir()
                continue
            n=frame['size']
            guard(type(n)==int and 0<=n<=total-amount)
            with p.open('xb') as f:
                while n:
                    b=inp.read(min(n,256*1024))
                    guard(b,'Übertragung abgebrochen.')
                    if shutil.disk_usage(WORK).free < LIMIT:raise ValueError('Zu wenig freier Speicher.')
                    f.write(b)
                    n-=len(b)
                    amount+=len(b)
        guard(amount==total and count==r['count'] and {p.name for p in base.iterdir()}==set(roots),'Unvollständige Übertragung.')
        with lock():
            real=writable(r['path'])
            guard((real.stat().st_dev,real.stat().st_ino)==ident,'Der Zielordner wurde geändert.')
            for name in roots:child(real,name,True)
            done=[]
            try:
                for name in roots:
                    (base/name).rename(real/name)
                    done.append(name)
            except Exception:
                for name in done:(real/name).rename(base/name)
                raise
        reply(ok=True,files=count,size=amount)

def transmit(p,short,protected):
    parts(short)
    if p.is_dir():
        reply(name=short,dir=True,size=0)
        for sub in entries(p,protected):transmit(sub,short+'/'+sub.name,protected)
    else:
        with p.open('rb') as f:
            n=os.fstat(f.fileno()).st_size
            reply(name=short,dir=False,size=n)
            while n:
                b=f.read(min(n,256*1024))
                if not b:raise BrokenPipeError()
                out.write(b)
                n-=len(b)

def copy_source(key,name,to,apps):
    guard(parts(key)[0] in apps)
    if key in apps:
        p,_=browse(key+'/'+name,apps)
    else:
        guard(allowed(name))
        p=child(browse(key,apps)[0],name)
    child(ROOT,to,True)
    def copy(src,dst):
        if src.is_dir():
            dst.mkdir()
            for entry in entries(src,True):copy(entry,dst/entry.name)
        else:
            guard(shutil.disk_usage(WORK).free-src.stat().st_size>LIMIT,'Zu wenig freier Speicher.')
            shutil.copyfile(src,dst)
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        staged=Path(tmp)/'copy'
        copy(p,staged)
        with lock():staged.rename(child(ROOT,to,True))
    reply(ok=True,folder='projects')

def save_text(r):
    with lock():
        p=child(writable(r['path']),r['name'])
        guard(p.is_file() and p.stat().st_size<=262144)
        old=p.read_bytes()
        guard(hashlib.sha256(old).hexdigest()==r['version'],'Die Datei hat sich geändert. Bitte neu öffnen.')
        reply(ready=True)
        n=r['size']
        guard(type(n)==int and 0<=n<=262144)
        raw=inp.read(n)
        guard(len(raw)==n and b'\0' not in raw)
        raw.decode('utf-8')
        with tempfile.TemporaryDirectory(dir=WORK) as tmp:
            new=Path(tmp)/'text'
            new.write_bytes(raw)
            entry=stash(p,r['path'])
            try:new.rename(p)
            except Exception:
                (entry/'data').rename(p)
                raise
    reply(ok=True)

def main():
    apps=enter()
    r=read()
    op,key=r['op'],r['path']
    if op=='list':reply(**listing(key,apps))
    elif op=='upload':upload(r)
    elif op=='copy':copy_source(key,r['name'],r['to'],apps)
    elif op=='save':save_text(r)
    elif op in ('download','preview'):
        name=r['name']
        if key in apps:
            p,protected=browse(key+'/'+name,apps)
        else:
            folder,protected=browse(key,apps)
            guard(not protected or allowed(name))
            p=child(folder,name)
        if op=='preview':
            guard(p.is_file() and p.stat().st_size<=262144,'Vorschau nur für Textdateien bis 256 KB.')
            with p.open('rb') as f:b=f.read(262145)
            guard(b'\0' not in b and len(b)<=262144,'Für diese Datei gibt es keine Textvorschau.')
            try:text=b.decode('utf-8-sig')
            except UnicodeDecodeError:raise ValueError('Diese Datei ist kein UTF-8-Text.')
            reply(text=text,version=hashlib.sha256(b).hexdigest(),bom=b.startswith(b'\xef\xbb\xbf'))
        else:
            transmit(p,name,protected)
            reply(end=True)
    else:modify(r)

if __name__=='__main__':
    try:main()
    except BrokenPipeError:pass
    except FileExistsError:reply(error='Dieser Name ist bereits vergeben.')
    except PermissionError:reply(error='Der Zugriff auf diese Datei ist nicht möglich.')
    except FileNotFoundError:reply(error='Datei nicht gefunden. Bitte aktualisieren.')
    except (ValueError,TypeError,KeyError) as e:
        reply(error=str(e) if type(e)==ValueError else 'Ungültiger Auftrag.')
    except OSError as e:reply(error='Dateisystemfehler. Bitte aktualisieren.' if e.errno!=errno.ENOSPC else 'Der Server-Speicher ist voll.')
