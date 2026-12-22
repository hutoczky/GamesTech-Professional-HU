# R16.10.3 — INTERNAL native Rust migration (not a distributable release)
Scope: remove all end-user Python runtime dependencies from both Windows and Linux while preserving the working native Go/Win32 and C/X11 GUI, all 15 profiles, verified Dune 1.6.05.1/1.6.05.0 payload, guards, account/download policy and rollback. Existing public R16.10.2 remains unchanged. This branch is source/test-only, with no release job.

## Verified baseline
The exact current released ZIP is 202742573 bytes, SHA-256 `4e36dcfd1c28a3c14cc303171722768bb6e1f05ec40c3a63fb5772e656d21875`. Source English Dune 55,515 records, byte-identical across builds; HU locres SHA `331dae275da3c43f684eba85a1867767e5a4fd734b7b1e39dc0fbec1ae8d983f`. Do not redistribute new content until all gates pass.

## Initial milestone
- Separate Rust binary with safe filesystem writes, journaled rollback and cancellation, existing legacy backup naming.
- Steam VDF parser with duplicate-field detection.
- Dune exact build-specific depot/archive guards for 27415414 / 27483329, install/diagnose/restore + DLC export. Both original platform INI newline conventions and backup key conventions preserved.
- Honeycomb V2.1: verify all exact PAK/loose payload hash/size, platform-specific INI, backup and rollback, fail closed for foreign files/partial legacy state, remove known owned legacy files only.
- Subnautica2 R16.3: exact Steam build and base/archive size checks, current-build paired PAK/UTOC/UCAS, old state schema and ownership checks, streamed verified backup/copy, rollback on cancellation/error, unchanged existing UE4SS mods except verified GamesTech hook, exact restore.
- Generic build guard with legacy platform fingerprint format and state location; block unknown drift, allow only existing overlay rules, preserve restore.
- Unit fixtures for wrong/mixed build, bad archive, transaction success and undo, foreign config protection, interrupted transaction recovery, duplicate manifest values. Production Dune constants are fixed; synthetic test policy changes only fixture digest expectations.
- CLI commands fail closed for unmigrated modules. No production dispatch points to this binary.
- Native CI must compile and test on Windows and Linux; no release/publish steps.

## Additional native ports (candidate)
- 7DTD: exact original payload hashes, strict CSV parsing (BOM/quoted fields), source key delta, optional local-only model call with placeholder token verification, journaled owned-mod install and restore; foreign files block removal. Real payload contains 25,619 unique keys, no translation data altered.
- Peripeteia: pinned dependency HTTPS ZIP checksums, constrained archive extraction, original legacy backup index, static HU/config hashes, transactional installation and hash-based restore. Existing older unverified installed states and actual dependency archive layout require further migration testing; no production dispatch.
 
- Main Sequence Demo: in-process native Rust repak v0.2.3 pinned exact commit e215472c51db69328b1ce77be2db24d24c1d646b; no external repak process or runtime Python. LocRes v3 parse/merge exact namespace/key/source hash, unchanged English fallback, shared index conflict block, strict readback, original PAK unchanged, exact owned overlay-and-sidecars transaction and restoration, real PAK roundtrip fixture. Actual game runtime loading remains independently required.

- Nomad Drive: exact shipped UnityFS v8 + serialized-file v22 type-tree layout, native LZ4 decoding/packing with original CRC test, parse 31 MonoBehaviour tables and all 1307 record IDs and English text, rewrite aligned UTF-8 fields, preserve all metadata and non-language object bytes, rebuild object offsets, verify all Hungarian strings independently on native readback, modify only exact Addressables CRC+size fields, retain original catalog.hash and legacy backup/marker structure. Both current-package exact tests and actual in-game proof required; no production dispatch.

- Starfield: exact 32-file payload manifest, UTF-16 UI token/font verification, Proton/Wine user folder discovery, dual Interface data and INI flags, original backup schema and journaled rollback. V8.5 same-path migration and broader legacy recovery fixtures remain release-blocking. Streaming journal library for large archive transactions also added.
 
