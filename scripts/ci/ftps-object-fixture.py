#!/usr/bin/env python3
"""Actual explicit FTPS server with mandatory TLS control and data."""
import sys
import json
from pathlib import Path
from pyftpdlib.authorizers import DummyAuthorizer
from pyftpdlib.handlers import TLS_FTPHandler,FTPHandler
from pyftpdlib.servers import FTPServer
root=Path(sys.argv[1])
creds=json.loads((root/"credential.json").read_text())
auth=DummyAuthorizer()
auth.add_user(creds["username"],creds["password"],str(root/"remote"),perm="elr")
writer=json.loads((root/"writer.json").read_text())
auth.add_user(writer["username"],writer["password"],str(root/"remote"),perm="elrw")
kind=sys.argv[2]
class Secure(TLS_FTPHandler):
    def log(self,*a,**k): pass
    def logline(self,*a,**k): pass
    def log_cmd(self,*a,**k): pass
class Insecure(FTPHandler):
    def log(self,*a,**k): pass
    def logline(self,*a,**k): pass
    def log_cmd(self,*a,**k): pass
handler=Secure if kind=="tls" else Insecure
handler.authorizer=auth
if kind=="tls":
    handler.certfile=str(root/"cert.pem");handler.keyfile=str(root/"key.pem")
    handler.tls_control_required=True;handler.tls_data_required=True
server=FTPServer(("127.0.0.1",0),handler)
(root/(kind+".port")).write_text(str(server.socket.getsockname()[1]))
server.serve_forever()
