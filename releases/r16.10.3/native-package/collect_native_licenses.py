#!/usr/bin/env python3
"""Build-only native dependency notices from exact locked dependency sources and runner libraries."""
import json, os, re, shutil, subprocess, sys
from pathlib import Path
def run(args):return subprocess.check_output(args,text=True,encoding="utf-8",errors="strict")
def copy_notice(src,dst):
    if not src.is_file():return False
    if src.stat().st_size>2*1024*1024:raise ValueError("Unexpected huge notice: "+str(src))
    dst.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(src,dst);return True
def main(manifest,out,platform):
    out.mkdir(parents=True,exist_ok=False)
    target="x86_64-pc-windows-msvc" if platform=="Windows" else "x86_64-unknown-linux-gnu"
    raw=json.loads(run(["cargo","metadata","--locked","--format-version","1","--filter-platform",target,"--manifest-path",str(manifest)]))
    workspace=set(raw["workspace_members"]);rows=[]
    for p in raw["packages"]:
        if p["id"] in workspace:continue
        name=p["name"]+"-"+p["version"]
        if not re.fullmatch(r"[A-Za-z0-9._+-]+",name):raise ValueError("Unsafe package name")
        source=Path(p["manifest_path"]).parent
        files={}
        def add(f):
            if f.is_file() and f.name not in files:files[f.name]=f
        for f in source.iterdir():
            if f.name.upper().startswith(("LICENSE","LICENCE","COPYING","NOTICE","COPYRIGHT","AUTHORS")):add(f)
        if p.get("license_file"):
            f=Path(p["license_file"]);add(f if f.is_absolute() else source/f)
        if (source/"LICENSES").is_dir():
            for f in (source/"LICENSES").iterdir():add(f)
        # Cargo git workspace crates can reference a shared root license.
        if not files and (p.get("source") or "").startswith("git+"):
            for ancestor in list(source.parents)[:3]:
                for f in ancestor.iterdir():
                    if f.name.upper().startswith(("LICENSE","LICENCE","COPYING","NOTICE")):add(f)
                if files:break
        names=[]
        for filename,f in sorted(files.items()):
            if copy_notice(f,out/"cargo"/name/filename):names.append(filename)
        rows.append({"name":p["name"],"version":p["version"],"license":p.get("license"),"repository":p.get("repository"),"source":p.get("source"),"notices":names,"notice_review_required":not names})
    goroot=Path(run(["go","env","GOROOT"]).strip())
    if not copy_notice(goroot/"LICENSE",out/"go/LICENSE"):raise ValueError("Go runtime license missing")
    copy_notice(goroot/"PATENTS",out/"go/PATENTS")
    rustroot=Path(run(["rustc","--print","sysroot"]).strip())
    rustnotices=[]
    for f in ["LICENSE-APACHE","LICENSE-MIT","COPYRIGHT","LICENSE"]:
        for directory in [rustroot,rustroot/"share/doc/rust",rustroot/"share/doc/rust/html"]:
            if copy_notice(directory/f,out/"rust"/f):rustnotices.append(f);break
    meta={"platform":platform,"target":target,"rust":run(["rustc","--version"]).strip(),"go":run(["go","version"]).strip(),"rust_std_notices":rustnotices,"cargo":sorted(rows,key=lambda x:(x["name"],x["version"])),"review_required":True}
    if platform=="Linux":
        for package in ["libpng-dev","zlib1g-dev"]:
            f=Path("/usr/share/doc")/package/"copyright"
            if not copy_notice(f,out/"system"/(package+"-copyright.txt")):raise ValueError("Linked system library copyright absent: "+package)
        meta["linked_system_packages"]=run(["dpkg-query","-W","libpng-dev","zlib1g-dev"]).splitlines()
    else:
        meta["windows_static_crt"]="MSVC static runtime; owner must confirm applicable Microsoft redistributable terms before public release."
    (out/"LICENSE_INVENTORY.json").write_text(json.dumps(meta,indent=2,ensure_ascii=False),encoding="utf-8")
    print("Native dependency notice inventory",platform,len(rows),"crates;",sum(x["notice_review_required"] for x in rows),"crate notices need manual review before distribution.")
if __name__=="__main__":
    if len(sys.argv)!=4:raise SystemExit("collect_native_licenses.py CARGO_TOML OUTPUT PLATFORM")
    main(Path(sys.argv[1]),Path(sys.argv[2]),sys.argv[3])
