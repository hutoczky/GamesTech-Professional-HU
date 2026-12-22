#!/usr/bin/env python3.16
import sys
if sys.version_info[:2] < (3,15):
    raise SystemExit("HIBA: Python 3.15 vagy újabb szükséges.")
import argparse,hashlib,os,re,shutil,sys,time,tempfile,json
from pathlib import Path
ROOT=Path(__file__).resolve().parent
PAY=ROOT/'payload'
META=PAY/'HU.locmeta'; LOC=PAY/'HU_full.locres'
META_HASH='71ece1e1efa3d724003c7c0b2b7f4b17c3ead6da7a9f62ec6d44554ae29184cb'; LOC_HASH='331dae275da3c43f684eba85a1867767e5a4fd734b7b1e39dc0fbec1ae8d983f'; OLD_LOC_HASH='21f86f95458af79153102eb65e8a4559c56fbeb0f66a6411afe9b97701742180'
BUILDS={
    '27415414': ('7119258438704774464', [('pakchunk0-Windows.utoc','dc48c9453c227db3f0a21bfc5c1dd6fa41cbb0da30aba46835f3e3f757b8ae51'),('global.utoc','73564408734b2cbba2aad919e1bb44b1094480fd9ed2381297a08aef33437f63')]),
    '27483329': ('8832873362826645863', [('pakchunk0-Windows.utoc','4f4a2b6bb9bcab205e7ece4c88eb88ff4bde958a07593aa8e9231801503dd4b5'),('global.utoc','78f8773bc2fc157404721ad3dd2074d473fbf52290cda75a3580cf317872f7cb'),('pakchunk0-Windows.pak','d517f270d8116ce4a917d7c44e9b053d8f7594ad5f4bfeb1e76e2fce3f4adc64')]),
}
NOTICE='Dune 1.6.05.1 / 1.6.05.0 előzetes: az angol forrás azonos (55 515 rekord); játékbeli próba szükséges.'
BEGIN='; BEGIN GAMESTECH DUNE HU MULTI-SAFE'; END='; END GAMESTECH DUNE HU MULTI-SAFE'
LOCP='%GAMEDIR%Content/Localization/HU'

def valid(g): return (Path(g)/'DuneSandbox/Content/Paks').is_dir()
def state(g):
    b=Path(os.environ.get('XDG_STATE_HOME',Path.home()/'.local/state'))/'GamesTech/DuneAwakeningHU'
    k=hashlib.sha256(str(Path(g).resolve()).encode()).hexdigest()[:16]; return b/k

def remove_block(txt):
    lines=txt.splitlines(); out=[]; inside=False
    for l in lines:
        if l.strip()==BEGIN: inside=True; continue
        if inside and l.strip()==END: inside=False; continue
        if not inside: out.append(l)
    return '\n'.join(out).rstrip()+'\n'

def _safe_name(rel):
    return re.sub(r'[^A-Za-z0-9._-]+','__',str(rel).replace('\\','/'))

