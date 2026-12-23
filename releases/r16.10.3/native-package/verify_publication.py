#!/usr/bin/env python3
"""Read-only pinned artifact + Ed25519 verification; explicit publish command separately guarded."""
import base64, hashlib, importlib.util, json, os, re, subprocess, sys, tempfile, time, urllib.error, urllib.parse, urllib.request, zipfile
from pathlib import Path
REPO="hutoczky/GamesTech-Professional-HU"
RUN=51203513416
HEAD="a5ff8241c191c6eaa99e0172b06a79f5588c0be3"
CANDIDATE="daa194a32d5753b9602a5a41f56083651a4ea8b0"
WORKFLOW=".github/workflows/hu-r16103-manual-prepare.yml"
ART_NAME="r16103-PRODUCTION-CANDIDATE-NOT-PUBLISHED"
ART_ID=17608614372
ART_DIGEST="sha256:3c7fd4423df7eaf7153d7b5d235637346a3e89cc13bfbc23f46789592afbf04a"
ART_SIZE=202010280
RUN_ATTEMPT=1
PRODUCTION_KEY="cf8439964a87d7e410ad8aafa64b18e4900dd3bd558ea93bf67d64e0d6d7d219"
ZIP_NAME="GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX.zip"
TAG="gamestech-hu-r16.10.3"
ORIGIN="https://gamestech-hu-auth.solidguppy512.chatgpt.site"
JOBS=["owner-preflight","signer-fixture","native-tests (ubuntu-latest)","native-tests (windows-latest)","prepare","smoke (ubuntu-latest)","smoke (windows-latest)","assemble","exact-zip-clean-retest (ubuntu-latest)","exact-zip-clean-retest (windows-latest)"]
SKIPPED=["protected-staged-signer","verify-signed-with-actual-binaries (ubuntu-latest)","verify-signed-with-actual-binaries (windows-latest)","verify-signed-with-actual-binaries"]
FIXTURE_KEY="ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c"
# Exact reviewed live synthetic device-grant evidence; publication cannot accept other proofs.
APPROVAL_SHA256="284fde691a2cea46b563a3757a3df20ee7bb600a733fefd06012b08add5e0051"
SIGNED_ENVELOPE_SHA256="58d10b542f3ec22e643692e09ac8a04141e908fec88992e5faed5c6a786fc5d3"
API="https://api.github.com/repos/"+REPO
HEX=lambda s,n:isinstance(s,str) and re.fullmatch(r"[a-f0-9]{"+str(n)+"}",s) is not None
def must(ok,label):
    if not ok: raise ValueError(label)
def digest(path):
    with open(path,"rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def sha(b):return hashlib.sha256(b).hexdigest()
def load_json(b):
    def pairs(xs):
        d={}
        for k,v in xs:
            must(k not in d,"duplicate JSON key");d[k]=v
        return d
    return json.loads(b,object_pairs_hook=pairs)
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*args,**kwargs):return None
OPEN=urllib.request.build_opener(NoRedirect())
def api(path,missing=False):
    token=os.environ.get("GH_TOKEN","");must(token,"Missing GitHub scoped job token")
    req=urllib.request.Request(API+path,headers={"Accept":"application/vnd.github+json","Authorization":"Bearer "+token,"User-Agent":"GamesTech-HU-Pinned-Verify","X-GitHub-Api-Version":"2022-11-28","Cache-Control":"no-cache"})
    try:
        with OPEN.open(req,timeout=30) as r:
            data=r.read(2*1024*1024+1);must(r.status==200 and len(data)<=2*1024*1024,"API response");return load_json(data)
    except urllib.error.HTTPError as e:
        if missing and e.code==404:return None
        raise
def cfg():
    key=os.environ.get("GAMESTECH_UPDATE_PUBLIC_KEY_HEX","")
    must(key==PRODUCTION_KEY and key!=FIXTURE_KEY,"Exact production public key mismatch")
    return {"version":"2.0.34-r16.10-3-native-rust","sequence":3,"public_key_hex":key,"auth_origin":ORIGIN}
def evidence():
    return {"run_id":RUN,"run_attempt":RUN_ATTEMPT,"head_sha":HEAD,"artifact_id":ART_ID,"artifact_digest":ART_DIGEST,"artifact_size":ART_SIZE}
