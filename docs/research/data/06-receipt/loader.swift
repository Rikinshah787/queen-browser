import WebKit; import Network
// test page loader with the same WebKit settings as our app, plus the public proxy setting
// usage: loader URL  env: PROXY SECRET SECS JS, FRAUD=0, RTCMODE=delete|lock|lockdown|restrict, OWNTRUST=1|cancel
let env=ProcessInfo.processInfo.environment;let t0=Date()
@MainActor final class D:NSObject,WKNavigationDelegate{var o:[String:Any]=[:]
 func webView(_ w:WKWebView,didFinish n:WKNavigation!){if o["finish"]==nil{o["finish"]=Date().timeIntervalSince(t0)}}
 func webView(_ w:WKWebView,didFailProvisionalNavigation n:WKNavigation!,withError e:Error){o["fail"]=(e as NSError).localizedDescription}
 var chal=0
 func webView(_ w:WKWebView,didReceive c:URLAuthenticationChallenge,completionHandler h:@escaping @MainActor(URLSession.AuthChallengeDisposition,URLCredential?)->Void){
  guard env["OWNTRUST"] != nil,c.protectionSpace.authenticationMethod==NSURLAuthenticationMethodServerTrust,let t=c.protectionSpace.serverTrust else{h(.performDefaultHandling,nil);return}
  chal+=1;o["challenges"]=chal;if env["OWNTRUST"]=="cancel"{o["trusterr"]="cancelled without checking";h(.cancelAuthenticationChallenge,nil);return};SecTrustSetNetworkFetchAllowed(t,false);var e:CFError?
  if SecTrustEvaluateWithError(t,&e){h(.performDefaultHandling,nil)}else{o["trusterr"]=(e.map{CFErrorCopyDescription($0) as String?}) ?? "?";h(.cancelAuthenticationChallenge,nil)}}
 func webView(_ w:WKWebView,decidePolicyFor r:WKNavigationResponse,decisionHandler h:@escaping @MainActor(WKNavigationResponsePolicy)->Void){if r.isForMainFrame,let s=(r.response as? HTTPURLResponse){o["status"]=s.statusCode};h(.allow)}}
@MainActor func main() async{let app=NSApplication.shared;app.setActivationPolicy(.accessory)
 let c=WKWebViewConfiguration();c.websiteDataStore = .nonPersistent();c.applicationNameForUserAgent="Version/27.3 Safari/605.1.15"
 if env["FRAUD"]=="0"{c.preferences.isFraudulentWebsiteWarningEnabled=false}
 if let p=env["PROXY"]{var pc=ProxyConfiguration(httpCONNECTProxy:.hostPort(host:"127.0.0.1",port:NWEndpoint.Port(p)!));pc.applyCredential(username:"r",password:env["SECRET"]!);c.websiteDataStore.proxyConfigurations=[pc]}
 c.preferences.javaScriptCanOpenWindowsAutomatically=false
 let K="['RTCPeerConnection','webkitRTCPeerConnection']"
 switch env["RTCMODE"] ?? ""{
 case "delete":c.userContentController.addUserScript(WKUserScript(source:"for(const k of \(K))try{delete window[k]}catch{}",injectionTime:.atDocumentStart,forMainFrameOnly:false))
 case "lock":c.userContentController.addUserScript(WKUserScript(source:"for(const k of \(K))try{Object.defineProperty(window,k,{value:undefined,writable:false,configurable:false})}catch{}",injectionTime:.atDocumentStart,forMainFrameOnly:false))
 case "lockdown":c.defaultWebpagePreferences.isLockdownModeEnabled=true
 case "restrict":c.defaultWebpagePreferences.securityRestrictionMode = .lockdown
 default:break}
 let d=D();let w=WKWebView(frame:NSRect(x:0,y:0,width:1200,height:800),configuration:c);w.navigationDelegate=d
 let win=NSWindow(contentRect:NSRect(x:40,y:40,width:1200,height:800),styleMask:[.titled],backing:.buffered,defer:false);win.title="receipt test";win.contentView=w;win.orderFront(nil)
 w.load(URLRequest(url:URL(string:CommandLine.arguments[1])!));try? await Task.sleep(for:.seconds(Double(env["SECS"] ?? "20")!))
 let js=env["JS"] ?? "return JSON.stringify({text:(document.body?.innerText||'').length,els:document.querySelectorAll('*').length,rtc:typeof RTCPeerConnection})"
 do{let r=try await w.callAsyncJavaScript(js,contentWorld:.page);d.o["js"]=r as? String}catch{d.o["jserr"]="\(error)"}
 print(String(decoding:try! JSONSerialization.data(withJSONObject:d.o),as:UTF8.self));fflush(stdout);exit(0)}
Task{await main()};NSApplication.shared.run()
