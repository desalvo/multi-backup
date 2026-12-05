# Fixed, bounded explicit FTPS STOU helper. Never STOR/APPE/RNTO.
import ftplib,hashlib,io,json,re,ssl,sys,time
def require(v):
    if not v:raise ValueError("FTPS scope refused")
class UniqueTLS(ftplib.FTP_TLS):
    unique_name=None
    unique_active=False
    def getresp(self):
        response=super().getresp()
        if self.unique_active and response[:3] in ("125","150"):
            match=re.fullmatch(r"(?:125|150) FILE: ([A-Za-z0-9][A-Za-z0-9._-]{0,149})",response)
            require(match is not None and self.unique_name is None)
            self.unique_name=match.group(1)
        return response
def connect(c):
    ctx=ssl.create_default_context()
    ctx.minimum_version=ssl.TLSVersion.TLSv1_2
    ftp=UniqueTLS(context=ctx,timeout=60)
    ftp.connect(c["host"],c["port"])
    ftp.auth()
    ftp.login(c["username"],c["password"])
    ftp.prot_p()
    ftp.set_pasv(True)
    ftp.trust_server_pasv_ipv4_address=False
    ftp.cwd(c["directory"])
    require(ftp.pwd()==c["directory"])
    ftp.voidcmd("TYPE I")
    return ftp
def main():
    hdr=sys.stdin.buffer.readline(32769);require(len(hdr)<=32768 and hdr.endswith(b"\n"))
    c=json.loads(hdr);size=c["bytes"]
    require(type(size) is int and 0<size<=16*1024*1024)
    data=sys.stdin.buffer.read(size+1)
    require(len(data)==size and hashlib.sha256(data).hexdigest()==c["sha256"])
    with connect(c) as ftp:
        ftp.unique_active=True
        with ftp.transfercmd("STOU "+c["prefix"]) as conn:
            name=ftp.unique_name
            require(name is not None and name.startswith(c["prefix"]) and name!=c["prefix"] and ".." not in name)
            start=time.monotonic();sent=0
            for offset in range(0,size,65536):
                chunk=data[offset:offset+65536];conn.sendall(chunk);sent+=len(chunk)
                if c["rate"]:
                    delay=sent/c["rate"]-(time.monotonic()-start)
                    if delay>0:time.sleep(delay)
            conn.unwrap()
        ftp.unique_active=False
        require(ftp.voidresp().startswith(("226","250")))
    # New independent authenticated control/data session, same directory.
    with connect(c) as ftp:
        digest=hashlib.sha256();n=0
        def chunk(block):
            nonlocal n
            n+=len(block);require(n<=size);digest.update(block)
        require(ftp.retrbinary("RETR "+name,chunk,65536).startswith(("226","250")))
        require(n==size and digest.hexdigest()==c["sha256"])
    print(json.dumps({"name":name,"bytes":size,"sha256":c["sha256"]},separators=(",",":")))
try:
    main()
except Exception:
    sys.stderr.write("FTPS unique creation refused or unconfirmed; reconcile new objects manually\n")
    sys.exit(2)
