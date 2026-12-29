// WebKit's helper processes are started by macOS, not by the app that uses them. macOS records which app is
// responsible for each one. This tool uses that record, so that two WebKit apps are never mixed up.
//   owner list             prints "PID OWNER_PID" for every process
//   owner run PROGRAM ...  becomes PROGRAM and makes it its own owner, as when an app is opened from Finder
// Both calls are private macOS functions. They are used for testing only and never by the browser.
#include <libproc.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
extern pid_t responsibility_get_pid_responsible_for_pid(pid_t);
extern int responsibility_spawnattrs_setdisclaim(posix_spawnattr_t *, int);
extern char **environ;
int main(int c, char **v) {
  if (c == 2 && !strcmp(v[1], "list")) {
    static pid_t p[16384];
    int n = proc_listallpids(p, sizeof p);
    for (int i = 0; i < n; i++) if (p[i] > 0) printf("%d %d\n", p[i], responsibility_get_pid_responsible_for_pid(p[i]));
    return 0;
  }
  if (c < 3 || strcmp(v[1], "run")) return 2;
  posix_spawnattr_t a;
  posix_spawnattr_init(&a);
  posix_spawnattr_setflags(&a, POSIX_SPAWN_SETEXEC);
  responsibility_spawnattrs_setdisclaim(&a, 1);
  fprintf(stderr, "%s\n", strerror(posix_spawn(NULL, v[2], NULL, &a, v + 2, environ)));
  return 1;
}