def check_metadata(e,run,jobs,arts):
    must(run["id"]==RUN and run["run_attempt"]==e["run_attempt"] and run["head_sha"]==HEAD and run["head_branch"]=="main" and run["path"]==WORKFLOW and run["event"]=="workflow_dispatch" and run["actor"]["login"]==run["triggering_actor"]["login"]=="hutoczky" and run["status"]=="completed" and run["conclusion"]=="success","Pinned source run not owner/main/success")
    js=jobs["jobs"];must(jobs["total_count"]==len(js)<=100,"Job inventory incomplete")
    for name in JOBS:
        entries=[j for j in js if j["name"]==name]
        must(len(entries)==1 and entries[0]["status"]=="completed" and entries[0]["conclusion"]=="success","Required source job failed: "+name)
    for name in SKIPPED:
        entries=[j for j in js if j["name"]==name]
        must(not entries or len(entries)==1 and entries[0]["conclusion"]=="skipped","Source run must be verify-only")
    must(all(j["name"] in JOBS+SKIPPED for j in js),"Unexpected source job")
    aa=arts["artifacts"];must(arts["total_count"]==len(aa)<=100,"Artifact inventory incomplete")
    a=[a for a in aa if a["name"]==ART_NAME];must(len(a)==1,"Artifact missing/ambiguous")
    a=a[0];must(a["id"]==e["artifact_id"] and a["digest"]==e["artifact_digest"] and a["size_in_bytes"]==e["artifact_size"] and a["expired"] is False,"Pinned artifact metadata mismatch")
    must(1<=e["run_attempt"]<=100 and e["artifact_id"]>0 and e["artifact_digest"].startswith("sha256:") and HEX(e["artifact_digest"][7:],64) and 0<e["artifact_size"]<=3*1024**3,"Invalid evidence parameters")
def artifact_get(e,out):
    base=f"/actions/runs/{RUN}"
    check_metadata(e,api(base),api(base+f"/attempts/{e['run_attempt']}/jobs?per_page=100"),api(base+"/artifacts?per_page=100"))
    req=urllib.request.Request(API+f"/actions/artifacts/{e['artifact_id']}/zip",headers={"Authorization":"Bearer "+os.environ["GH_TOKEN"],"Accept":"application/vnd.github+json","User-Agent":"GamesTech-HU-Pinned-Verify","X-GitHub-Api-Version":"2022-11-28"})
    try:
        with OPEN.open(req,timeout=30):raise ValueError("Artifact endpoint did not redirect")
    except urllib.error.HTTPError as x:
        must(x.code==302,"Artifact API redirect refused")
        url=x.headers["Location"]
    u=urllib.parse.urlsplit(url)
    # A GitHub-issued signed storage URL is fetched WITHOUT GitHub Authorization.
    host=u.hostname or ""
    must(u.scheme=="https" and u.username is None and u.password is None and u.port in (None,443) and host.endswith((".blob.core.windows.net",".actions.githubusercontent.com",".githubusercontent.com")),"Untrusted artifact storage host")
    p=out/"action-artifact.zip"
    with OPEN.open(urllib.request.Request(url,headers={"User-Agent":"GamesTech-HU-Pinned-Verify"}),timeout=120) as r,p.open("xb") as f:
        n=0
        while b:=r.read(1024*1024):
            n+=len(b);must(n<=e["artifact_size"],"Artifact size exceeded");f.write(b)
    must(n==e["artifact_size"] and digest(p)==e["artifact_digest"][7:],"Downloaded artifact digest/size mismatch")
    with zipfile.ZipFile(p) as z:
        must(sorted(z.namelist())==sorted([ZIP_NAME,ZIP_NAME+".sha256"]),"Unexpected artifact members")
        for name in (ZIP_NAME,ZIP_NAME+".sha256"):
            i=z.getinfo(name);must(0<i.file_size<=(2*1024**3 if name==ZIP_NAME else 512),"Artifact inner size")
            with z.open(i) as src,(out/name).open("xb") as dest:
                while b:=src.read(1024*1024):dest.write(b)
    must((out/(ZIP_NAME+".sha256")).read_text().split()==[digest(out/ZIP_NAME),ZIP_NAME],"Source sidecar mismatch")
    p.unlink()
def read_envelope(raw,c,asset,now):
    must(len(raw)<=8192,"Envelope too large")
    obj=load_json(raw);must(set(obj)=={"signed","signature"},"Envelope fields")
    payload=base64.b64decode(obj["signed"],validate=True);sig=base64.b64decode(obj["signature"],validate=True)
    must(len(sig)==64 and len(payload)<=4096,"Envelope signature/payload size")
    m=load_json(payload);must(set(m)=={"schema","channel","sequence","version","issued_at","expires_at","published","auth_required","asset"},"Manifest fields")
    must(type(m["schema"]) is int and m["schema"]==1 and m["channel"]=="stable" and type(m["sequence"]) is int and m["sequence"]==3 and m["version"]==c["version"] and m["published"] is True and m["auth_required"] is True and m["asset"]==asset,"Manifest/ZIP identity mismatch")
    i,x=m["issued_at"],m["expires_at"];must(type(i) is int and type(x) is int and i<=now+60 and now<x<=i+14*86400,"Manifest time")
    with tempfile.TemporaryDirectory() as d:
        p=Path(d);(p/"key").write_bytes(bytes.fromhex("302a300506032b6570032100"+c["public_key_hex"]));(p/"message").write_bytes(b"GAMESTECH-HU-UPDATE-v1\0"+payload);(p/"sig").write_bytes(sig)
        subprocess.run(["openssl","pkeyutl","-verify","-rawin","-pubin","-keyform","DER","-inkey",str(p/"key"),"-in",str(p/"message"),"-sigfile",str(p/"sig")],check=True,capture_output=True)
    return m
