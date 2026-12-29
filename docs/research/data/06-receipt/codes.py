# Which code does macOS show today for each of these names? Looks up each name once and writes {code: name}.
# usage: codes.py OUT.json NAME ...   Names can then be recognised in the lookup log, where macOS hides them.
import subprocess,sys,json,re,time,os,socket
out,names=sys.argv[1],sys.argv[2:];me=os.getpid();got={}
p=subprocess.Popen(['/usr/bin/log','stream','--info','--debug','--style','ndjson','--process','mDNSResponder','--predicate',f'eventMessage CONTAINS "client pid: {me} "','-T',f'{4+len(names)}s'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
time.sleep(2);codes=[]
for n in names:
    try:socket.getaddrinfo(n,443)
    except OSError:pass
    time.sleep(.3)
for l in p.stdout:
    try:m=json.loads(l).get('eventMessage','')
    except Exception:continue
    k=re.search(r'QueryRecord START.*?<dn:([^>]*)',m)
    if k and k.group(1) not in codes:codes.append(k.group(1))
if len(codes)!=len(names):sys.exit(f'expected {len(names)} codes, got {len(codes)}: try again')
json.dump(dict(zip(codes,names)),open(out,'w'))
