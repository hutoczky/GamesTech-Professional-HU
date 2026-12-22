#!/usr/bin/env python3
"""Build-only internal R16.10.3 fixture. Never publish. Sole approved embedded Python exception: Elite."""
from __future__ import annotations
import hashlib, io, json, os, shutil, stat, sys, zipfile
from pathlib import Path, PurePosixPath
SHA = "4e36dcfd1c28a3c14cc303171722768bb6e1f05ec40c3a63fb5772e656d21875"
ROOT = "GamesTech_HU_Professional_HUB_R16.10.3_INTERNAL_NOT_FOR_RELEASE"
OLDROOT = "GamesTech_HU_Professional_HUB_R16.10.2_WINDOWS_LINUX"
PLATFORMS = ("GamesTech_HU_Professional_Hub_V2.0.34_Linux","GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe")
RUNTIME_SUFFIXES={".py",".pyc",".pyd",".sh",".ps1",".cmd",".bat",".vbs",".desktop",".lnk",".exe",".so"}
GROUPS={"dune","honeycomb","subtlc","mainseq","nomad","starfield","scrap","myst4","myst5","7dtd","peripeteia","elite","beamng","aion2"}
def digest(b):return hashlib.sha256(b).hexdigest()
def filehash(p):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda:f.read(1024*1024),b""):h.update(b)
    return h.hexdigest()
def safe(n):
    p=PurePosixPath(n)
    if n.startswith("/") or "\\" in n or ":" in n or any(v in ("",".","..") for v in n.split("/")):raise ValueError(f"Unsafe path {n}")
    return p
def write(p,b,mode=0o644):
    p.parent.mkdir(parents=True,exist_ok=True)
    p.write_bytes(b);p.chmod(mode)
def zi(n,mode=0o644):
    i=zipfile.ZipInfo(n,date_time=(2026,12,22,0,0,0));i.create_system=3;i.external_attr=(stat.S_IFREG|mode)<<16;i.compress_type=zipfile.ZIP_DEFLATED;return i
