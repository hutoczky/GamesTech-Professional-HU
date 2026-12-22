#!/usr/bin/env python3
"""CI-only production configuration, capability and staged signing. No release API or publication."""
import base64, hashlib, io, json, os, re, stat, subprocess, sys, tempfile, time, urllib.error, urllib.parse, urllib.request, zipfile
from pathlib import Path
VERSION="2.0.34-r16.10-3-native-rust"
ROOT="GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX"
LINUX="GamesTech_HU_Professional_Hub_V2.0.34_Linux"
WINDOWS="GamesTech_HU_Professional_Hub_V2.0.34_Windows_x64.exe"
ASSET="GamesTech_HU_Professional_HUB_R16.10.3_WINDOWS_LINUX.zip"
URL="https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.3/"+ASSET
DOMAIN=b"GAMESTECH-HU-UPDATE-v1\0"
DER_PRIVATE=bytes.fromhex("302e020100300506032b657004220420")
DER_PUBLIC=bytes.fromhex("302a300506032b6570032100")
FIXTURE_SEED=bytes([7])*32
def h(b):return hashlib.sha256(b).hexdigest()
def config():
    key=os.environ.get("GAMESTECH_UPDATE_PUBLIC_KEY_HEX","")
    raw=os.environ.get("GAMESTECH_UPDATE_AUTH_ORIGIN","")
    if not re.fullmatch(r"[a-f0-9]{64}",key) or key=="0"*64:raise ValueError("Missing or invalid production public key")
    origin=urllib.parse.urlsplit(raw)
    if origin.scheme!="https" or origin.netloc!=origin.hostname or not origin.hostname or not re.fullmatch(r"[a-z0-9](?:[a-z0-9.-]*[a-z0-9])?",origin.hostname) or "." not in origin.hostname or origin.path or origin.query or origin.fragment or origin.hostname.endswith((".invalid",".localhost",".test",".example")):raise ValueError("Missing or invalid central HTTPS origin (exact origin, no slash)")
    if origin.hostname.endswith(".chatgpt.site") and raw!="https://gamestech-hu-auth.solidguppy512.chatgpt.site":raise ValueError("Unapproved managed authentication origin")
    seq=os.environ.get("GAMESTECH_UPDATE_CURRENT_SEQUENCE","")
    ver=os.environ.get("GAMESTECH_UPDATE_CURRENT_VERSION","")
    if seq!="3" or ver!=VERSION:raise ValueError("R16.10.3 needs exact new stable version/sequence 3")
    return {"version":ver,"sequence":int(seq),"public_key_hex":key,"auth_origin":raw}
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*args,**kwargs):return None
def check_capability(cfg):
    opener=urllib.request.build_opener(NoRedirect())
    req=urllib.request.Request(cfg["auth_origin"]+"/v1/hub/update/capabilities",headers={"Accept":"application/json","Cache-Control":"no-store"})
    with opener.open(req,timeout=15) as response:
        if response.status!=200 or response.geturl()!=req.full_url:raise ValueError("Central auth origin not verified")
        data=response.read(32769)
    if len(data)>32768:raise ValueError("Oversized capability response")
    validate_capability(cfg,json.loads(data))
def validate_capability(cfg,v):
    if set(v)!={"schema","channel","protocol","scope","public_key_hex","release_ready","sequence"} or v["schema"]!=1 or v["channel"]!="stable" or v["protocol"]!="device-code-v1" or v["scope"]!="hub:update:download" or v["public_key_hex"]!=cfg["public_key_hex"] or type(v["release_ready"]) is not bool:raise ValueError("Live auth/publisher key binding mismatch")
    seq=v["sequence"]
    if v["release_ready"]:
        if type(seq) is not int or not 1<=seq<cfg["sequence"]:raise ValueError("Same/newer signed release already exists; no re-sign")
    elif seq is not None:raise ValueError("Invalid unconfigured release binding")
