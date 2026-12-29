import http.server,ssl,sys,threading,time
port=int(sys.argv[1]);secs=float(sys.argv[2])
class A(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        print('   >>> issuer request received',flush=True);b=open('i.der','rb').read();s.send_response(200);s.send_header('Content-Type','application/pkix-cert');s.send_header('Content-Length',str(len(b)));s.end_headers();s.wfile.write(b)
    def log_message(s,*a):pass
class B(A):
    def do_GET(s):s.send_response(200);s.send_header('Content-Type','text/html');s.end_headers();s.wfile.write(b'<h1>ok</h1>')
threading.Thread(target=http.server.ThreadingHTTPServer(('0.0.0.0',port),A).serve_forever,daemon=True).start()
t=http.server.ThreadingHTTPServer(('127.0.0.1',18441),B);c=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);c.load_cert_chain('leaf.pem','leaf.key');t.socket=c.wrap_socket(t.socket,server_side=True)
threading.Thread(target=t.serve_forever,daemon=True).start();time.sleep(secs)
