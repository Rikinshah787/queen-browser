# nettop on named shared macOS services only. Keeps byte totals and address class (Apple / other / local), never other programs and no addresses.
import subprocess,sys,re,time,json,os
out=open(sys.argv[1],'a');end=time.time()+float(sys.argv[2])
sb=subprocess.run(['/usr/bin/pgrep','-f','SafariSafeBrowsing.framework/com.apple.Safari.SafeBrowsing.Service'],capture_output=True,text=True).stdout.split()
names=['mDNSResponder','apsd','trustd','nsurlsessiond','networkserviceproxy','webprivacyd','syspolicyd','webpushd','adattributiond','swcd','ocspd']
a=['/usr/bin/nettop','-n','-x','-L','0','-s','1','-J','bytes_in,bytes_out']
for n in names+sb:a+=['-p',n]
p=subprocess.Popen(['/usr/bin/script','-q','/dev/null']+a,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,errors='replace')
cur='';prev={}
for l in p.stdout:
    f=l.strip().replace('\x04','').replace('\x08','').split(',')
    if len(f)<3:continue
    k=f[0]
    m=re.match(r'^(.+)\.(\d+)$',k)
    if m and '<->' not in k:
        cur=('SafeBrowsing.Service' if m.group(2) in sb else m.group(1))+'.'+m.group(2);continue
    if '<->' not in k or not f[1].isdigit():continue
    rem=k.split('<->')[1];cl='local' if re.match(r'^(127\.|::1|\*|fe80|10\.|192\.168\.|224\.|ff0)',rem) else 'apple' if re.match(r'^(17\.|2620:149|2a01:b7|2403:300)',rem) else 'other'
    b=int(f[1])+int(f[2]);h=hash((cur,k))
    if prev.get(h)!=b:
        out.write(json.dumps({'t':int(time.time()*1000),'svc':cur,'cls':cl,'proto':k[:4],'new':h not in prev,'d':b-prev.get(h,0),'c':h%100000})+'\n');out.flush();prev[h]=b
    if time.time()>end:break
subprocess.run(['/usr/bin/pkill','-P',str(p.pid)]);p.kill() # script's own child would go on without it
