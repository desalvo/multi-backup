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