def bundle(old,output):
    omitted=[];retained=[];seen=set();elite_exception=False
    with zipfile.ZipFile(io.BytesIO(old)) as source,zipfile.ZipFile(output,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as out:
        for i in source.infolist():
            if i.is_dir():continue
            p=safe(i.filename);n=p.as_posix();k=n.casefold()
            if k in seen:raise ValueError("Duplicate bundle path "+n)
            seen.add(k)
            if p.parts[0] not in GROUPS:
                if n=="SCRAP_HU_FIX_PY3152_RELEASE_NOTES.txt":
                    omitted.append({"name":n,"sha256":digest(source.read(i)),"reason":"historical runtime notes retained in stable rollback"});continue
                raise ValueError("Unknown group "+n)
            data=source.read(i)
            # Exact approved legacy Elite binary remains isolated; no system Python installer.
            native=n in {"beamng/beamng_linux","beamng/beamng_windows.exe"}
            is_exe=data.startswith((b"MZ",b"\x7fELF"))
            elite=n=="elite/Elite_Dangerous_Magyar.exe"
            if elite:
                if digest(data)!="e2c786635651cf88a18963e8bc20353fc96866601eabce716762b07064688d20":raise ValueError("Elite legacy binary mismatch")
                elite_exception=True
            if not native and not elite and (p.suffix.lower() in RUNTIME_SUFFIXES or is_exe):
                omitted.append({"name":n,"sha256":digest(data),"reason":"legacy runtime, replaced/blocked in internal candidate"});continue
            if b"MEI\x0c\x0b\x0a\x0b\x0e" in data[-100:] and is_exe and not elite:raise ValueError("Unexpected embedded PyInstaller")
            out.writestr(zi(n,0o755 if native and not n.endswith(".exe") else 0o644),data)
            retained.append({"name":n,"size":len(data),"sha256":digest(data)})
    if not elite_exception:raise ValueError("Approved Elite exception missing")
    with zipfile.ZipFile(output) as out:
        for r in retained:
            data=out.read(r["name"])
            if len(data)!=r["size"] or digest(data)!=r["sha256"]:raise ValueError("Payload altered: "+r["name"])
    return retained,omitted
def prepare(source,dest,code):
    if filehash(source)!=SHA:raise ValueError("Stable fixture SHA mismatch")
    if dest.exists():raise ValueError("Candidate destination already exists")
    dest.mkdir(parents=True)
    retained_outer=[]
    with zipfile.ZipFile(source) as z:
        old=z.read(OLDROOT+"/bundle.zip")
        ret,omit=bundle(old,dest/"bundle.zip")
        for i in z.infolist():
            if i.is_dir():continue
            p=safe(i.filename)
            if p.parts[0]!=OLDROOT:raise ValueError("Wrong baseline root")
            rel=PurePosixPath(*p.parts[1:]);name=rel.as_posix()
            if name in {"bundle.zip","release_manifest.json","SHA256SUMS.txt"}:continue
            # Original artwork + all existing language QA archives + branding remain byte-identical.
            # Old hidden launchers, legacy backups, support workers and Python helpers stay in
            # R16.10.2 rollback, never accidentally executable in the new candidate.
            if rel.parts[0] in {"assets","assetl","branding","QA_FORDITASOK"}:
                b=z.read(i);write(dest/name,b);retained_outer.append({"name":name,"sha256":digest(b)})
            elif rel.parts[0]=="KULON_TELEPITO" and rel.suffix.lower()==".zip":
                with zipfile.ZipFile(io.BytesIO(z.read(i))) as standalone:
                    for e in standalone.infolist():
                        if e.is_dir():continue
                        ep=safe(e.filename)
                        if len(ep.parts)==3 and ep.parts[1]=="data":
                            b=standalone.read(e);name="KULON_TELEPITO/PlanetCrafter/data/"+ep.parts[2]
                            write(dest/name,b);retained_outer.append({"name":name,"sha256":digest(b)})
        for n in ["gamestech_detect_linux.sh","gamestech_mainseq_resolve_linux.sh","gamestech_detect_windows.ps1","gamestech_browse_windows.ps1"]:
            b=z.read(OLDROOT+"/"+n);write(dest/n,b,0o755 if n.endswith(".sh") else 0o644)
    original_art={"visual_beamng.png":"f49b18b0884d54f1d38425a09e4029e5187c085c92094d7b53a93218466d9a88","visual_elite.png":"d953b7b3e00b638a08fcbf93dc142f2318e47dfc7123aa48fedb6ba1b6402ed5","visual_nomad.png":"efde371bcbabd3d7d94f88ea649ba357adc7f47216f8e1b7f08c78828e64823c","thumb_beamng.png":"e5580be14517f9d861c7c8190e10286d9416784f75aa7756d3e84df93c025ed5","thumb_elite.png":"9c041cb58c08e1794d5618e5c7896b609869b53fc3f7fdc6b4c899bb4e36ddc2","thumb_nomad.png":"2e156cb6524fb6b924a268b2041b44fb2453f0a92f68558a3e415b3a009f2298"}
    for name,expected in original_art.items():
        data=(code.parent/"visual"/"original-art"/name).read_bytes()
        if digest(data)!=expected:raise ValueError("Original illustration SHA mismatch: "+name)
        for directory in ["assets","assetl"]:
            path=dest/directory/name
            if path.exists():path.unlink()
            retained_outer=[entry for entry in retained_outer if entry['name']!=directory+'/'+name]
            write(path,data)
    for n in ["dispatch_linux.sh","gamestech_worker_windows.ps1"]:
        b=(code/n).read_bytes()
        if n.endswith(".ps1") and not b.startswith(b"\xef\xbb\xbf"):b=b"\xef\xbb\xbf"+b
        write(dest/n,b,0o755 if n.endswith(".sh") else 0o644)
    write(dest/"START_WINDOWS.cmd",b'@echo off\r\ncd /d "%~dp0"\r\nstart "" "%~dp0GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe"\r\n')
    write(dest/"GamesTech_HU_FRISSITES_WINDOWS.cmd",b'@echo off\r\ncd /d "%~dp0"\r\nstart "" "%~dp0GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe" --open-update\r\n')
    for n,title,arg in [("GamesTech_HU_INDITAS_LINUX.desktop","GamesTech HU Professional R16.10.3 INTERNAL",""),("GamesTech_HU_FRISSITES_LINUX.desktop","GamesTech HU – Frissítés (INTERNAL)"," --open-update")]:
        write(dest/n,(f"[Desktop Entry]\nType=Application\nName={title}\nExec=bash -c 'exec \"$(dirname \"$1\")/{PLATFORMS[0]}\"{arg}' -- %k\nIcon=applications-games\nTerminal=false\nCategories=Game;Utility;\n").encode())
    planet_root=dest/"KULON_TELEPITO"/"PlanetCrafter"
    write(planet_root/"START_WINDOWS.cmd",b'@echo off\r\nstart "" "%~dp0..\\..\\GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe" --planet\r\n')
    write(planet_root/"START_LINUX.sh",b'#!/bin/sh\nset -eu\ncd -- "$(dirname -- "$0")"\nexec ../../GamesTech_HU_Professional_Hub_V2.0.34_Linux --planet\n',0o755)
    readme=("R16.10.3 INTERNAL – NOT FOR DISTRIBUTION\n"
      "This is a test-only package, not the current public version. R16.10.2 remains stable.\n"
      "Elite Dangerous is the sole user-approved legacy exception: exact previous third-party patcher embeds Python 3.11; no separate system Python installation. Existing data and backup route retained. Linux needs existing Wine/Proton. Windows ANSI CP1250 or UTF-8 only; English CP1252 fails closed (opaque runtime known crash). Supported-locale actual gameplay remains unverified.\n"
      "AION 2 remains intentionally locked. Planet Crafter separate payload preserved; native GUI wrapper available; actual game-resource fixture pending.\n"
      "Peripeteia downloads exact official game-local plugin dependencies when absent; internet needed, no separate OS/.NET installation. Elite Linux uses existing Steam/Proton compatibility (or existing Wine). Production update signing key and registered device-auth service not provisioned. Native updater fails closed.\n"
      "Game-runtime and legacy migration parity is not fully proven. No release/public upload jobs.\n")
    write(dest/"README_INTERNAL.txt",readme.encode())
    write(dest/"MIGRATION_DATA_QA.json",json.dumps({"baseline_sha256":SHA,"retained_bundle":ret,"removed_runtime":omit,"retained_outer":retained_outer,"original_art_replacements":original_art,"elite_legacy_exception":True,"publish_allowed":False},ensure_ascii=False,indent=2).encode())
    bundle_sha=filehash(dest/"bundle.zip")
    metadata={"schema":1,"version":"2.0.34-r16.10-3-native-rust-internal","name":"GamesTech HU Professional HUB R16.10.3 INTERNAL","game_profiles":15,"active_native_migration_test_profiles":13,"system_python_required":False,"python_free":False,"embedded_python_exception":"Elite Dangerous exact legacy PyInstaller Python 3.11","elite_windows_locale_limitation":True,"elite_windows_supported_codepages":[1250,65001],"elite_windows_actual_gameplay_verified":False,"all_profiles_supported":False,"release_blocked":True,"production_update_ready":False,"bundle_sha256":bundle_sha,"linux_launcher":PLATFORMS[0],"windows_launcher":PLATFORMS[1]}
    write(dest/"release_manifest.json",json.dumps(metadata,ensure_ascii=False,indent=2).encode())
    if os.environ.get("GAMESTECH_RELEASE_MODE")=="production":
        from production_release import config
        cfg=config()
        metadata.update(version=cfg["version"],name="GamesTech HU Professional HUB R16.10.3",sequence=cfg["sequence"],public_key_hex=cfg["public_key_hex"],auth_origin=cfg["auth_origin"],release_blocked=False,production_update_ready=True)
        write(dest/"release_manifest.json",json.dumps(metadata,ensure_ascii=False,indent=2).encode())
        qa=json.loads((dest/"MIGRATION_DATA_QA.json").read_text(encoding="utf-8"))
        qa["candidate_requires_signed_release_and_live_auth"]=True
        write(dest/"MIGRATION_DATA_QA.json",json.dumps(qa,ensure_ascii=False,indent=2).encode())
        for n in ["GamesTech_HU_INDITAS_LINUX.desktop","GamesTech_HU_FRISSITES_LINUX.desktop"]:
            f=dest/n
            write(f,f.read_bytes().replace(b" (INTERNAL)",b"").replace(b" INTERNAL",b""))
        (dest/"README_INTERNAL.txt").unlink()
        write(dest/"README.txt",("GamesTech HU Professional HUB R16.10.3\n"
          "Native Windows/Linux; no separate system Python installation. Elite legacy embedded Python 3.11 exception; Windows ACP 1250/65001 only, unsupported locales fail closed. Actual supported-locale gameplay is not independently verified. Linux Elite requires an existing compatibility environment. Peripeteia may retrieve exact verified game-local dependencies over HTTPS, never an OS installation. AION 2 remains locked.\n"
          "This build requires signed update metadata and the central registered authorization service. Package creation does not authorize distribution; the existing stable pointer remains unchanged until actual live registration/grant validation and separate publication review.\n").encode())
    print(bundle_sha)
if __name__=="__main__":
    if len(sys.argv)!=4:raise SystemExit("prepare_internal.py STABLE_ZIP DEST DISPATCH_SOURCE")
    prepare(Path(sys.argv[1]),Path(sys.argv[2]),Path(sys.argv[3]))
