"""Real Cyrus loopback IMAP fixture. No external credentials."""
import base64
import imaplib
import json
from pathlib import Path
import sys
import time

mode, root = sys.argv[1:]
root = Path(root)
password = "ci-only-password"
for attempt in range(30):
    try:
        c = imaplib.IMAP4("127.0.0.1", 1143, timeout=5)
        c.logout()
        break
    except (OSError, imaplib.IMAP4.error) as error:
        if attempt in (0, 29):
            print(f"Cyrus readiness: {error}", file=sys.stderr)
        time.sleep(1)
else:
    raise RuntimeError("Cyrus IMAP did not start")


def ok(reply):
    assert reply[0] == "OK", reply
    return reply[1]


if mode == "source":
    with imaplib.IMAP4("127.0.0.1", 1143, timeout=10) as c:
        ok(c.login("cyrus", password))
        ok(c.create("user/mbuser"))
    with imaplib.IMAP4("127.0.0.1", 1143, timeout=10) as c:
        ok(c.login("mbuser", password))
        ok(c.create("INBOX/Archive"))
        for mailbox, flag, suffix in (("INBOX", "\\Seen", "inbox"),
                                      ("INBOX/Archive", "\\Flagged", "archive")):
            msg = ("From: sender@example.invalid\r\nTo: mbuser@example.invalid\r\n"
                   f"Subject: Cyrus {suffix}\r\nMessage-ID: <{suffix}@example.invalid>\r\n\r\n"
                   f"Original {suffix} body.\r\n").encode()
            ok(c.append(mailbox, f"({flag})", None, msg))

result = {}
with imaplib.IMAP4("127.0.0.1", 1143, timeout=10) as c:
    ok(c.login("mbuser", password))
    for mailbox in ("INBOX", "INBOX/Archive"):
        ok(c.select(mailbox, readonly=True))
        validity = c.response("UIDVALIDITY")[1][0].decode()
        uids = ok(c.uid("search", None, "ALL"))[0].split()
        assert len(uids) == 1
        data = ok(c.uid("fetch", uids[0], "(UID FLAGS BODY.PEEK[])"))
        item = next(x for x in data if isinstance(x, tuple))
        flags = sorted(f.decode() for f in imaplib.ParseFlags(item[0]))
        result[mailbox] = {"uidvalidity": validity, "uid": uids[0].decode(),
                           "flags": flags, "message": base64.b64encode(item[1]).decode()}
if mode == "source":
    (root / "expected.json").write_text(json.dumps(result, sort_keys=True))
else:
    assert result == json.loads((root / "expected.json").read_text()), "Native Cyrus recovery differs"
    print("PASS real Cyrus mailbox content, UIDVALIDITY, UID and flags after cold recovery")