def verify_zip(path,cfg):
    if not 0<path.stat().st_size<=2*1024**3:raise ValueError("Archive size")
    with path.open("rb") as f:archive_sha=hashlib.file_digest(f,"sha256").hexdigest()
    found={};fold=set();total=0
    with zipfile.ZipFile(path) as z:
        if not 0<len(z.infolist())<=50000:raise ValueError("Archive entries")
        for i in z.infolist():
            parts=i.filename.split("/")
            if len(parts)<2 or parts[0]!=ROOT or any(not p or p in (".","..") or p.endswith(("."," ")) or any(ord(c)<32 or c in '\\:<>|?*"' for c in p) or p.split(".")[0].upper() in {"CON","PRN","AUX","NUL",*("COM"+str(j) for j in range(1,10)),*("LPT"+str(j) for j in range(1,10))} for p in parts):raise ValueError("Unsafe path")
            rel="/".join(parts[1:])
            if rel.casefold() in fold or i.is_dir() or stat.S_IFMT(i.external_attr>>16)!=stat.S_IFREG or ((i.external_attr>>16)&0o7000):raise ValueError("Case collision, link or unsafe file mode")
            fold.add(rel.casefold());total+=i.file_size
            if total>4*1024**3:raise ValueError("Unpacked limit")
            with z.open(i) as f:found[rel]=hashlib.file_digest(f,"sha256").hexdigest()
        sums=z.read(ROOT+"/SHA256SUMS.txt")
        if len(sums)>10*1024**2:raise ValueError("Oversized inventory")
        expected={}
        for line in sums.decode("utf-8").splitlines():
            sha,rel=line.split("  ",1)
            if not re.fullmatch("[a-f0-9]{64}",sha) or rel in expected or rel=="SHA256SUMS.txt":raise ValueError("Inventory duplicate or invalid hash")
            expected[rel]=sha
        found.pop("SHA256SUMS.txt")
        if expected!=found:raise ValueError("Inventory file/digest mismatch")
        if not {LINUX,WINDOWS,"gamestech-hu-native","gamestech-hu-native.exe","bundle.zip"}.issubset(found):raise ValueError("Missing platform entry")
        if not ((z.getinfo(ROOT+"/"+LINUX).external_attr>>16)&0o111) or not ((z.getinfo(ROOT+"/gamestech-hu-native").external_attr>>16)&0o111):raise ValueError("Linux executable mode missing")
        m=json.loads(z.read(ROOT+"/release_manifest.json"))
        if any(m.get(k)!=v for k,v in cfg.items()) or m.get("release_blocked") is not False or m.get("production_update_ready") is not True or m.get("system_python_required") is not False or m.get("python_free") is not False or m.get("bundle_sha256")!=found["bundle.zip"] or m.get("elite_windows_supported_codepages")!=[1250,65001] or m.get("elite_windows_actual_gameplay_verified") is not False:raise ValueError("Exact production identity/limitations mismatch")
    return {"url":URL,"sha256":archive_sha,"tree_sha256":h(sums),"size":path.stat().st_size,"unpacked_size":total,"archive_root":ROOT,"launcher_linux":LINUX,"launcher_windows":WINDOWS}
def run_openssl(args,key):
    # The key is piped directly to OpenSSL, never written to disk, passed as
    # argument, or inherited in its process environment.
    return subprocess.run(["openssl",*args],input=key,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True,env={k:v for k,v in os.environ.items() if not k.startswith("GAMESTECH_SIGNING_")}).stdout
def pub(seed):
    return run_openssl(["pkey","-inform","DER","-pubout","-outform","DER"],DER_PRIVATE+seed)
def envelope(asset,cfg,seed,issued):
    if len(seed)!=32 or pub(seed)!=DER_PUBLIC+bytes.fromhex(cfg["public_key_hex"]):raise ValueError("Signer does not match pinned production public key")
    payload=json.dumps({"schema":1,"channel":"stable","sequence":cfg["sequence"],"version":cfg["version"],"issued_at":issued,"expires_at":issued+14*86400,"published":True,"auth_required":True,"asset":asset},separators=(",",":"),ensure_ascii=True).encode()
    with tempfile.TemporaryDirectory() as d:
        msg=Path(d)/"message";sig=Path(d)/"signature";msg.write_bytes(DOMAIN+payload)
        signature=run_openssl(["pkeyutl","-sign","-rawin","-keyform","DER","-inkey","/dev/stdin","-in",str(msg)],DER_PRIVATE+seed)
        if len(signature)!=64:raise ValueError("Invalid signer result")
        sig.write_bytes(signature)
        run_openssl(["pkeyutl","-verify","-rawin","-pubin","-keyform","DER","-inkey","/dev/stdin","-in",str(msg),"-sigfile",str(sig)],DER_PUBLIC+bytes.fromhex(cfg["public_key_hex"]))
    return json.dumps({"signed":base64.b64encode(payload).decode("ascii"),"signature":base64.b64encode(signature).decode("ascii")},separators=(",",":")).encode()
