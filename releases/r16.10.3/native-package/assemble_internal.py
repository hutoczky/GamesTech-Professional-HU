#!/usr/bin/env python3
"""Build-only merge of the two independently compiled native internal candidate artifacts."""
from __future__ import annotations
import hashlib, json, os, stat, sys, zipfile
from pathlib import Path
PRODUCTION=os.environ.get("GAMESTECH_RELEASE_MODE")=="production"
ROOT="GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX" if PRODUCTION else "GamesTech_HU_Professional_HUB_R16.10.3_INTERNAL_NOT_FOR_RELEASE"
LIN={"gamestech-hu-native","GamesTech_HU_Professional_Hub_V2.0.34_Linux","GamesTech_HU_DUPLA_KATT_LINUX"}
WIN={"gamestech-hu-native.exe","GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe","GamesTech_HU_DUPLA_KATT_WINDOWS.exe"}
EXEC=LIN|{"dispatch_linux.sh","gamestech_detect_linux.sh","gamestech_mainseq_resolve_linux.sh","KULON_TELEPITO/PlanetCrafter/START_LINUX.sh"}
def hashfile(p:Path):
    h=hashlib.sha256()
    with p.open("rb") as f:
        for b in iter(lambda:f.read(1024*1024),b""):h.update(b)
    return h.hexdigest()
def scan(root):
    result={}
    for p in root.rglob("*"):
        if p.is_symlink():raise ValueError("Unexpected symlink")
        if p.is_dir():continue
        rel=p.relative_to(root).as_posix()
        if rel in result or rel.startswith("/") or "\\" in rel or any(x in (".","..") for x in rel.split("/")):raise ValueError("Unsafe path")
        if rel=="SHA256SUMS.txt":continue
        if p.suffix.lower() in (".py",".pyc",".pyd"):raise ValueError("Unexpected outer runtime Python")
        result[rel]=p
    return result
def main(linux,windows,out):
    l=scan(linux);w=scan(windows)
    if not LIN.issubset(l) or not WIN.issubset(w) or WIN.intersection(l) or LIN.intersection(w):raise ValueError("Missing or unexpected platform binaries")
    ll={n for n in l if n.startswith("THIRD_PARTY_NATIVE/Linux/")};wl={n for n in w if n.startswith("THIRD_PARTY_NATIVE/Windows/")}
    if not ll or not wl or any(n.startswith("THIRD_PARTY_NATIVE/Windows/") for n in l) or any(n.startswith("THIRD_PARTY_NATIVE/Linux/") for n in w):raise ValueError("Native platform license inventory missing")
    if set(l)-LIN-ll!=set(w)-WIN-wl:raise ValueError("Different common candidate data trees")
    for n in set(l)-LIN-ll:
        if hashfile(l[n])!=hashfile(w[n]):raise ValueError("Common platform payload mismatch: "+n)
    if len({n.casefold() for n in set(l)|set(w)})!=len(set(l)|set(w)):raise ValueError("Case collision")
    combined=dict(l);combined.update({k:w[k] for k in WIN|wl})
    if hashfile(combined["GamesTech_HU_DUPLA_KATT_LINUX"])!=hashfile(combined["GamesTech_HU_Professional_Hub_V2.0.34_Linux"]):raise ValueError("Linux alias differs")
    if hashfile(combined["GamesTech_HU_DUPLA_KATT_WINDOWS.exe"])!=hashfile(combined["GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe"]):raise ValueError("Windows alias differs")
    manifest=json.loads(combined["release_manifest.json"].read_text(encoding="utf-8"))
    if manifest["release_blocked"]==PRODUCTION or manifest["production_update_ready"]!=PRODUCTION or manifest["system_python_required"] or manifest["python_free"]:raise ValueError("Manifest boundary changed")
    if PRODUCTION:
        from production_release import config
        for k,v in config().items():
            if manifest.get(k)!=v:raise ValueError("Production manifest pin mismatch: "+k)
    if hashfile(combined["bundle.zip"])!=manifest["bundle_sha256"]:raise ValueError("Bundle pin mismatch")
    sums="".join(hashfile(combined[n])+"  "+n+"\n" for n in sorted(combined)).encode()
    with zipfile.ZipFile(out,"x",compression=zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for n in sorted(combined):
            p=combined[n]
            info=zipfile.ZipInfo(ROOT+"/"+n,date_time=(2026,12,22,0,0,0));info.create_system=3;info.external_attr=(stat.S_IFREG|(0o755 if n in EXEC else 0o644))<<16;info.compress_type=zipfile.ZIP_DEFLATED
            with z.open(info,"w",force_zip64=True) as dst,p.open("rb") as src:
                for block in iter(lambda:src.read(1024*1024),b""):dst.write(block)
        info=zipfile.ZipInfo(ROOT+"/SHA256SUMS.txt",date_time=(2026,12,22,0,0,0));info.create_system=3;info.external_attr=(stat.S_IFREG|0o644)<<16;info.compress_type=zipfile.ZIP_DEFLATED;z.writestr(info,sums)
    with zipfile.ZipFile(out) as z:
        if z.testzip() is not None:raise ValueError("Unified ZIP CRC")
        for n,p in combined.items():
            entry=z.getinfo(ROOT+"/"+n)
            if ((entry.external_attr>>16)&0o777)!=(0o755 if n in EXEC else 0o644):raise ValueError("Executable mode mismatch")
            h=hashlib.sha256()
            with z.open(entry) as src:
                for block in iter(lambda:src.read(1024*1024),b""):h.update(block)
            if h.hexdigest()!=hashfile(p):raise ValueError("Unified ZIP payload mismatch")
        if z.read(ROOT+"/SHA256SUMS.txt")!=sums:raise ValueError("Unified SHA inventory mismatch")
    checksum=hashfile(out);out.with_suffix(".zip.sha256").write_text(checksum+"  "+out.name+"\n",encoding="ascii")
    print(f"PASS unified internal ZIP: {out.stat().st_size} bytes, {len(combined)+1} files, SHA256 {checksum}")
if __name__=="__main__":
    if len(sys.argv)!=4:raise SystemExit("assemble_internal.py LINUX WINDOWS OUTPUT.zip")
    main(*map(Path,sys.argv[1:]))