- Myst IV: stream original M4B archive, preserve raw filename bytes and non-language payload, native locale UTF-16 subtitle/UI merge and nested archive rebuild; exact 864+1118 map and checksum, 1982/1982 readback required before promotion, legacy .hu_backup_v10 path and deterministic legacy output ownership, recoverable multi-file streaming transaction. Actual original game archives not included in public bundle; native synthetic archive roundtrip and exact maps only until real game archive fixtures available.
- Myst V: exact original 21 SHA256 manifest and preserved baseline folder, verify known installed bytes and transaction. TLC: exact 3-file triplet checksums, legacy original backup schema, preserve verified rollback, tested Steam build required. Current game version/game runtime compatibility requires separate evidence.
 
- Scrap Mechanic: exact 4159-row offline memory, majority/last duplicate handling, technical placeholders/JSONC/TXT/HTML structure, existing learned local memory, exact Steam build/depot-specific Smart fix, Polish conflict protection, settings + cache and build-aware original backup/state, transaction streaming, native auto-repair monitor and Steam launch replacing old Python scheduled path. Exact 4159-row data and synthetic install/foreign Polish/restore fixtures. Real game source parity, existing watcher actual native migration test, optional old separate session-safe/local-AI utility and player runtime proof still required. 
   
- Bundled standalone Planet Crafter: native SerializedFile v22 textasset parse, exact original and Hungarian script SHA, verified 2,254,500-byte reference payload and pinned database, compare only English column/key/placeholder/tag unchanged, stream exact nonlocalization bytes and update serialized object offsets, legacy backup metadata and transactional restore. Real resources.assets proof required; separate graphical wrapper still needs native integration.
 
## Signed updater (internal safety fixtures only)
Pinned Ed25519 verification, bounded HTTPS redirects/download, replay and downgrade protection, exact signed size/digest, safe ZIP extraction and complete manifest hashes, journaled side-by-side swap/rollback; includes real signed ZIP + tamper fixtures. Internal update command fails closed before production promotion: actual GUI handoff, health token, authenticated route and secure production signing key still required. No private signing keys are stored in the repository.

## Native GUI integration (internal)
Exact visual branch 513ca9b9 incorporated. Native Windows and X11 launchers now have explicit graphical Frissítés button, background Rust worker, real GUI paint/message-loop health file/token, successful install status exactly "Fordítás telepítve", separate logs. The signed update handoff is tied to actual parent PID/image and a helper outside the active app, new GUI token + live child validation, failed launch rollback. Device-code authorization is restricted to the configured HTTPS origin, exact signed asset grant required before download; production endpoint and real publisher key are not provisioned. No unsigned fallback. Native dispatcher pins the bundle SHA at compile time. 
   
## Exact internally packaged smoke
Build-only packager takes exact current stable ZIP digest, preserves original translation data and artwork checksums, strips historical executable/Python routes from test-only staging, uses one bundle pin in both platform builds, and emits explicit release-blocked manifest. Actual Windows/Linux GUI routes invoke the Rust executable, not Python. The internal package is deliberately NOT a published replacement; Elite source and standalone Planet graphical parity remain blocked.
   
## Release blockers
- Elite original opaque third-party executable e2c786635651cf88a18963e8bc20353fc96866601eabce716762b07064688d20 embeds PyInstaller Python 3.11 (actual executable cookie and python311.dll). No authorized native source located. Do not remove game profile or call this binary from Python-free production; preserve live R16.10.2. Need authorized source/compatible exact native fixture.
- Need actual production key and authenticated dedicated service device-code/grant implementation, full GUI/update rollback and interruption tests, all real game fixtures and legacy migration parity. Do not release this candidate.
  
## Remaining release-blocking work
7DTD, Peripeteia, Starfield, Main Sequence Demo, Nomad Unity CRC and binary patch, Scrap translator/session/autoheal, Myst4 archive parser, Myst5/TLC nested scripts, optional local-AI and legacy standalone UI paths; complete all operation/guard/updater/diagnostic/restore/cancel parity. Verify already-native BeamNG, Elite, Crossout and preserve intentional AION2 lock. Replace all end-user Python invocation paths, including Linux updater; Windows Nomad/MainSeq and other runtime dispatch paths. Integrated graphical Frissítés button must call verified Rust signed updater with staged health/rollback. Production signing needs securely provisioned private CI key and pinned public key (never put a private key in source). Verify all 15 profile visuals/GUI integration, both native platforms, payload bytes, and website registered link only after all gates pass.
