import base64,zlib,json,hashlib,os,subprocess,tempfile
from pathlib import Path
root=Path(os.environ["GITHUB_WORKSPACE"])
data=json.loads(zlib.decompress(base64.b64decode((root/"tests/r164/windows_candidate_delta.b64").read_text())))
old=data["go"].encode()
def sha(b):return hashlib.sha256(b).hexdigest()
assert sha(old)=="460256dcd44f9bd936fadcb13df1deaf5fcd6a326a15c7d0bb0c0b8d78f35cc7",sha(old)
ops=json.loads(zlib.decompress(base64.b64decode((root/"tests/r165/beamng_recovery_delta.b64").read_text())))
lines=old.decode().splitlines(keepends=True)
parts=[];pos=0
for a,b,v in ops:
    assert pos<=a<=b<=len(lines)
    parts+=lines[pos:a]+[v]
    pos=b
new="".join(parts+lines[pos:]).encode()
assert sha(new)=="5a380eca15b4a15f13670fa552782ba98cbc5548c1987e4d8c745f45a2fda1cb",sha(new)
print("Exact R16.5 backend SHA PASS",flush=True)
with tempfile.TemporaryDirectory(prefix="gt-r165-",dir=os.environ["RUNNER_TEMP"]) as d:
    p=Path(d);bins={}
    for name,code in (("old",old),("new",new)):
        src=p/name;src.mkdir()
        (src/"main.go").write_bytes(code)
        (src/"translated_records.csv").write_bytes(data["fixture"].encode())
        exe=src/"beamng.exe";bins[name]=exe
        subprocess.run(["go","build","-trimpath","-o",str(exe),"main.go"],cwd=src,env=dict(os.environ,CGO_ENABLED="0"),check=True)
    g=p/"BeamNG Árvíz [test]";u=p/"User Ő [test]";u.mkdir()
    src=g/"locales/translations/en-US";src.mkdir(parents=True);(g/"content").mkdir()
    file=src/"main.translation.json";file.write_text('{"engine.welcome":"Hello", /* JSONC */ "engine.other":"Drive",}',encoding="utf-8")
    en=u/"locales/translations/en-US";hu=u/"locales/translations/hu"
    target=hu/"gamestech.translation.json"
    legacy=u/".gamestech-beamng-hu-r164.json";marker=u/".gamestech-beamng-hu-r165.json"
    def run(action,which="new",ok=True):
        r=subprocess.run([str(bins[which]),"--action",action,"--game",str(g),"--user",str(u)],capture_output=True,encoding="utf-8")
        print(action,which,r.returncode,r.stdout,r.stderr,flush=True)
        assert (r.returncode==0)==ok
    count=0
    def check(name,value):
        global count
        assert value,name
        count+=1
        print("PASS",name,flush=True)
    before=file.read_bytes()
    run("install","old");check("legacy installed",legacy.exists() and (en/file.name).exists())
    run("install");check("legacy removed",not legacy.exists() and not list(en.glob("*.json")))
    check("Hungarian catalog",json.loads(target.read_text(encoding="utf-8"))=={"engine.welcome":"Szia","engine.other":"Vezetés"})
    check("original unchanged",file.read_bytes()==before)
    run("install");run("diagnostics")
    file.write_text('{"engine.welcome":"Changed {{name}}","engine.other":"Drive","engine.new":"New feature"}',encoding="utf-8")
    run("install");check("updated keys excluded",json.loads(target.read_text(encoding="utf-8"))=={"engine.other":"Vezetés"})
    check("English overlay absent",not list(en.glob("*.json")))
    foreign=hu/"foreign.json";foreign.write_text("{}",encoding="utf-8")
    run("install",ok=False);run("restore");check("foreign retained",foreign.exists() and not target.exists() and not marker.exists());foreign.unlink()
    run("install");target.write_text("foreign edit",encoding="utf-8");run("restore",ok=False)
    check("changed file retained",target.read_text()=="foreign edit")
    target.unlink();run("restore");check("missing file restored",not marker.exists())
    file.write_bytes(before);run("install","old")
    (en/file.name).unlink();src.rename(src.with_name("en-US-old"));run("restore")
    check("legacy missing file and source restoration",not legacy.exists())
    print("R165_NATIVE_WINDOWS_PASS_COUNT="+str(count),flush=True)
