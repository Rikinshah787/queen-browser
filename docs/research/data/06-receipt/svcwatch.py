# counts log message TEMPLATES only (never the filled-in text) for shared macOS services; and masked text for our own processes about Safe Browsing
import subprocess,sys,json,collections,ctypes,re
root=int(sys.argv[1]);out=sys.argv[2];secs=int(float(sys.argv[3]))
O=ctypes.CDLL(__import__('os').environ['WORK']+'/libours.dylib').ours
pred='process == "com.apple.Safari.SafeBrowsing.Service" OR process == "trustd" OR process == "networkserviceproxy" OR process == "webprivacyd" OR eventMessage CONTAINS[c] "safe browsing" OR eventMessage CONTAINS[c] "safebrowsing"'
p=subprocess.Popen(['/usr/bin/log','stream','--predicate',pred,'--info','--debug','--style','ndjson','-T',f'{secs}s'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
c=collections.Counter();own=collections.Counter()
for l in p.stdout:
    try:m=json.loads(l)
    except Exception:continue
    n=(m.get('processImagePath') or '').split('/')[-1];pid=m.get('processID',0);f=(m.get('formatString') or '')[:200]
    if n in('com.apple.Safari.SafeBrowsing.Service','trustd','networkserviceproxy','webprivacyd'):c[(n,m.get('category',''),f)]+=1
    elif O(pid,root):own[(n,m.get('category',''),f)]+=1
json.dump({'services':[[*k,v] for k,v in c.most_common()],'own':[[*k,v] for k,v in own.most_common()]},open(out,'w'),indent=0)