def export_dlc_candidates(g):
    """Collect loose localization candidates and a bounded archive inventory.
    This does NOT fabricate/translate DLC text. Packed DLC assets still need extraction from the installed game.
    """
    g=Path(g)
    base=state(g)/'DLC_Extraction'
    out=base/'latest'
    if out.exists(): shutil.rmtree(out,ignore_errors=True)
    loose=out/'loose_localization'; loose.mkdir(parents=True,exist_ok=True)
    report=[]; copied=0; archives=[]
    scan_roots=[g/'DuneSandbox/Content/Localization', g/'DuneSandbox/Plugins']
    for sr in scan_roots:
        if not sr.exists(): continue
        for root,dirs,files in os.walk(sr):
            # bounded traversal: do not descend into generated/cache-like directories
            dirs[:] = [d for d in dirs if d.lower() not in {'saved','intermediate','deriveddatacache','.git'}]
            try:
                depth=len(Path(root).relative_to(sr).parts)
            except Exception: depth=0
            if depth>8:
                dirs[:] = []
                continue
            for fn in files:
                if Path(fn).suffix.lower() not in {'.locres','.locmeta','.archive','.po','.csv','.json'}: continue
                p=Path(root)/fn
                # Ignore our own installed HU payload; everything else is candidate material.
                try: rel=p.relative_to(g)
                except Exception: rel=p.name
                if 'Content/Localization/HU/' in str(rel).replace('\\','/'):
                    continue
                dest=loose/_safe_name(rel)
                try:
                    shutil.copy2(p,dest); copied+=1
                    report.append(f'LOOSE\t{rel}\t{p.stat().st_size}')
                except Exception as e:
                    report.append(f'LOOSE_ERROR\t{rel}\t{e}')
    pakroot=g/'DuneSandbox/Content/Paks'
    if pakroot.exists():
        count=0
        for root,dirs,files in os.walk(pakroot):
            try: depth=len(Path(root).relative_to(pakroot).parts)
            except Exception: depth=0
            if depth>3:
                dirs[:] = []
                continue
            for fn in files:
                if Path(fn).suffix.lower() not in {'.pak','.utoc','.ucas'}: continue
                p=Path(root)/fn
                try: rel=p.relative_to(g)
                except Exception: rel=p.name
                st=p.stat(); archives.append((str(rel),st.st_size,int(st.st_mtime)))
                count+=1
                if count>=4096: break
            if count>=4096: break
    out.mkdir(parents=True,exist_ok=True)
    with (out/'DLC_ARCHIVE_INVENTORY.tsv').open('w',encoding='utf-8') as f:
        f.write('relative_path\tsize_bytes\tmtime_epoch\n')
        for rel,size,mt in archives: f.write(f'{rel}\t{size}\t{mt}\n')
    status=(
        'GamesTech Dune: Awakening DLC extraction status\n'
        '================================================\n'
        'Dune 1.6 előzetes: a fordítás még nem teljes.\n'
        'A HUB továbbra sem talál ki fejlesztői vagy nem lokalizált asset-szöveget.\n\n'
        f'Laza lokalizációs jelöltek exportálva: {copied}\n'
        f'PAK/UTOC/UCAS archívumok leltározva: {len(archives)}\n\n'
        'Az export/leltár funkció a későbbi játékfrissítések új lokalizációs kulcsainak felderítésére maradt meg. '
        'A mély asset-feldolgozás USMAP nélkül nem tekinthető teljesnek.\n'
    )
    (out/'DLC_SCAN_REPORT.txt').write_text(status,encoding='utf-8')
    print(f'[INFO] Dune DLC előkészítés: {out}')
    print(f'[INFO] DLC loose jelöltek: {copied}; archívumok: {len(archives)}. A fordítás még nem teljes.')
    return out

