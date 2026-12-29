#include <libproc.h>
#include <sys/proc_info.h>
extern pid_t responsibility_get_pid_responsible_for_pid(pid_t);
// is PID the app, a helper macOS says the app is responsible for, or a child program of either?
int ours(pid_t p,pid_t app){for(int i=0;i<12&&p>1;i++){if(p==app)return 1;pid_t r=responsibility_get_pid_responsible_for_pid(p);if(r==app)return 1;if(r>1&&r!=p){p=r;continue;}struct proc_bsdinfo b;if(proc_pidinfo(p,PROC_PIDTBSDINFO,0,&b,sizeof b)<=0)return 0;p=b.pbi_ppid;}return 0;}
