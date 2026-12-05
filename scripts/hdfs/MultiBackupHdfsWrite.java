import java.io.*;
import java.net.URI;
import org.apache.hadoop.conf.Configuration;
import org.apache.hadoop.fs.*;
import org.apache.hadoop.fs.permission.FsPermission;
import org.apache.hadoop.hdfs.DistributedFileSystem;
import org.apache.hadoop.hdfs.HdfsConfiguration;
import org.apache.hadoop.security.UserGroupInformation;

/** Trusted local Hadoop client, executed by the pinned Rust recovery adapter. */
public final class MultiBackupHdfsWrite {
  public static void main(String[] args) throws Exception {
    // The original stdout descriptor carries only file bytes. Redirect all
    // Java/Hadoop console messages before initializing Hadoop configuration.
    OutputStream payload=new BufferedOutputStream(new FileOutputStream(FileDescriptor.out));
    System.setOut(System.err);
    if(args.length!=5) throw new IOException("Expected action, exact HDFS URI, principal, byte count");
    String action=args[0], principal=args[2], scope=args[4];
    if(!("archive".equals(scope)||"restore".equals(scope))) throw new IOException("Invalid write scope");
    URI uri=new URI(args[1]);
    long expected=Long.parseLong(args[3]);
    if(!("write".equals(action)||"read".equals(action))||!"hdfs".equals(uri.getScheme())||
       uri.getHost()==null||uri.getPort()<1||uri.getUserInfo()!=null||
       uri.getQuery()!=null||uri.getFragment()!=null||expected<1||expected>("archive".equals(scope)?16777216:8388608))
      throw new IOException("Invalid HDFS recovery target");
    Path target=new Path(uri);
    if(!target.getName().startsWith("archive".equals(scope)?"archive-":"restored-")||("archive".equals(scope)&&!target.getName().endsWith(".age")))throw new IOException("Expected exact new scoped name");
    for(String part:uri.getPath().substring(1).split("/",-1)) if(part.isEmpty()||part.equals(".")||part.equals("..")||!part.matches("[A-Za-z0-9._-]+")) throw new IOException("Invalid target path");
    Configuration conf=new HdfsConfiguration();
    if(!"kerberos".equalsIgnoreCase(conf.getTrimmed("hadoop.security.authentication","simple")))
      throw new IOException("Kerberos configuration required");
    String rpc=conf.getTrimmed("hadoop.rpc.protection","authentication");
    if(!"privacy".equalsIgnoreCase(rpc))
      throw new IOException("Hadoop RPC privacy required");
    conf.setBoolean("ipc.client.fallback-to-simple-auth-allowed",false);
    conf.set("dfs.data.transfer.protection","privacy");
    // Prevent insecure downgrade if the server advertises encrypted transfer.
    conf.set("dfs.encrypt.data.transfer.cipher.suites","AES/CTR/NoPadding");
    UserGroupInformation.setConfiguration(conf);
    UserGroupInformation login=UserGroupInformation.getLoginUser();
    if(!UserGroupInformation.isSecurityEnabled()||!login.hasKerberosCredentials()||
       login.getAuthenticationMethod()!=UserGroupInformation.AuthenticationMethod.KERBEROS||
       !principal.equals(login.getUserName()))
      throw new IOException("Exact authenticated Kerberos principal required");
    try(FileSystem fs=FileSystem.newInstance(uri,conf)){
      if(!(fs instanceof DistributedFileSystem)||!"hdfs".equals(fs.getUri().getScheme()))
        throw new IOException("Native HDFS filesystem required");
      byte[] buf=new byte[32768];long total=0;
      if("write".equals(action)){
        if(!fs.getFileStatus(target.getParent()).isDirectory())throw new IOException("Existing recovery parent required");
        // The NameNode, not a local preflight or rclone, atomically decides
        // whether this new file can be created. No overwrite or rename.
        try(FSDataOutputStream out=fs.create(target,new FsPermission((short)0600),
              false,65536,fs.getDefaultReplication(target),fs.getDefaultBlockSize(target),null)){
          while(total<expected){
            int n=System.in.read(buf,0,(int)Math.min(buf.length,expected-total));
            if(n<0)throw new EOFException("Incomplete recovery input");
            if(n==0)continue;
            out.write(buf,0,n);total+=n;
          }
          if(System.in.read()!=-1)throw new IOException("Oversized recovery input");
          out.hsync();
        }
      } else {
        FileStatus status=fs.getFileStatus(target);
        if(!status.isFile()||status.getLen()!=expected)throw new IOException("Unexpected recovery file length");
        try(FSDataInputStream in=fs.open(target)){
          while(total<expected){
            int n=in.read(buf,0,(int)Math.min(buf.length,expected-total));
            if(n<0)throw new EOFException("Incomplete recovery readback");
            if(n==0)continue;
            payload.write(buf,0,n);total+=n;
          }
          if(in.read()!=-1)throw new IOException("Oversized recovery readback");
          payload.flush();
        }
      }
      java.util.Arrays.fill(buf,(byte)0);
    }
  }
}
