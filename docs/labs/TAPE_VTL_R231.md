# Virtual tape acceptance — r231

The dedicated Actions workflow runs only on disposable GitHub-hosted Ubuntu VMs. It pins two independent upstream implementations; absence of kernel headers, a failed mount, missing devices or any test failure is a failure, never a skipped PASS.

## SCSI / robotic library
- mhVTL 1.8 upstream commit 2c40a9382d9e689226da604cc88dd842d3073722.
- One SCSI changer, two emulated IBM LTO-8 drives, four slots, three barcode-labelled cartridges, 64 MiB configured media.
- Linux st/sg and mtx, real SCSI medium-changer and sequential I/O; no fake commands. Discover the isolated mhvtl host before touching tape devices.
- Split a Multi Backup age archive, write to two cartridges, unload, swap drives, reload, reconstruct and verify a byte-identical archive and restore. Reject wrong barcode and reversed data.
- This is raw transport acceptance, not the existing production LTFS plugin and not autonomous production robotics.

## LTFS plugin
- Reference LTFS upstream commit 41b843fb1b5cebb2f3d38a0566dbd9320543fb85.
- Actual LTFS format and FUSE mount of two virtual media images via the upstream file backend.
- Exercise production CLI tape-write/read/list and tape-span-plan/write/read/assemble; normal mount guard must see fuse.ltfs. Wrong marker, ordinary directory, duplicate writes, missing parts, corrupt parts and overwrite must fail. Unmount/reopen both media, restore and compare actual files.
- This is real LTFS software with file-backed tape; not LTFS over emulated SCSI.

## Qualification boundary
A green dedicated gate qualifies the two scopes above; not a physical robot, hardware EOM, physical SAS/FC/IB/Ethernet, LTFS over SCSI, hardware WORM, durability, multipath or physical fault domain. For a combined end-to-end LTFS+SCSI library test evaluate QUADStor VTL after confirming licensing/redistribution and partition support, or use a dedicated physical lab. No production erase/format/move commands are introduced. The dedicated workflow is separate from the integrated RC gate until evidence from its first run is reviewed.

## r232 extension
The mhVTL workflow now performs load/unload through the production Linux CLI (not direct mtx commands), then independently observes status via mtx. Native checks include exact SCSI serial page 0x80, type 8, device number, barcode, empty target, local advisory lock, no current-namespace LTFS mount and explicit operator fencing confirmation. Wrong serial/barcode and occupied drive must fail. The LTFS file lab also toggles real emulator write-protect and requires refusal of write with no completion receipt. Virtual tape is now mandatory in the exact-source integrated unsigned gate. No combined LTFS-over-SCSI certification, no automatic or distributed fencing, no claim of physical media qualification.

## r234 observed evidence and LTFS build repair
- r233 integrated run 46928130077, native mhVTL job 143628964162 **PASS**: 3 parser/guard unit tests, real Linux SCSI changer, two LTO-8 drives, independent mtx inventory, native load/unload, swapped cartridges, wrong barcode and occupied target negatives, exact encrypted archive reconstruction and restored payload comparison. Evidence artifact 15632223335. This is virtual raw SCSI transport acceptance, not LTFS over SCSI or physical hardware.
- LTFS job 143628964268 failed before runtime because the pinned upstream requires a git submodule at src/libltfs/uthash_submodule. Initialize recursive submodules, verify exact gitlink 2031adfd8cd6f8f498e0f4a9055648b19496f12e, preserve dependency and build evidence. Runtime acceptance remains pending.

## r235
r234 job 143636853270 built and installed upstream LTFS successfully but mkltfs failed reading /usr/local/etc/ltfs.conf.local (-13) because the private build umask propagated to the upstream cp install. Scope umask 022 to upstream build/install and explicitly install public config 0644 root:root; private fixtures remain 077. Explicit FUSE subtype ltfs. Physical library and LTFS-over-SCSI field evidence is optional for release; the mandatory independent virtual labs still must pass.



## r236 — LTFS virtual record permission fix and installable RC bundle
- r235 exact gate 46932932776: 34/37 jobs PASS, one root failure LTFS job 143646603323, plus two aggregate gates. Both mkltfs volumes formatted successfully, but fresh-process mount failed EOD with -20301 (EDEV_RW_PERM). Pinned upstream Linux arch_open maps its fourth parameter to POSIX mode; filedebug_write uses SHARE_FLAG_DENYWR (0220), creates write-only data records under private umask 077, then filedebug_search_eod reopens O_RDWR. Apply one-line version-pinned virtual-backend-only patch using SHARE_FLAG_DENYRW (0664, masked 0600), preserve patch diff/hash, assert real records are regular owner-only 0600 and readable/writable. No root mount, chmod workaround, or physical driver modification. Re-run real LTFS mount/read/write/protect and native recovery.
- Add installable exact-SHA RC artifact (4 native installers, 2 LXC archives, manifest, complete gate evidence and SHA256SUMS), assembled only after all 18 mandatory families green, independent binary hash and source verification. Add negative tests. The RC candidate is not signed stable and no physical hardware gate is required. No merge/tag or stable publication. Current complete gate not yet green; only new CI can qualify bundle. r235 documentation bot completed at 6bc540bc.
