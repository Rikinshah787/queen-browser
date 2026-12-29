// Throwaway research prototype. HTTP CONNECT proxy, loopback only, never decrypts.
// args: port log.jsonl  env: SECRET (password), HOSTS (block file), DNS=ip:port (CNAME checks), LOCAL_OK=.test (suffix allowed to reach loopback)
use std::{collections::HashSet,net::{IpAddr,SocketAddr},sync::{Arc,Mutex,atomic::{AtomicU64,Ordering::Relaxed}},io::Write,time::{SystemTime,UNIX_EPOCH,Instant}};
use tokio::{net::{TcpListener,TcpStream},io::{AsyncReadExt,AsyncWriteExt}};
use hickory_resolver::{Resolver,config::*,net::runtime::TokioRuntimeProvider,proto::rr::{RecordType,RData}};
struct S{secret:String,hosts:HashSet<String>,dns:Option<Resolver<TokioRuntimeProvider>>,local_ok:String,log:Mutex<std::fs::File>,n:AtomicU64}
fn now()->u128{SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()}
fn b64(s:&str)->Option<String>{let mut v=vec![];let(mut a,mut n)=(0u32,0);for c in s.bytes(){let d=match c{b'A'..=b'Z'=>c-65,b'a'..=b'z'=>c-71,b'0'..=b'9'=>c+4,b'+'=>62,b'/'=>63,b'='=>break,_=>return None};a=a<<6|d as u32;n+=6;if n>=8{n-=8;v.push((a>>n) as u8);a&=(1<<n)-1}}String::from_utf8(v).ok()}
fn same(a:&[u8],b:&[u8])->bool{a.len()==b.len()&&a.iter().zip(b).fold(0,|x,(p,q)|x|(p^q))==0}
impl S{
 fn listed(&self,h:&str)->bool{let mut x=h;loop{if self.hosts.contains(x){return true}match x.split_once('.'){Some((_,r)) if r.contains('.')||self.hosts.contains(r)=>x=r,_=>return false}}}
 fn log(&self,v:serde_json::Value){let mut f=self.log.lock().unwrap();writeln!(f,"{v}").unwrap();}
 async fn resolve(&self,h:&str,port:u16)->Result<(Vec<SocketAddr>,Option<String>),String>{
  if let Ok(ip)=h.parse::<IpAddr>(){return Ok((vec![SocketAddr::new(ip,port)],None))}
  if let Some(d)=&self.dns{let mut ips=vec![];let mut name=h.to_string();
   for _ in 0..8{let l=d.lookup(format!("{name}."),RecordType::A).await.map_err(|e|e.to_string())?;let mut next=None;
    for r in l.answers(){match &r.data{RData::CNAME(c)=>{let c=c.0.to_string().trim_end_matches('.').to_ascii_lowercase();if self.listed(&c){return Ok((vec![],Some(c)))}next=Some(c)},RData::A(a)=>ips.push(SocketAddr::new(IpAddr::V4(a.0),port)),_=>{}}}
    if !ips.is_empty(){break}match next{Some(n)=>name=n,None=>break}}
   Ok((ips,None))
  }else{tokio::net::lookup_host((h,port)).await.map(|a|(a.collect(),None)).map_err(|e|e.to_string())}}}