def self_test(output=None):
    key=pub(FIXTURE_SEED)[-32:].hex()
    cfg={"version":VERSION,"sequence":3,"public_key_hex":key,"auth_origin":"https://fixture.invalid"}
    v={"schema":1,"channel":"stable","protocol":"device-code-v1","scope":"hub:update:download","public_key_hex":key,"release_ready":False,"sequence":None}
    validate_capability(cfg,v)
    for bad in [dict(v,public_key_hex="0"*64),dict(v,release_ready=True,sequence=3),dict(v,sequence=3)]:
        try:validate_capability(cfg,bad)
        except ValueError:pass
        else:raise AssertionError("Invalid capability accepted")
    with tempfile.TemporaryDirectory() as d:
        path=Path(d)/"fixture.zip"
        data={LINUX:b"linux",WINDOWS:b"win","gamestech-hu-native":b"native","gamestech-hu-native.exe":b"native-win","bundle.zip":b"fixture"}
        data["release_manifest.json"]=json.dumps(dict(cfg,release_blocked=False,production_update_ready=True,system_python_required=False,python_free=False,bundle_sha256=h(data["bundle.zip"]),elite_windows_supported_codepages=[1250,65001],elite_windows_actual_gameplay_verified=False)).encode()
        data["SHA256SUMS.txt"]="".join(h(b)+"  "+n+"\n" for n,b in sorted(data.items())).encode()
        def write_zip(extra=False):
            with zipfile.ZipFile(path,"w") as z:
                for n,b in data.items():
                    i=zipfile.ZipInfo(ROOT+"/"+n);i.create_system=3;i.external_attr=(stat.S_IFREG|0o755)<<16;z.writestr(i,b)
                if extra:
                    i=zipfile.ZipInfo(ROOT+"/BUNDLE.ZIP");i.create_system=3;i.external_attr=(stat.S_IFREG|0o644)<<16;z.writestr(i,b"wrong")
        write_zip()
        asset=verify_zip(path,cfg)
        signed=envelope(asset,cfg,FIXTURE_SEED,2000000000)
        assert json.loads(base64.b64decode(json.loads(signed)["signed"]))["asset"]==asset
        try:envelope(asset,cfg,bytes([8])*32,2000000000)
        except ValueError:pass
        else:raise AssertionError("Wrong signing key accepted")
        if output is not None:
            output.mkdir(parents=True,exist_ok=False)
            (output/"fixture.zip").write_bytes(path.read_bytes())
            (output/"fixture-signed.json").write_bytes(envelope(asset,cfg,FIXTURE_SEED,int(time.time())))
            (output/"fixture-public-key.txt").write_text(key,encoding="ascii")
        write_zip(True)
        try:verify_zip(path,cfg)
        except ValueError:pass
        else:raise AssertionError("Case-collision archive accepted")
    print("PASS fixture-only staged signing, exact ZIP/tree inventory, wrong key and unsafe archive fail closed. No production key or service used.")
def main():
    if sys.argv[1:]==["self-test"]:self_test();return
    if len(sys.argv)==3 and sys.argv[1]=="fixture-artifact":self_test(Path(sys.argv[2]));return
    cfg=config()
    if sys.argv[1:]==["preflight"]:
        if cfg["public_key_hex"]==pub(FIXTURE_SEED)[-32:].hex():raise ValueError("Fixture key forbidden in production")
        check_capability(cfg)
        print("PASS live HTTPS central auth capabilities and public key binding. This is not a registered-grant proof.")
        return
    if len(sys.argv)==4 and sys.argv[1]=="sign":
        if cfg["public_key_hex"]==pub(FIXTURE_SEED)[-32:].hex():raise ValueError("Fixture key forbidden in production")
        check_capability(cfg)
        if os.environ.get("GAMESTECH_RELEASE_MODE")!="production" or os.environ.get("GAMESTECH_SIGNING_APPROVED")!="yes":raise ValueError("Protected signing approval missing")
        seed=bytes.fromhex(os.environ.pop("GAMESTECH_SIGNING_SEED_HEX",""))
        issued=int(os.environ.get("GAMESTECH_SIGNING_ISSUED_AT","0"))
        if not int(time.time())-86400 <= issued <= int(time.time())+60:raise ValueError("Owner-reviewed issuance timestamp required")
        asset=verify_zip(Path(sys.argv[2]),cfg)
        raw=envelope(asset,cfg,seed,issued)
        del seed
        with Path(sys.argv[3]).open("xb") as f:f.write(raw)
        print("PASS staged signed manifest. NOT published. Registered device-grant proof and separate publication review still required.")
        return
    raise ValueError("Unknown command")
if __name__=="__main__":
    try:main()
    except Exception as e:
        # Never output secret-bearing exception arguments or command stderr.
        print("Production preparation rejected: "+type(e).__name__,file=sys.stderr)
        sys.exit(1)
