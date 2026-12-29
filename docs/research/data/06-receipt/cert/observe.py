# trustd only: did it connect to one of the addresses of example.com, and did it log a request?
import subprocess,sys,time,json,threading
ad=sys.argv[1].split();end=time.time()+float(sys.argv[2]);seen=set();base=None;req=[0,0]
def logs():
    p=subprocess.Popen(['/usr/bin/log','stream','--info','--debug','--style','ndjson','--predicate','process == "trustd" AND category == "http"','-T',str(int(float(sys.argv[2])))+'s'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
    for l in p.stdout:
        try:f=json.loads(l).get('formatString') or ''
        except Exception:continue
        req[0]+=f.startswith('request for uri');req[1]+='disabled by policy' in f
t=threading.Thread(target=logs);t.start()
while time.time()<end:
    now=set()
    for l in subprocess.run(['nettop','-n','-x','-L','1','-J','bytes_in,bytes_out','-p','trustd'],capture_output=True,text=True).stdout.splitlines():
        if '<->' in l:
            r=l.split(',')[0]
            if any(('<->'+a+s) in r for a in ad for s in('.80',':80')):now.add(r)
    base=now if base is None else base;seen|=now-base;time.sleep(.03)
t.join();print('   trustd: requests logged',req[0],'| refused by policy',req[1],'| new connections to the host named in the certificate',len(seen))