fn private(ip:&IpAddr)->bool{match ip.to_canonical(){IpAddr::V4(a)=>a.is_loopback()||a.is_private()||a.is_link_local()||a.is_unspecified()||a.is_multicast()||a.is_broadcast()||(a.octets()[0]==100&&a.octets()[1]&0xc0==64),IpAddr::V6(a)=>a.is_loopback()||a.is_unspecified()||a.is_multicast()||(a.segments()[0]&0xfe00)==0xfc00||(a.segments()[0]&0xffc0)==0xfe80}}
// what anyone on the path can read in the TLS hello
fn hello(b:&[u8])->Option<serde_json::Value>{let g=|v:u16|v&0x0f0f==0x0a0a&&v>>8==v&0xff;let r16=|i:usize|b.get(i..i+2).map(|x|u16::from_be_bytes([x[0],x[1]]));
 if *b.first()?!=22||*b.get(5)?!=1{return None}let mut i=43;i+=1+*b.get(i)? as usize;let cl=r16(i)? as usize;let ciph:Vec<u16>=(0..cl/2).filter_map(|k|r16(i+2+2*k)).filter(|c|!g(*c)).collect();i+=2+cl;i+=1+*b.get(i)? as usize;let end=i+2+r16(i)? as usize;i+=2;
 let(mut ext,mut sni,mut alpn)=(vec![],None,vec![]);while i+4<=end{let(t,l)=(r16(i)?,r16(i+2)? as usize);let d=b.get(i+4..i+4+l)?;if !g(t){ext.push(t)}if t==0&&d.len()>5{sni=String::from_utf8(d[5..].to_vec()).ok()}if t==16{let mut k=2;while k<d.len(){let n=d[k] as usize;alpn.push(String::from_utf8_lossy(d.get(k+1..k+1+n)?).to_string());k+=1+n}}i+=4+l}
 let ech=ext.contains(&0xfe0d);ext.sort();Some(serde_json::json!({"sni":sni,"alpn":alpn,"ciphers":ciph,"ext":ext,"ech":ech}))}