def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def guard(g):
    g=Path(g).resolve()
    if not valid(g): raise RuntimeError('Nem érvényes Dune játékmappa.')
    mf=g.parent.parent/'appmanifest_1172710.acf'
    if g.parent.name.lower()!='common' or not mf.is_file(): raise RuntimeError('A Steam build nem ellenőrizhető; a játékfájlok változatlanok.')
    t=mf.read_text(encoding='utf-8-sig')
    def field(name):
        m=re.search(r'"'+name+r'"\s*"([^"\r\n]+)"',t,re.I); return m.group(1) if m else ''
    build=field('buildid')
    if field('appid')!='1172710' or field('installdir')!=g.name or build not in BUILDS:
        raise RuntimeError('A magyarítás csak a 27415414 vagy 27483329 Steam buildhez készült. Más buildhez új ellenőrzés szükséges.')
    base_depot, archive_hashes=BUILDS[build]
    flags=field('StateFlags')
    if flags!='4': raise RuntimeError('A Steam telepítés/frissítés nincs kész (StateFlags).')
    depot=re.findall(r'(?ms)^[ \t]*"InstalledDepots"[ \t]*\r?\n[ \t]*\{(.*?)^\t\}[ \t]*\r?$',t)
    if len(depot)!=1: raise RuntimeError('A Steam telepített depók jegyzéke nem egyértelmű.')
    for dep,expected,required in [('1172711',base_depot,True),('3604191','1970619944737853826',False)]:
        match=re.findall(r'(?ms)^\t\t"'+dep+r'"[ \t]*\r?\n[ \t]*\{(.*?)^\t\t\}[ \t]*\r?$',depot[0])
        if not required and not match: continue
        if len(match)!=1 or re.findall(r'"manifest"\s*"([^"]+)"',match[0])!=[expected]:
            raise RuntimeError('A telepített Steam depó nem egyezik az ellenőrzött builddel.')
    en=g/'DuneSandbox/Content/Localization/Game/en/Game.locres'
    if en.exists() or en.is_symlink():
        if any(entry.is_symlink() for entry in (*en.parents,en)) or not en.is_file(): raise RuntimeError('Az angol nyelvi forrás nem ellenőrizhető.')
        if en.stat().st_size!=7484710 or digest(en)!='f42d16d65bd8df3f2c714dd7928a966fbaed6927c7b3240388038d58e26764a9':
            raise RuntimeError('Az angol nyelvi forrás nem egyezik az ellenőrzött builddel.')
    else:
        for name,expected in archive_hashes:
            f=g/'DuneSandbox/Content/Paks'/name
            if any(entry.is_symlink() for entry in (*f.parents,f)) or not f.is_file() or digest(f)!=expected:
                raise RuntimeError('A csomagolt Steam forrás indexe nem egyezik az ellenőrzött kiadással.')
    return g

def paths(g):
    return [(g/'DuneSandbox/Content/Localization/HU/HU.locmeta','HU.locmeta.bak'),(g/'DuneSandbox/Content/Localization/HU/en/HU.locres','HU.locres.bak'),(g/'DuneSandbox/Config/UserGame.ini','UserGame.ini.bak')]

def check_paths(g,items):
    for p,_ in items:
        if not p.resolve().is_relative_to(g) or any(x.is_symlink() for x in [p,*p.parents] if x!=g and x.is_relative_to(g)):
            raise RuntimeError('Szimbolikus hivatkozás a célútvonalon; leállítva.')
        if p.exists() and not p.is_file(): raise RuntimeError('Nem fájl típusú telepítési cél.')

def atomic(p,data):
    p.parent.mkdir(parents=True,exist_ok=True)
    fd,n=tempfile.mkstemp(prefix='.gamestech-',dir=p.parent)
    try:
        with os.fdopen(fd,'wb') as f: f.write(data); f.flush(); os.fsync(f.fileno())
        if p.exists(): os.chmod(n,p.stat().st_mode & 0o777)
        os.replace(n,p)
    finally:
        if os.path.exists(n): os.unlink(n)

def backups(s,items,create):
    flags=[s/(n+'.exists') for p,n in items]
    if not any(f.exists() for f in flags):
        if not create: raise RuntimeError('Nincs GamesTech visszaállítási mentés; nem törlünk fájlt.')
        s.mkdir(parents=True,exist_ok=True)
        for p,n in items:
            if p.exists(): atomic(s/n,p.read_bytes())
            atomic(s/(n+'.exists'),b'1' if p.exists() else b'0')
    for p,n in items:
        f=s/(n+'.exists')
        if not f.is_file() or f.read_text().strip() not in ('0','1') or (f.read_text().strip()=='1' and not (s/n).is_file()):
            raise RuntimeError('Hiányos eredeti mentés; semmit nem módosítunk.')

def transact(items,values):
    before=[p.read_bytes() if p.exists() else None for p,n in items]
    try:
        for (p,n),data in zip(items,values):
            if data is None: p.unlink(missing_ok=True)
            else: atomic(p,data)
    except BaseException:
        for (p,n),data in zip(items,before):
            if data is None: p.unlink(missing_ok=True)
            else: atomic(p,data)
        raise

