# nettop (Apple's own tool, no admin) on OUR processes only: follows ROOT and its helpers, 1 s samples
import subprocess,ctypes,sys,time,json,re
O=ctypes.CDLL(__import__('os').environ['WORK']+'/libours.dylib').ours;root=int(sys.argv[1]);out=open(sys.argv[2],'a');end=time.time()+float(sys.argv[3]);seen={};n=0;t0=time.time()
while time.time()<end:
    pids=[]
    for l in subprocess.run(['ps','-axo','pid='],capture_output=True,text=True).stdout.split():
        if O(int(l),root):pids.append(l)
    if not pids:time.sleep(.3);continue
    a=['nettop','-n','-x','-L','1','-J','bytes_in,bytes_out']
    for p in pids:a+=['-p',p]
    cur=''
    for l in subprocess.run(a,capture_output=True,text=True,errors='replace').stdout.splitlines():
        f=l.split(',')
        if '<->' in f[0]:
            pr,ends=f[0].split(' ',1);lo,re_=ends.split('<->');lo=lo if lo.startswith(('127.','::1','*')) else 'mac:'+re.split('[.:]',lo)[-1]
            k=(cur,pr,lo,re_);v=(f[1],f[2])
            if seen.get(k)!=v:out.write(json.dumps({'t':int(time.time()*1000),'p':cur,'proto':pr,'loc':lo,'rem':re_,'rx':f[1],'tx':f[2]})+'\n');out.flush();seen[k]=v
        elif f[0]:cur=f[0]
    n+=1;time.sleep(.05)
out.write(json.dumps({'samples':n,'secs':round(time.time()-t0,1)})+'\n')