async fn serve(mut c:TcpStream,s:Arc<S>){let id=s.n.fetch_add(1,Relaxed);let t0=Instant::now();let start=now();let _=c.set_nodelay(true);
 let mut run=String::new();let mut challenged=false;
 let (host,port,rest)=loop{let mut buf=vec![];let e=loop{if let Some(p)=buf.windows(4).position(|w|w==b"\r\n\r\n"){break p}if buf.len()>16384{return}let n=c.read_buf(&mut buf).await.unwrap_or(0);if n==0{if !challenged{s.log(serde_json::json!({"id":id,"t":start,"act":"closed-before-request"}));}return}};
  let head=String::from_utf8_lossy(&buf[..e]).to_string();let mut l=head.lines();let first=l.next().unwrap_or("").to_string();let rest=buf[e+4..].to_vec();
  let auth=l.find_map(|h|{let(k,v)=h.split_once(':')?;k.eq_ignore_ascii_case("proxy-authorization").then(||v.trim().strip_prefix("Basic ").and_then(b64)).flatten()});
  let ok=auth.as_deref().and_then(|a|a.split_once(':')).filter(|(_,p)|same(p.as_bytes(),s.secret.as_bytes())).map(|(u,_)|u.to_string());
  let f:Vec<&str>=first.split(' ').collect();
  if ok.is_none()&&!s.secret.is_empty(){s.log(serde_json::json!({"id":id,"t":start,"act":"no-password","had_auth":auth.is_some(),"line":first.chars().take(80).collect::<String>()}));challenged=true;
   if c.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"shield\"\r\nContent-Length: 0\r\n\r\n").await.is_err(){return}continue}
  run=ok.unwrap_or(run);
  if f.len()<2||f[0]!="CONNECT"{s.log(serde_json::json!({"id":id,"t":start,"run":run,"act":"not-connect","line":first.chars().take(80).collect::<String>()}));let _=c.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nContent-Length: 0\r\n\r\n").await;return}
  let(h,p)=f[1].rsplit_once(':').unwrap_or((f[1],"443"));break(h.trim_matches(['[',']']).trim_end_matches('.').to_ascii_lowercase(),p.parse::<u16>().unwrap_or(443),rest)};
 let deny=|why:&str,to:Option<String>|s.log(serde_json::json!({"id":id,"t":start,"run":run,"act":why,"host":host,"port":port,"cname":to}));
 // DENYMODE: which refusal makes WebKit give up at once?
 let no:&[u8]=match std::env::var("DENYMODE").as_deref(){Ok("403keep")=>b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n",Ok("502")=>b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",Ok("200close")=>b"HTTP/1.1 200 Connection established\r\n\r\n",Ok("200alert")=>b"HTTP/1.1 200 Connection established\r\n\r\n\x15\x03\x03\x00\x02\x02\x31",Ok("close")=>b"",_=>b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"};
 let alert=std::env::var("DENYMODE").as_deref()==Ok("200alert");
 if s.listed(&host){deny("deny-host",None);if alert{let _=c.write_all(&no[..39]).await;let mut b=[0u8;4096];let _=c.read(&mut b).await;let _=c.write_all(&no[39..]).await;return}let _=c.write_all(no).await;return}
 let(addrs,cn)=match s.resolve(&host,port).await{Ok(x)=>x,Err(e)=>{deny("dns-fail",Some(e.chars().take(120).collect()));let _=c.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;return}};
 if cn.is_some(){deny("deny-cname",cn);if alert{let _=c.write_all(&no[..39]).await;let mut b=[0u8;4096];let _=c.read(&mut b).await;let _=c.write_all(&no[39..]).await;return}let _=c.write_all(no).await;return}
 let okl=!s.local_ok.is_empty()&&host.ends_with(&s.local_ok);let good:Vec<_>=addrs.into_iter().filter(|a|okl||!private(&a.ip())).collect();
 if good.is_empty(){deny("deny-private",None);if alert{let _=c.write_all(&no[..39]).await;let mut b=[0u8;4096];let _=c.read(&mut b).await;let _=c.write_all(&no[39..]).await;return}let _=c.write_all(no).await;return}
 let mut u=match TcpStream::connect(&good[..]).await{Ok(u)=>u,Err(e)=>{deny("connect-fail",Some(e.to_string()));let _=c.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;return}};
 let _=u.set_nodelay(true);let setup=t0.elapsed().as_micros() as u64;
 if c.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await.is_err(){return}
 let(mut up,mut down)=(rest.len() as u64,0u64);let mut first=rest.clone();if !rest.is_empty()&&u.write_all(&rest).await.is_err(){return}
 let(mut cr,mut cw)=c.split();let(mut ur,mut uw)=u.split();let(mut b1,mut b2)=(vec![0;65536],vec![0;65536]);let(mut o1,mut o2)=(true,true);
 while o1||o2{tokio::select!{
  r=cr.read(&mut b1),if o1=>match r{Ok(n) if n>0=>{up+=n as u64;if first.len()<8192{first.extend_from_slice(&b1[..n])}if uw.write_all(&b1[..n]).await.is_err(){break}}_=>{o1=false;let _=uw.shutdown().await;if r.is_err(){break}}},
  r=ur.read(&mut b2),if o2=>match r{Ok(n) if n>0=>{down+=n as u64;if cw.write_all(&b2[..n]).await.is_err(){break}}_=>{o2=false;let _=cw.shutdown().await;if r.is_err(){break}}}}}
 s.log(serde_json::json!({"id":id,"t":start,"run":run,"act":"tunnel","host":host,"port":port,"up":up,"down":down,"ms":t0.elapsed().as_millis() as u64,"setup_us":setup,"hello":hello(&first)}));}
#[tokio::main]async fn main(){let a:Vec<String>=std::env::args().collect();let e=|k:&str|std::env::var(k).unwrap_or_default();
 let hosts=if e("HOSTS").is_empty(){HashSet::new()}else{std::fs::read_to_string(e("HOSTS")).unwrap().lines().map(str::to_string).collect()};
 let dns=(!e("DNS").is_empty()).then(||{let sa:SocketAddr=e("DNS").parse().unwrap();let mut ns=NameServerConfig::udp(sa.ip());for c in &mut ns.connections{c.port=sa.port()}
  Resolver::builder_with_config(ResolverConfig::from_name_servers(vec![ns]),TokioRuntimeProvider::default()).build().unwrap()});
 let s=Arc::new(S{secret:e("SECRET"),hosts,dns,local_ok:e("LOCAL_OK"),n:AtomicU64::new(0),log:Mutex::new(std::fs::OpenOptions::new().create(true).append(true).open(&a[2]).unwrap())});
 let l=TcpListener::bind(("127.0.0.1",a[1].parse::<u16>().unwrap())).await.unwrap();eprintln!("listening {} hosts={}",l.local_addr().unwrap(),s.hosts.len());
 loop{if let Ok((c,_))=l.accept().await{tokio::spawn(serve(c,s.clone()));}}}
