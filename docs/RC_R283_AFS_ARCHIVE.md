# r283 AFS encrypted archive candidate

Explicit RW volume mount, cell, numeric volume FID, token and ACL rights; encrypt locally, create-only archive, flush/readback, publish checksum marker last. R-In pins bytes and SHA, copies ciphertext only and verifies age before new-directory extraction. Dedicated real OpenAFS field script extends previous isolated new-volume test; requires separately approved real cell runner. Unit tests cover parser and no-clobber local transfer only. Keep B-Out/R-In Preview until field evidence.