def module(path):
    spec=importlib.util.spec_from_file_location("verified_release",path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
def verify(archive,raw,c,source):
    asset=module(source).verify_zip(archive,c)
    return read_envelope(raw,c,asset,int(time.time()))
def guard_owner():
    must(os.environ.get("GITHUB_ACTOR")==os.environ.get("GITHUB_TRIGGERING_ACTOR")=="hutoczky" and os.environ.get("GITHUB_REPOSITORY")==REPO and os.environ.get("GITHUB_REF")=="refs/heads/main" and os.environ.get("GITHUB_EVENT_NAME")=="workflow_dispatch","Owner/main/manual required")
def capability(c):
    req=urllib.request.Request(ORIGIN+"/v1/hub/update/capabilities",headers={"Accept":"application/json","Cache-Control":"no-store"})
    with OPEN.open(req,timeout=15) as r:
        v=load_json(r.read(32769));must(r.status==200 and r.geturl()==req.full_url,"Live auth origin mismatch")
    must(v=={"schema":1,"channel":"stable","protocol":"device-code-v1","scope":"hub:update:download","public_key_hex":c["public_key_hex"],"release_ready":True,"sequence":3},"Live sequence/key not ready")
def proof_check(raw,e,manifest_hash,asset_hash,now,approved_sha):
    must(HEX(approved_sha,64) and sha(raw)==approved_sha,"Owner-reviewed live proof hash missing/mismatch")
    p=load_json(raw)
    expected={"schema":1,"auth_origin":ORIGIN,"sequence":3,"manifest_sha256":manifest_hash,"asset_sha256":asset_hash,
              "approved":True,"wrong_account_or_scope_denied":True,"grant_once":True,"grant_replay_denied":True,"capability_release_ready":True,
              "run_id":RUN,"run_attempt":e["run_attempt"],"artifact_id":e["artifact_id"],"artifact_digest":e["artifact_digest"]}
    must(set(p)==set(expected)|{"tested_at"} and all(type(p[k]) is type(v) and p[k]==v for k,v in expected.items()),"Live proof bindings/denials mismatch")
    must(type(p["tested_at"]) is int and now-86400<=p["tested_at"]<=now+60,"Live proof stale")
def publish(out,source,proof):
    guard_owner();e=evidence();c=cfg();raw=(out/"staged-signed.json").read_bytes()
    m=verify(out/ZIP_NAME,raw,c,source)
    proof_check(proof.read_bytes(),e,sha(raw),m["asset"]["sha256"],int(time.time()),APPROVAL_SHA256)
    capability(c)
    must(api("/releases/tags/"+TAG,missing=True) is None and api("/git/ref/tags/"+TAG,missing=True) is None,"Existing release/tag; no replacement")
    existing=api("/releases?per_page=100");must(isinstance(existing,list) and not any(r.get("tag_name")==TAG for r in existing),"Existing release/draft; no replacement")
    def gh(*args):return subprocess.run(["gh",*args,"--repo",REPO],check=True,capture_output=True)
    gh("release","create",TAG,"--draft","--target",CANDIDATE,"--title","GamesTech HU Professional HUB R16.10.3","--notes","R16.10.3 – egységes natív Windows/Linux magyarító HUB. Grafikus Frissítés gomb, hitelesített frissítési csomag, visszaállítás, 15 egységes játékprofil; siker esetén: Fordítás telepítve. Külön Python/Rust/C++ futtatókörnyezet telepítése nem szükséges. Elite Dangerous külön kivétel: meglévő beépített futtatókörnyezet; Windows CP1250 és UTF-8 támogatott, CP1252 alatt a modul biztonságosan letilt, tényleges Elite játékbeli teszt még nem igazolt. A korábbi működő R16.10.2 kiadás megmarad.")
    gh("release","upload",TAG,str(out/ZIP_NAME))
    matches=[r for r in api("/releases?per_page=100") if r.get("tag_name")==TAG]
    must(len(matches)==1,"New draft not found uniquely")
    release=api("/releases/"+str(matches[0]["id"]))
    must(release["draft"] is True and release["tag_name"]==TAG and release["target_commitish"]==CANDIDATE and len(release["assets"])==1,"Draft identity mismatch")
    a=release["assets"][0];must(a["name"]==ZIP_NAME and a["state"]=="uploaded" and a["digest"]=="sha256:"+m["asset"]["sha256"] and a["size"]==m["asset"]["size"],"Draft uploaded asset digest mismatch")
    capability(c)
    gh("release","edit",TAG,"--draft=false")
    release=api("/releases/tags/"+TAG);must(release["draft"] is False and release["assets"][0]["digest"]==a["digest"],"Public release verification")
    print("PASS exact public asset digest; website pointer untouched")
def selftest(source):
    mod=module(source)
    with tempfile.TemporaryDirectory() as d:
        p=Path(d)/"fixture";mod.self_test(p)
        key=(p/"fixture-public-key.txt").read_text();c={"version":"2.0.34-r16.10-3-native-rust","sequence":3,"public_key_hex":key,"auth_origin":"https://fixture.invalid"}
        raw=(p/"fixture-signed.json").read_bytes();m=verify(p/"fixture.zip",raw,c,source)
        bad=json.loads(raw);sig=bytearray(base64.b64decode(bad["signature"]));sig[0]^=1;bad["signature"]=base64.b64encode(sig).decode()
        try:verify(p/"fixture.zip",json.dumps(bad).encode(),c,source)
        except (ValueError,subprocess.CalledProcessError):pass
        else:raise AssertionError("Tampered signature accepted")
        e={"run_id":RUN,"run_attempt":1,"artifact_id":123,"artifact_digest":"sha256:"+"a"*64,"artifact_size":100,"head_sha":HEAD}
        r={"id":RUN,"run_attempt":1,"head_sha":HEAD,"head_branch":"main","path":WORKFLOW,"event":"workflow_dispatch","actor":{"login":"hutoczky"},"triggering_actor":{"login":"hutoczky"},"status":"completed","conclusion":"success"}
        j={"jobs":[{"name":n,"status":"completed","conclusion":"success"} for n in JOBS],"total_count":len(JOBS)}
        a={"artifacts":[{"id":123,"name":ART_NAME,"digest":e["artifact_digest"],"expired":False,"size_in_bytes":100}],"total_count":1}
        check_metadata(e,r,j,a)
        try:check_metadata(e,dict(r,head_sha="b"*40),j,a)
        except ValueError:pass
        else:raise AssertionError("Wrong run accepted")
        fake={"schema":1,"auth_origin":ORIGIN,"sequence":3,"manifest_sha256":sha(raw),"asset_sha256":m["asset"]["sha256"],"approved":True,"wrong_account_or_scope_denied":True,"grant_once":True,"grant_replay_denied":True,"capability_release_ready":True,"run_id":RUN,"run_attempt":1,"artifact_id":123,"artifact_digest":e["artifact_digest"],"tested_at":int(time.time())}
        b=json.dumps(fake).encode();proof_check(b,e,sha(raw),m["asset"]["sha256"],int(time.time()),sha(b))
        try:proof_check(b,e,sha(raw),m["asset"]["sha256"],int(time.time()),None)
        except ValueError:pass
        else:raise AssertionError("Unpinned proof accepted")
        print("PASS source-run/artifact metadata, exact ZIP/tree/signature and pinned proof denial (synthetic only)")
if __name__=="__main__":
    try:
        command=sys.argv[1];source=Path(sys.argv[2])
        if command=="self-test":selftest(source)
        elif command=="fetch-verify":
            guard_owner();out=Path(sys.argv[3]);out.mkdir()
            raw=base64.b64decode(os.environ["ENVELOPE_B64"],validate=True)
            must(os.environ["ENVELOPE_SHA256"]==SIGNED_ENVELOPE_SHA256 and sha(raw)==SIGNED_ENVELOPE_SHA256,"Signed envelope hash mismatch")
            artifact_get(evidence(),out);verify(out/ZIP_NAME,raw,cfg(),source);(out/"staged-signed.json").write_bytes(raw)
            print("PASS pinned source run/artifact, exact ZIP/tree and signed envelope")
        elif command=="publish":publish(Path(sys.argv[3]),source,Path(sys.argv[4]))
        else:raise ValueError("Unknown command")
    except Exception as e:
        # HTTP errors may carry signed storage URLs; do not print their arguments.
        print("Publication gate rejected: "+type(e).__name__,file=sys.stderr);sys.exit(1)
