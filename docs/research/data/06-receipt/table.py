# Makes the cleaned table: no addresses, no times, no process numbers.
# usage: table.py RAW_DIR OUT.csv [codes.json]   (codes.json maps macOS's hidden-name codes to names)
import json,re,csv,collections,os,sys
raw,outp=sys.argv[1],sys.argv[2];codes=json.load(open(sys.argv[3])) if len(sys.argv)>3 else {}
sites=['wikipedia','bbc','guardian','stackoverflow','linkedin']
norm=lambda a:a.replace('::ffff:','').strip('[]')
out=[];summ=[];unk=collections.Counter()
for s in sites:
  for r in (1,2,3):
    n=f'{s}-r{r}'
    if not os.path.exists(f'{raw}/{n}.page.json'):continue
    rd=lambda k:[json.loads(l) for l in open(f'{raw}/{n}.{k}.jsonl')]
    px=rd('proxy');net=[x for x in rd('net') if x.get('mine')];nt=rd('nettop');dns=[x.get('m','') for x in rd('dns')]
    last={x['id']:x for x in net};ev=set();ntc=set();direct=set();quic=set()
    udp=[x for x in last.values() if x['prov']==17 and x['pn'].startswith('com.apple.WebKit')]
    for x in last.values():
        if '|' not in x['rem']:continue
        h=norm(x['rem'].rsplit('|',1)[0]);ev.add((h,x['loc'].split('|')[-1]))
        if x['prov']==6 and x['pn']!='shield' and not re.match(r'^(127\.|::|0\.0\.0\.0)',h):direct.add(x['rem'])
    for x in nt:
        if 'p' not in x:continue
        rem=x['rem'];h='*' if rem.startswith('*') else rem.rsplit(':' if x['proto'].endswith('4') else '.',1)[0]
        if x['proto'].startswith('quic'):quic.add((x['p'],rem))
        elif x['proto'].startswith('tcp'):
            ntc.add((norm(h),x['loc'].split(':')[-1]))
            if not x['p'].startswith('shield') and not h.startswith(('127.','*','::1')):direct.add(rem)
    op=[o for o in px if o['act']=='open'];hosts=collections.defaultdict(lambda:[0,0,0])
    for o in op:
        k=(norm(o['remote'].rsplit(':',1)[0]),str(o['lport']));v=hosts[o['host']];v[0]+=1;v[1]+=k in ev;v[2]+=k in ntc
    deny=collections.Counter(o['host'] for o in px if o['act'].startswith('deny'))
    fail=sorted({o['host'] for o in px if 'fail' in o['act']}-set(hosts))
    ports={o['host']:o['port'] for o in op}
    look=collections.defaultdict(set)
    for m in dns:
        if re.search(r'(getaddrinfo start|QueryRecord START|GetAddrInfo START)',m):look['shield' if '(shield)' in m else 'webkit'].add(re.search(r'<dn:([^>]*)',m).group(1))
    # a blocked host counts as "not seen outside" only if the proxy looked up exactly the contacted and failed hosts, no more
    same=len(look['shield'])==len(hosts)+len(fail)
    for h,(c,e,t) in sorted(hosts.items()):out.append([s,r,h,'contacted',c,'yes','yes' if e==c else f'{e} of {c}',f'TCP port {ports[h]}'])
    for h in sorted(deny):out.append([s,r,h,'blocked',0,'yes','no' if same else 'unclear','none'])
    for h in fail:out.append([s,r,h,'looked up but not reached',0,'yes','lookup only' if same else 'unclear','name lookup'])
    for c in sorted(look['webkit']):
        nm=codes.get(c)
        if not nm:unk[(n,c)]+=1
        out.append([s,r,nm or 'unidentified name','looked up outside the proxy',0,'no','lookup only','name lookup'])
    ub=sum(x['rx']+x['tx'] for x in udp);reg=sum('RegisterRecord START' in m for m in dns)
    if udp:out.append([s,r,'(no host name)','WebRTC sockets',len(udp),'no','yes',f'UDP; {ub} bytes'])
    mine={(norm(o['remote'].rsplit(':',1)[0]),str(o['lport'])) for o in op};tun={str(o['lport']):o for o in px if o['act']=='tunnel'};extra=gap=tot=0
    for x in last.values():
        if x['pn']!='shield' or '|' not in x['rem']:continue
        h,l=norm(x['rem'].rsplit('|',1)[0]),x['loc'].split('|')[-1]
        if re.match(r'^(127\.|::$|0\.0\.0\.0)',h):continue
        extra+=(h,l) not in mine
        if l in tun:gap+=x['rx']+x['tx']-tun[l]['up']-tun[l]['down'];tot+=tun[l]['up']+tun[l]['down']
    st=json.load(open(f'{raw}/{n}.page.json'));js=json.loads(st.get('js') or '{}');svc=json.load(open(f'{raw}/{n}.svc.json'))
    sb=sum(x[3] for x in svc['services'] if 'Initiate request' in x[2]);tr=sum(x[3] for x in svc['services'] if x[0]=='trustd' and x[2].startswith('request for uri'))
    dst={re.sub(r'\|.*','',x['rem']) for x in udp if '|' in x['rem']}-{'0.0.0.0','::','8.8.8.8','2001:4860:4860::8888'}
    sm=[x for x in nt if 'samples' in x]
    summ.append([s,r,st.get('status'),js.get('text'),len(op),sum(v[1] for v in hosts.values()),sum(v[2] for v in hosts.values()),len(hosts),len(deny),len(fail),len(look['shield']),len(look['webkit']),len(udp),ub,len(dst),len(quic),len(direct),extra,round(100*gap/max(tot,1),2),reg,sb,tr,sm[0]['samples'] if sm else '-',sm[0]['secs'] if sm else '-'])
w=csv.writer(open(outp,'w'),lineterminator='\n');w.writerow('site,load,host,result,connections,in_proxy_record,seen_outside,protocol'.split(','));w.writerows(out)
print('site load status text | proxy_conns seen_by_events seen_by_nettop | hosts blocked failed | lookups_proxy lookups_webkit | udp udp_bytes udp_other_dest QUIC direct_tcp proxy_unrecorded byte_gap_% | lan_names phishing_req cert_req | samples secs')
for x in summ:print(*x)
print('unidentified codes',dict(unk))
