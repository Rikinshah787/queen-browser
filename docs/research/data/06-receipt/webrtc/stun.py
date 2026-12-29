import socket,select,time,sys,struct,collections
S=[]
for p in range(19310,19330):
    s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM);s.bind(('0.0.0.0',p));S.append(s)
end=time.time()+float(sys.argv[1]);c=collections.Counter()
while time.time()<end:
    for s in select.select(S,[],[],.5)[0]:
        d,a=s.recvfrom(2048)
        if len(d)>=20:
            c[s.getsockname()[1]]+=1;ip=struct.unpack('>I',socket.inet_aton(a[0]))[0]^0x2112A442;at=struct.pack('>HHBBHI',0x20,8,0,1,a[1]^0x2112,ip);s.sendto(struct.pack('>HH',0x101,len(at))+d[4:20]+at,a)
print('   server got messages from cases:',[f'{p-19309:02d}' for p in sorted(c)])
