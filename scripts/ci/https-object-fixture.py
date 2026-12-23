#!/usr/bin/env python3
"""Real TLS transport fixture; no mocked Rust HTTP calls."""
import http.server
import ssl
import sys
import hashlib
import hmac
from pathlib import Path
root=Path(sys.argv[1])
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*a):pass
    def do_GET(self):
        if self.path=="/redirect":
            self.send_response(302);self.send_header("Location","/source.bin");self.end_headers();return
        if not hmac.compare_digest(self.headers.get("Authorization",""),"Bearer "+(root/"token").read_text().strip()):
            self.send_error(403);return
        names={"/source.bin":"source.bin","/sealed.age":"sealed.age","/partial":"source.bin","/encoded":"source.bin"}
        name=names.get(self.path)
        if not name or not (root/name).is_file():
            self.send_error(404);return
        data=(root/name).read_bytes();tag='"'+hashlib.sha256(data).hexdigest()+'"'
        if self.headers.get("If-Match") not in (None,tag):
            self.send_error(412);return
        self.send_response(206 if self.path=="/partial" else 200)
        self.send_header("Content-Length",str(len(data)));self.send_header("ETag",tag)
        if self.path=="/encoded":self.send_header("Content-Encoding","gzip")
        self.end_headers();self.wfile.write(data)
srv=http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler)
ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.load_cert_chain(root/"cert.pem",root/"key.pem")
srv.socket=ctx.wrap_socket(srv.socket,server_side=True)
(root/"port").write_text(str(srv.server_address[1]))
srv.serve_forever()
