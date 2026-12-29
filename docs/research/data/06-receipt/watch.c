// Outside observer for tests only. Uses the private NetworkStatistics framework (same source as nettop, no admin).
// usage: watch PID out.jsonl seconds
// Privacy: rows of programs that are not PID, its WebKit helpers, or a listed macOS service are dropped in memory.
// For listed services, rows not tied to PID keep only the service name and an address class.
#include <CoreFoundation/CoreFoundation.h>
#include <dispatch/dispatch.h>
#include <libproc.h>
#include <arpa/inet.h>
#include <netdb.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/time.h>
#include <net/if.h>
typedef void *M; typedef void *S;
M NStatManagerCreate(CFAllocatorRef, dispatch_queue_t, void (^)(S, void*));
int NStatManagerAddAllTCP(M); int NStatManagerAddAllUDP(M);
extern int NStatManagerSetFlags(M,int) __attribute__((weak_import));
void NStatSourceSetRemovedBlock(S, void (^)(void));
void NStatSourceSetDescriptionBlock(S, void (^)(CFDictionaryRef));
void NStatSourceSetCountsBlock(S, void (^)(CFDictionaryRef));
void NStatManagerQueryAllSources(M, void (^)(void));
void NStatManagerQueryAllSourcesDescriptions(M, void (^)(void));
void NStatSourceQueryDescription(S);
extern pid_t responsibility_get_pid_responsible_for_pid(pid_t);
int ours(pid_t,pid_t);static pid_t app; static FILE *out; static long t0;
static long ms(void){struct timeval t;gettimeofday(&t,0);return t.tv_sec*1000L+t.tv_usec/1000;}
static long num(CFDictionaryRef d,const char*k){CFStringRef s=CFStringCreateWithCString(0,k,kCFStringEncodingUTF8);CFTypeRef v=CFDictionaryGetValue(d,s);CFRelease(s);long n=-1;if(v&&CFGetTypeID(v)==CFNumberGetTypeID())CFNumberGetValue(v,kCFNumberLongType,&n);return n;}
static void str(CFDictionaryRef d,const char*k,char*b,int n){CFStringRef s=CFStringCreateWithCString(0,k,kCFStringEncodingUTF8);CFTypeRef v=CFDictionaryGetValue(d,s);CFRelease(s);b[0]=0;if(v&&CFGetTypeID(v)==CFStringGetTypeID())CFStringGetCString(v,b,n,kCFStringEncodingUTF8);}
static void addr(CFDictionaryRef d,const char*k,char*b,int n){CFStringRef s=CFStringCreateWithCString(0,k,kCFStringEncodingUTF8);CFTypeRef v=CFDictionaryGetValue(d,s);CFRelease(s);b[0]=0;if(!v||CFGetTypeID(v)!=CFDataGetTypeID())return;const struct sockaddr*a=(void*)CFDataGetBytePtr(v);char h[64]="",p[16]="";getnameinfo(a,a->sa_family==AF_INET6?sizeof(struct sockaddr_in6):sizeof(struct sockaddr_in),h,sizeof h,p,sizeof p,NI_NUMERICHOST|NI_NUMERICSERV);char*z=strchr(h,'%');if(z)*z=0;snprintf(b,n,"%s|%s",h,p);}
static const char*svc[]={"mDNSResponder","SafeBrowsing","trustd","nsurlsessiond","networkservicep","apsd","syspolicyd","ocspd","webprivacyd","adattributiond","webpushd","swcd","AuthenticationS","PasswordBreach","XprotectService","XProtect","CommCenter","symptomsd","netbiosd","cfprefsd","tccd","launchservices","parsecd","geod",0};
static int listed(const char*n){for(int i=0;svc[i];i++)if(strstr(n,svc[i]))return 1;return 0;}
typedef struct{int state;int mine;long opened;char pn[64],ep[64],loc[80],rem[80],owner[16];long pid,epid,rx,tx,prov;char ifn[16];int chg,who;long lt,le,id;int gone,tries;}R;
int main(int c,char**v){app=atoi(v[1]);out=fopen(v[2],"a");int secs=atoi(v[3]);t0=ms();dispatch_queue_t q=dispatch_queue_create("w",0);
 static long dropped=0;
 M m=NStatManagerCreate(0,q,^(S s,void*u){R*r=calloc(1,sizeof*r);static long ids;r->id=++ids;r->opened=ms();
  void(^emit)(const char*)=^(const char*ev){if(r->state!=1)return;
   int al=!strncmp(r->rem,"17.",3)||!strncmp(r->rem,"2620:149",8)||!strncmp(r->rem,"2a01:b7",7);
   fprintf(out,"{\"id\":%ld,\"ev\":\"%s\",\"t\":%ld,\"open\":%ld,\"pid\":%ld,\"pn\":\"%s\",\"epid\":%ld,\"ep\":\"%s\",\"mine\":%d,\"who\":\"%s\",\"prov\":%ld,\"loc\":\"%s\",\"rem\":\"%s\",\"rx\":%ld,\"tx\":%ld}\n",r->id,ev,ms(),r->opened,r->pid,r->pn,r->mine?r->epid:0,r->mine?r->ep:"",r->mine,r->who==0?"none":r->who==1?"self":"other-pid",r->prov,r->mine?r->loc:"",r->mine?r->rem:(r->rem[0]?(al?"apple-net":"other-net"):""),r->rx,r->tx);fflush(out);};
  NStatSourceSetDescriptionBlock(s,^(CFDictionaryRef d){
   if(getenv("KEYS")&&!r->state){CFIndex n=CFDictionaryGetCount(d);const void*ks[n];CFDictionaryGetKeysAndValues(d,ks,0);static int once;if(!once++){for(CFIndex i=0;i<n;i++){char b[99];CFStringGetCString(ks[i],b,99,kCFStringEncodingUTF8);fprintf(stderr,"%s ",b);}fprintf(stderr,"\n");}}
   r->pid=num(d,"processID");r->epid=num(d,"epid");str(d,"processName",r->pn,64);
   if(r->epid>0){proc_name(r->epid,r->ep,64);}
   char ol[80],orr[80];strcpy(ol,r->loc);strcpy(orr,r->rem);addr(d,"localAddress",r->loc,80);if(strncmp(r->loc,"127.",4)&&strncmp(r->loc,"::",2)&&strncmp(r->loc,"0.0.0.0",7)&&r->loc[0]){char*b=strchr(r->loc,'|');char p[20];snprintf(p,20,"%s",b?b:"|");snprintf(r->loc,80,"mac%s",p);}addr(d,"remoteAddress",r->rem,80);r->chg=strcmp(ol,r->loc)||strcmp(orr,r->rem);r->who=r->epid<=0?0:r->epid==r->pid?1:2;char pr[32];str(d,"provider",pr,32);r->prov=!strncmp(pr,"TCP",3)?6:!strncmp(pr,"UDP",3)?17:!strncmp(pr,"QUIC",4)?443:0;
   int own=ours(r->pid,app)||(r->epid>0&&ours(r->epid,app));
   if(own)r->mine=1;
   int was=r->state;
   if(own||listed(r->pn))r->state=1;else{if(!r->state)dropped++;r->state=2;}
   if(r->state==1&&!r->gone&&r->tries<400&&(!r->rem[0]||strstr(r->rem,"|0"))){r->tries++;dispatch_after(dispatch_time(0,5*NSEC_PER_MSEC),q,^{if(!r->gone)NStatSourceQueryDescription(s);});}
   if(!was||r->chg)emit(was?"addr":"seen");});
  NStatSourceSetCountsBlock(s,^(CFDictionaryRef d){long a=num(d,"rxBytes"),b=num(d,"txBytes");if(a>=0)r->rx=a;if(b>=0)r->tx=b;if(r->rx+r->tx!=r->lt&&ms()-r->le>2000){r->lt=r->rx+r->tx;r->le=ms();emit("bytes");}});
  NStatSourceSetRemovedBlock(s,^{r->gone=1;emit("closed");});
  NStatSourceQueryDescription(s);});
 if(!m){fprintf(stderr,"no manager\n");return 1;}
 int a=NStatManagerAddAllTCP(m),b=NStatManagerAddAllUDP(m),e=-9;fprintf(stderr,"tcp %d udp %d quic %d\n",a,b,e);
 dispatch_source_t t=dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER,0,0,q);dispatch_source_set_timer(t,dispatch_time(0,NSEC_PER_SEC/4),NSEC_PER_SEC/4,0);
 dispatch_source_set_event_handler(t,^{NStatManagerQueryAllSourcesDescriptions(m,^{});NStatManagerQueryAllSources(m,^{});});dispatch_resume(t);
 dispatch_after(dispatch_time(0,secs*NSEC_PER_SEC),q,^{fprintf(out,"{\"ev\":\"end\",\"t\":%ld,\"other_programs_dropped\":%ld}\n",ms(),dropped);fclose(out);exit(0);});
 dispatch_main();}
