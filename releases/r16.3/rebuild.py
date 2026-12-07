#!/usr/bin/env python3
# Reconstruct the verified R16.3 ZIP from the exact published R16.2 ZIP.
import base64, copy, hashlib, io, json, struct, sys, zipfile, zlib
from pathlib import Path
BASE_SHA = '8b5d6070fe50c92a3b26d6f84a92ae67ad31d37b35bf989e402d444f8c09ec89'
TARGET_SHA = '7b4e32da27b28ec7c9a841b130f3c6f7c9521a11067f07821b9d38a18bcfb04a'
TARGET_SIZE = 194382257
ROOT = 'GamesTech_HU_PROFESSIONAL_UNIFIED_HUB_R16.3_SUBNAUTICA2_IOSTORE_TEST_WINDOWS_LINUX/'

def sha(data): return hashlib.sha256(data).hexdigest()
def raw(z, info):
    z.fp.seek(info.header_offset)
    head = z.fp.read(30)
    n, e = struct.unpack_from('<HH', head, 26)
    z.fp.seek(n + e, 1)
    return z.fp.read(info.compress_size)

def patch(data, ops):
    parts, last = [], 0
    for a,b,v in ops:
        if not last <= a <= b <= len(data): raise ValueError('bad delta')
        parts += [data[last:a], base64.b64decode(v, validate=True)]
        last = b
    parts.append(data[last:]); return b''.join(parts)

def archive(old, prefix, edits, recompress, additions, out, order=None):
    def key(info): return info.filename.split('/',1)[1] if prefix else info.filename
    files = {key(i): i for i in old.infolist()}
    hashes = {}
    with zipfile.ZipFile(out, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        def write(name, info, data, compressed):
            info=copy.copy(info)
            info.filename=prefix+name; info.orig_filename=info.filename
            info.header_offset=z.fp.tell()
            info.CRC=zlib.crc32(data)&0xffffffff
            info.file_size=len(data); info.compress_size=len(compressed)
            assert not (info.flag_bits & 8)
            z.fp.write(info.FileHeader(False)); z.fp.write(compressed)
            z.filelist.append(info); z.NameToInfo[info.filename]=info
            z.start_dir=z.fp.tell(); z._didModify=True
        for name in order or list(files)+list(additions):
            if name in files:
                info=files[name]; data=old.read(info)
                if name in edits: data=patch(data,edits[name])
                if name in recompress: data=recompress[name](data)
                if name=='SHA256SUMS.txt' and prefix:
                    for new,content in additions.items(): hashes[new]=sha(content)
                    data=''.join(f'{hashes[k]}  {k}\n' for k in sorted(hashes)).encode()
                if name in edits or name in recompress or (name=='SHA256SUMS.txt' and prefix):
                    c=zlib.compressobj(6,zlib.DEFLATED,-15); compressed=c.compress(data)+c.flush() if info.compress_type==8 else data
                else: compressed=raw(old,info)
            else:
                data=additions[name]; info=zipfile.ZipInfo(prefix+name,(2026,12,7,17,57,48)); info.compress_type=8;info.create_system=3;info.external_attr=25165824
                c=zlib.compressobj(6,zlib.DEFLATED,-15); compressed=c.compress(data)+c.flush()
            write(name,info,data,compressed)
            if name!='SHA256SUMS.txt': hashes[name]=sha(data)

def main():
    old, delta, target = map(Path,sys.argv[1:])
    with old.open('rb') as f: assert hashlib.file_digest(f,'sha256').hexdigest()==BASE_SHA
    assert sha(delta.read_bytes())=='0110fd2ab69e25aaf7634a19326528ace06e3683c7c7b17fd50b3a3ed91ded6e', 'delta SHA mismatch'
    recipe=json.loads(zlib.decompress(base64.b64decode(delta.read_text())))
    with zipfile.ZipFile(old) as z:
        inner=z.read(next(n for n in z.namelist() if n.endswith('/bundle.zip')))
        buf=io.BytesIO()
        with zipfile.ZipFile(io.BytesIO(inner)) as b:
            archive(b,'',recipe['inner'],{'subtlc/TarTrek/pakchunk9999-Windows_P.pak':lambda d:d},{},buf)
        newinner=buf.getvalue()
        assert sha(newinner)=='792459c1616610b367f3ef88630b7e2aac5434dce3f2b3fa5a04aa0152514287', 'bundle SHA mismatch'
        archive(z,ROOT,recipe['outer'],{'bundle.zip':lambda _:newinner},{k:base64.b64decode(v) for k,v in recipe['new'].items()},target)
    assert target.stat().st_size==TARGET_SIZE, target.stat().st_size
    with target.open('rb') as f: assert hashlib.file_digest(f,'sha256').hexdigest()==TARGET_SHA, 'target SHA mismatch'
    with zipfile.ZipFile(target) as z:
        assert z.testzip() is None
        sums=z.read(ROOT+'SHA256SUMS.txt').decode().splitlines()
        assert len(sums)==146
        for line in sums:
            h,n=line.split('  ',1)
            assert sha(z.read(ROOT+n))==h,n
    print('PASS: byte-identical R16.3 ZIP',TARGET_SHA)

if __name__=='__main__': main()
