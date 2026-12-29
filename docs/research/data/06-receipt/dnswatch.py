# keeps only name-lookup log lines whose client is ROOT or a program macOS says ROOT is responsible for
import subprocess,sys,json,re,time,ctypes,signal
root=int(sys.argv[1]);out=open(sys.argv[2],'a');secs=float(sys.argv[3])
O=ctypes.CDLL(__import__('os').environ['WORK']+'/libours.dylib').ours
p=subprocess.Popen(['/usr/bin/log','stream','--process','mDNSResponder','--info','--debug','--style','ndjson','-T',f'{int(secs)}s'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
reqs=set();cache={};seen=0;other=0
for l in p.stdout:
    try:m=json.loads(l).get('eventMessage','')
    except Exception:continue
    seen+=1
    pid=re.search(r'(?:client pid|pid|PID)[:\[( ]+(\d+)',m);r=re.search(r'\[R(\d+)',m);ours=False
    if pid:
        n=int(pid.group(1))
        if not cache.get(n):cache[n]=bool(O(n,root))
        ours=cache[n]
        if ours and r:reqs.add(r.group(1))
        elif not ours:other+=1
    if ours or (r and r.group(1) in reqs):out.write(json.dumps({'t':int(time.time()*1000),'m':m[:400]})+'\n');out.flush()
out.write(json.dumps({'end':1,'lines_seen':seen,'lines_with_other_clients_dropped':other})+'\n')
