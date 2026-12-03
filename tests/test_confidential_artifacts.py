import importlib.util
from pathlib import Path
import unittest

SPEC = importlib.util.spec_from_file_location(
    "confidential_guard",
    Path(__file__).resolve().parents[1] / "scripts/check-confidential-artifacts.py")
guard = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(guard)

class ConfidentialArtifactsTest(unittest.TestCase):
    def test_denies_even_encrypted_private_documents(self):
        for name in ("docs/private/architecture-encrypted.pdf",
                     "docs/PRIVATE/README.md",
                     "tools/create_private_architecture.py",
                     "other/HANDOFF_PRIVATE.md",
                     "backups/operational-secrets.kdbx",
                     "multi-backup-private.tar.gz.age"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                guard.validate([name])

    def test_public_manual_and_generic_security_docs_allowed(self):
        guard.validate(["docs/manuals/Multi-Backup-Manuale-Utente-IT.pdf",
                        "docs/PRIVATE_ARCHITECTURE_WORKFLOW.md",
                        "docs/SECURITY_CREDENTIALS_AND_RISK.md",
                        "rust/src/immutable_vault.rs"])

if __name__ == "__main__":
    unittest.main()
