# OKD / OpenShift CRC r237

Dedicated CI branch based on r236 f2e160710b6453190e19ed97a5cffabef9b7346b; no application code changes. Run real OKD 4.21.0-okd-scos.5 on CRC 2.59.0, using the public standard runner, with optional OCP 4.21.4 manual preset requiring CRC_PULL_SECRET. No physical hardware or paid runner requested. Build exact-source OCI and native CLI, local authenticated TLS registry, actual restricted-v2/v3 SCC assignment, namespace-assigned UID, rejection of privileged root Pod, native route API dry-run, PVC restart, authenticated catalog, encrypted archive verification. No SCC relaxation, no production cluster, no physical qualification claim. Resource exhaustion, missing CRC bundle, CA mismatch, absent default storage class or any test failure must fail the lab. Actual CI pass not yet established. Existing Kind r225 remains separate and r236 gate is not cancelled by this branch.

Follow-up: exact CLI `storage verify --id` and `storage restore --id` with comparison of original file; create ImageStream explicitly and wait for digest receipt. Credentials only injected for explicit OpenShift dispatch.

## r238 — EFI preflight
Run 46941621903, job 143677650690: the exact OCI/CLI build, signed OKD 4.21 bundle download and verification, and CRC setup all completed. VM creation failed because libvirt could not find a compatible EFI firmware. Explicitly install `ovmf` and `qemu-system-x86`, restart libvirtd and require actual KVM Q35 EFI/loader capability before starting CRC. Preserve package versions and domain capability XML. No SCC or runtime acceptance was executed in the failed run. No virtualization/security downgrade.

## r240
Run 46948482555 passed KVM Q35 EFI capability, compiled application and extracted the signed OKD bundle. VM creation failed because qemu-img was not installed. Explicit qemu-utils dependency and qemu-img executable/version preflight before downloading the bundle. No actual SCC test yet.
