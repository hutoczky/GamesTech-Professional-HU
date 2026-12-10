import base64,zlib,json,hashlib,zipfile,os,shutil,subprocess
from pathlib import Path
def sha(b):return hashlib.sha256(b).hexdigest()
root=Path(os.environ["RUNNER_TEMP"])
repo=Path(os.environ["GITHUB_WORKSPACE"])
data=json.loads(zlib.decompress(base64.b64decode((repo/"tests/r164/windows_candidate_delta.b64").read_text())))
hub=next((root/"hub-audit").iterdir())
for name,item in data.items():
    if not name.endswith(".ps1"):continue
    p=hub/name
    old=p.read_bytes().decode("utf-8-sig").splitlines(keepends=True)
    parts=[];pos=0
    for a,b,v in item["ops"]:
        assert pos<=a<=b<=len(old)
        parts+=old[pos:a]+[v]
        pos=b
    parts+=old[pos:]
    result=b"\xef\xbb\xbf"+"".join(parts).encode("utf-8")
    assert sha(result)==item["sha"],name
    if name=="GamesTech_HU_Windows_UI.ps1":
        result=result.replace(b"$script:duneIconNotice.SetBounds(405,524,165,26)",b"$script:duneIconNotice.SetBounds(402,524,190,26)\n  $script:duneNotice.SetBounds(410,365,560,94)")
        assert sha(result)=="9839349ba1453639a9f6fad0f4f13fe8ffe5d61c8d0367bd389bd12891b7eec1", "final UI SHA mismatch"
    p.write_bytes(result)
    print("Exact source SHA PASS:",name)
src=root/"beamng-go-src"
src.mkdir()
go=data["go"].encode()
assert sha(go)==data["go_sha"]
(src/"main.go").write_bytes(go)
(src/"translated_records.csv").write_bytes(data["fixture"].encode())
env=dict(os.environ,CGO_ENABLED="0",GOOS="windows",GOARCH="amd64")
subprocess.run(["go","build","-trimpath","-ldflags=-s -w","-o",str(src/"beamng_windows.exe"),"main.go"],cwd=src,env=env,check=True)
# Real candidate scripts and backend source; test-only two-record data, not a release.
# Use existing assets as placeholders in the GUI construction fixture.
shutil.copyfile(hub/"assets/selector.png",hub/"assets/beamng.png")
shutil.copyfile(hub/"assets/thumb_mainseq.png",hub/"assets/thumb_beamng.png")
bundle=hub/"bundle.zip";new=bundle.with_suffix(".tmp")
with zipfile.ZipFile(bundle) as old,zipfile.ZipFile(new,"w",compression=zipfile.ZIP_DEFLATED) as z:
    for i in old.infolist():
        b=old.read(i)
        if i.filename in ("elite/backend_windows.ps1","subtlc/sub2_ui_windows.ps1") and not b.startswith(b"\xef\xbb\xbf"):b=b"\xef\xbb\xbf"+b
        z.writestr(i,b)
    z.write(src/"beamng_windows.exe","beamng/beamng_windows.exe")
os.replace(new,bundle)
audit=(repo/"scripts/windows_hub_audit.ps1").read_text(encoding="utf-8-sig")
needle=" @{Id='mainseq';"
i=audit.index(needle)
j=audit.index("\n)",i)
audit=audit[:j]+",\n @{Id='beamng';AppId='284160';Name='BeamNG.drive';Marker='locales\\translations\\en-US';File=@('locales\\translations\\en-US\\main.translation.json','content\\fixture')}"+audit[j:]
audit=audit.replace("$script:games.Count -ne 14","$script:games.Count -ne 15").replace("$script:cards.Count -ne 14","$script:cards.Count -ne 15").replace("WinForms construction and 14 selections","WinForms construction and 15 selections")
(root/"audit-r164.ps1").write_bytes(b"\xef\xbb\xbf"+audit.encode())
print("Candidate Windows code source reconstructed and verified, synthetic BeamNG data only.")
