"""Synthetic age envelope validation; no real private key persisted."""
import unittest
import secure_vault as vault

def synthetic(hrp, count, upper=False, last=0):
    # Test fixture only. Encode zero words, optionally with noncanonical padding,
    # then compute the checksum independently from the production parser.
    alphabet='qpzry9x8gf2tvdw0s3jn54khce6mua7l'
    low=hrp.lower()
    words=[0]*(count-1)+[last]
    values=[ord(c)>>5 for c in low]+[0]+[ord(c)&31 for c in low]+words+[0]*6
    acc=1
    for v in values:
        high=acc>>25
        acc=(acc&0x1ffffff)<<5 ^ v
        for i,g in enumerate((0x3b6a57b2,0x26508e6d,0x1ea119fa,0x3d4233dd,0x2a1462b3)):
            if (high>>i)&1:
                acc^=g
    acc^=1
    text=hrp+'1'+''.join(alphabet[v] for v in words)+''.join(alphabet[(acc>>(5*i))&31] for i in range(5,-1,-1))
    return text.upper() if upper else text

class AgeFormat(unittest.TestCase):
    def setUp(self):
        self.public=synthetic('age1pq',1946)
        self.private=synthetic('AGE-SECRET-KEY-PQ-',52,True).encode()+b'\n'

    def test_exact_bounded_recipient(self):
        self.assertEqual(len(self.public),1959)
        self.assertTrue(vault._valid_recipient(self.public))
        for bad in (self.public+'q',self.public[:-1],self.public.upper(),
                    self.public[:-1]+('q' if self.public[-1]!='q' else 'p'),
                    synthetic('age1pq',1946,last=1),'age1pq1short','age1'+'q'*300):
            self.assertFalse(vault._valid_recipient(bad))
        self.assertTrue(vault._valid_recipient('age1'+'q'*50))

    def test_encrypted_vault_and_key_family(self):
        self.assertTrue(vault._valid_identity(self.private,self.public))
        self.assertFalse(vault._valid_identity(self.private.lower(),self.public))
        classic=b'AGE-SECRET-KEY-'+b'A'*24+b'\n'
        self.assertFalse(vault._valid_identity(classic,self.public))
        self.assertFalse(vault._valid_identity(self.private,'age1'+'q'*50))
        self.assertFalse(vault._valid_identity(self.private+classic,self.public))
        password='temporary test passphrase'
        envelope=vault.seal_identity(self.private,password,self.public)
        clear,recipient=vault.open_identity(envelope,password)
        self.assertTrue(clear==self.private and recipient==self.public)
        with self.assertRaises(vault.VaultError):
            vault.open_identity(envelope,'incorrect test passphrase')
        with self.assertRaises(vault.VaultError):
            vault.seal_identity(classic,password,self.public)
        with self.assertRaises(vault.VaultError):
            vault.open_identity(dict(envelope,recipient=synthetic('age1pq',1946,last=4)),password)

if __name__=='__main__':
    unittest.main()
