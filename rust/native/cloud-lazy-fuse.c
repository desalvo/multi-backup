/* Minimal local libfuse3 transport for the Rust signed-range coordinator.
 * No cloud credentials, provider operations, network endpoints or file cache.
 * Single-threaded foreground FUSE; stdin/stdout are a bounded binary channel.
 */
#define FUSE_USE_VERSION 31
#define _FILE_OFFSET_BITS 64
#include <fuse3/fuse.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <unistd.h>

#define MAX_READ (1024U * 1024U)
#define MAX_FILES 32
#define MAX_PATH 512
struct object { char path[MAX_PATH+2]; uint64_t size; };
static struct object files[MAX_FILES];
static unsigned file_count;
static uid_t owner;
static gid_t group;
static int request_fd=-1, response_fd=-1;
static int trace_enabled;
static void trace_phase(const char *phase) {
    if (trace_enabled) { fprintf(stderr, "lazy frontend: %s\n", phase); fflush(stderr); }
}

static int exact_io(int fd, void *data, size_t size, int writing) {
    unsigned char *p = data;
    while (size) {
        ssize_t n = writing ? write(fd, p, size) : read(fd, p, size);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return -1;
        p += n; size -= (size_t)n;
    }
    return 0;
}
static void put64(unsigned char *p, uint64_t n) {
    for (unsigned i=0; i<8; ++i) p[i] = (unsigned char)(n >> (8*i));
}
static uint32_t get32(const unsigned char *p) {
    uint32_t n=0; for (unsigned i=0; i<4; ++i) n |= (uint32_t)p[i] << (8*i);
    return n;
}
static int file_index(const char *p) {
    for (unsigned i=0;i<file_count;++i) if (!strcmp(p,files[i].path)) return (int)i;
    return -1;
}
static int directory(const char *p) {
    if (!strcmp(p,"/")) return 1;
    size_t n=strlen(p);
    for (unsigned i=0;i<file_count;++i)
        if (!strncmp(p,files[i].path,n) && files[i].path[n]=='/') return 1;
    return 0;
}
static void *init_view(struct fuse_conn_info *conn, struct fuse_config *cfg) {
    (void)conn;
    cfg->direct_io=1; cfg->kernel_cache=0; cfg->auto_cache=0;
    cfg->attr_timeout=0; cfg->entry_timeout=0; cfg->negative_timeout=0;
    return NULL;
}
static int attrs(const char *path, struct stat *st, struct fuse_file_info *fi) {
    (void)fi; memset(st,0,sizeof(*st));
    st->st_uid=owner; st->st_gid=group;
    if (directory(path)) { st->st_mode=S_IFDIR|0500; st->st_nlink=2; return 0; }
    int i=file_index(path);
    if (i<0) return -ENOENT;
    st->st_mode=S_IFREG|0400; st->st_nlink=1; st->st_size=(off_t)files[i].size;
    return 0;
}
static int listing(const char *path, void *buf, fuse_fill_dir_t fill,
                   off_t off, struct fuse_file_info *fi, enum fuse_readdir_flags flags) {
    (void)off; (void)fi; (void)flags;
    if (!directory(path)) return -ENOENT;
    if (fill(buf,".",NULL,0,0) || fill(buf,"..",NULL,0,0)) return 0;
    size_t prefix=!strcmp(path,"/")?1:strlen(path)+1;
    char seen[MAX_FILES][161]; unsigned count=0;
    for (unsigned i=0;i<file_count;++i) {
        const char *p=files[i].path;
        if (prefix>1 && (strncmp(p,path,prefix-1)||p[prefix-1]!='/')) continue;
        p+=prefix; size_t n=strcspn(p,"/");
        if (!n||n>160) return -EIO;
        unsigned j=0;
        for (;j<count;++j) if (strlen(seen[j])==n&&!strncmp(seen[j],p,n)) break;
        if (j<count) continue;
        memcpy(seen[count],p,n);seen[count][n]=0;
        if (fill(buf,seen[count],NULL,0,0)) return 0;
        ++count;
    }
    return 0;
}
static int open_file(const char *path, struct fuse_file_info *fi) {
    int i=file_index(path); if (i<0) return -ENOENT;
    if ((fi->flags&O_ACCMODE)!=O_RDONLY || (fi->flags&(O_TRUNC|O_APPEND|O_CREAT))) return -EROFS;
    fi->direct_io=1; fi->keep_cache=0; fi->fh=(uint64_t)i+1;
    return 0;
}
static int read_file(const char *path, char *buf, size_t size, off_t off,
                     struct fuse_file_info *fi) {
    int i=file_index(path); if (i<0 || !fi || fi->fh!=(uint64_t)i+1) return -EBADF;
    uint64_t file_size=files[i].size;
    if (off<0) return -EINVAL;
    uint64_t pos=(uint64_t)off;
    if (pos>=file_size || !size) return 0;
    if (size>MAX_READ) size=MAX_READ;
    if ((uint64_t)size>file_size-pos) size=(size_t)(file_size-pos);
    unsigned char req[28]={'M','B','R','2'};
    put64(req+4,(uint64_t)i); put64(req+12,pos); put64(req+20,(uint64_t)size);
    unsigned char rep[8];
    trace_phase("read callback entered");
    if (exact_io(request_fd,req,sizeof(req),1)) return -EIO;
    trace_phase("request frame sent");
    if (exact_io(response_fd,rep,sizeof(rep),0)) return -EIO;
    trace_phase("response header received");
    if (get32(rep)!=0 || get32(rep+4)!=size) return -EIO;
    if (exact_io(response_fd,buf,size,0)) return -EIO;
    trace_phase("response payload received");
    return (int)size;
}
static const struct fuse_operations ops={
    .init=init_view,.getattr=attrs,.readdir=listing,.open=open_file,.read=read_file
};
static int safe_name(const char *s) {
    size_t n=strlen(s);
    if (!n || n>160 || !strcmp(s,".") || !strcmp(s,"..")) return 0;
    for (size_t i=0;i<n;++i) {
        unsigned char c=(unsigned char)s[i];
        if (!((c>='a'&&c<='z')||(c>='A'&&c<='Z')||(c>='0'&&c<='9')||c=='-'||c=='_'||c=='.')) return 0;
    }
    return 1;
}
static int safe_path(const char *s) {
    size_t n=strlen(s); if (!n||n>MAX_PATH||s[0]=='/'||s[n-1]=='/') return 0;
    const char *p=s; unsigned depth=0;
    while (*p) {
        size_t k=strcspn(p,"/"); char part[161];
        if (!k||k>160||++depth>8) return 0;
        memcpy(part,p,k);part[k]=0;
        if (!safe_name(part)||!strncmp(part,".mb-cloud-read-",15)) return 0;
        p+=k; if (*p) ++p;
    } return 1;
}
int main(int argc,char **argv) {
    if (argc==2 && !strcmp(argv[1],"--protocol-version")) { puts("MBR2"); return 0; }
    if (argc<5 || argc>3+2*MAX_FILES || (argc-3)%2 || geteuid()==0 || getuid()!=geteuid() || argv[1][0]!='/') return 2;
    if (strncmp(argv[2],"mb-cloud-lazy-",14) || !safe_name(argv[2])) return 2;
    file_count=(unsigned)(argc-3)/2;
    for (unsigned i=0;i<file_count;++i) {
        const char *name=argv[3+2*i]; const char *size=argv[4+2*i];
        if (!safe_path(name)) return 2;
        char *end=NULL; errno=0; uintmax_t n=strtoumax(size,&end,10);
        if (errno || end==size || *end || !n || n>UINT64_C(34359738368)) return 2;
        snprintf(files[i].path,sizeof(files[i].path),"/%s",name);files[i].size=(uint64_t)n;
        for (unsigned j=0;j<i;++j) {
            const char *a=files[i].path,*b=files[j].path;
            size_t na=strlen(a),nb=strlen(b);
            if (!strcmp(a,b)||(na<nb&&!strncmp(a,b,na)&&b[na]=='/')||
                (nb<na&&!strncmp(a,b,nb)&&a[nb]=='/')) return 2;
        }
    }
    struct rlimit lim={0,0};
    if (setrlimit(RLIMIT_CORE,&lim) || prctl(PR_SET_DUMPABLE,0,0,0,0)) return 2;
    signal(SIGPIPE,SIG_IGN);
    /* Preserve the verified transport independently of libfuse stdio setup.
     * CLOEXEC prevents inheritance by any subsequently executed helpers. */
    request_fd=fcntl(STDOUT_FILENO,F_DUPFD_CLOEXEC,3);
    response_fd=fcntl(STDIN_FILENO,F_DUPFD_CLOEXEC,3);
    if (request_fd<0 || response_fd<0) return 2;
    trace_enabled=getenv("MB_CLOUD_LAB_TRACE")!=NULL;
    owner=geteuid(); group=getegid();
    char options[256];
    int written=snprintf(options,sizeof(options),"ro,nodev,nosuid,noexec,default_permissions,fsname=%s,subtype=mb-cloud-lazy",argv[2]);
    if (written<0 || (size_t)written>=sizeof(options)) return 2;
    char *args[]={argv[0],"-f","-s","-o",options,argv[1],NULL};
    trace_phase("entering foreground FUSE loop");
    int rc=fuse_main(6,args,&ops,NULL);
    close(request_fd);close(response_fd);
    return rc;
}