def install(g):
    g=guard(g); items=paths(g); check_paths(g,items)
    if digest(META)!=META_HASH or digest(LOC)!=LOC_HASH: raise RuntimeError('Sérült magyarítási payload.')
    tm,tl,_=[v for v,n in items]
    if tm.exists() and digest(tm)!=META_HASH: raise RuntimeError('A HU.locmeta idegen módosítást tartalmaz.')
    if tl.exists() and digest(tl) not in (LOC_HASH,OLD_LOC_HASH,'29df669e710e3f6496563d776abb33fb27ae2182093fb22e1d8253605cf50d0e'): raise RuntimeError('A HU.locres idegen módosítást tartalmaz.')
    s=state(g); backups(s,items,True)
    ini=items[2][0]; txt=ini.read_text(encoding='utf-8-sig') if ini.exists() else ''
    if txt.count(BEGIN)!=txt.count(END): raise RuntimeError('Sérült korábbi INI-blokk; leállítva.')
    txt=remove_block(txt).rstrip()
    if not txt.lower().endswith('[internationalization]'): txt+='\n\n[Internationalization]'
    txt+='\n'+BEGIN+'\n!LocalizationPaths=ClearArray\n+LocalizationPaths='+LOCP+'\n'+END+'\n'
    values=[META.read_bytes(),LOC.read_bytes(),txt.encode('utf-8')]
    transact(items,values)
    atomic(s/'installed_ini.sha256',hashlib.sha256(values[2]).hexdigest().encode())
    print('[OK] Dune 1.6 előzetes telepítve.'); print('[INFO] '+NOTICE)

def verify(g):
    g=guard(g); items=paths(g); check_paths(g,items)
    tm,tl,ini=[p for p,n in items]
    if not (tm.is_file() and tl.is_file() and ini.is_file() and digest(tm)==META_HASH and digest(tl)==LOC_HASH and LOCP in ini.read_text(encoding='utf-8-sig') and BEGIN in ini.read_text(encoding='utf-8-sig')): raise RuntimeError('A Dune magyarítás fájlellenőrzése hibát talált.')
    print('[OK] Fájlok sértetlenek, INI bejegyzés megvan.');print('[INFO] '+NOTICE)

def restore(g):
    g=Path(g).resolve()
    if not valid(g): raise RuntimeError('Érvénytelen játékmappa.')
    items=paths(g); check_paths(g,items); s=state(g); backups(s,items,False)
    # Refuse to overwrite unrelated later localization modifications.
    tm,tl,ini=[p for p,n in items]
    if tm.exists() and digest(tm)!=META_HASH: raise RuntimeError('A HU.locmeta idegen módosítást tartalmaz.')
    if tl.exists() and digest(tl) not in (LOC_HASH,OLD_LOC_HASH,'29df669e710e3f6496563d776abb33fb27ae2182093fb22e1d8253605cf50d0e'): raise RuntimeError('A HU.locres idegen módosítást tartalmaz.')
    if ini.exists() and BEGIN not in ini.read_text(encoding='utf-8-sig'): raise RuntimeError('Az INI GamesTech blokkja hiányzik; biztonságos visszaállítás szükséges.')
    recorded=s/'installed_ini.sha256'
    if recorded.is_file() and (not ini.is_file() or digest(ini)!=recorded.read_text().strip()):
        raise RuntimeError('A konfiguráció a telepítés után módosult. Az eredeti mentést megtartjuk; automatikus felülírás leállítva.')
    values=[(s/n).read_bytes() if (s/(n+'.exists')).read_text().strip()=='1' else None for p,n in items]
    transact(items,values)
    for p,n in items:
        (s/n).unlink(missing_ok=True); (s/(n+'.exists')).unlink(missing_ok=True)
    (s/'installed_ini.sha256').unlink(missing_ok=True)
    print('[OK] Dune eredeti mentett állapota visszaállítva.')

def main():
    ap=argparse.ArgumentParser();ap.add_argument('action',choices=['install','diagnostics','restore','extract-dlc']);ap.add_argument('--game',required=True);a=ap.parse_args()
    {'install':install,'diagnostics':verify,'restore':restore,'extract-dlc':export_dlc_candidates}[a.action](a.game)
if __name__=='__main__':
    try: main()
    except Exception as e: print('[HIBA]',e); sys.exit(1)
