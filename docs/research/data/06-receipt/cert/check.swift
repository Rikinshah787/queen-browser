import Foundation;import Security
let d=try! Data(contentsOf:URL(fileURLWithPath:"leaf.der"));let c=SecCertificateCreateWithData(nil,d as CFData)!
var t:SecTrust?;SecTrustCreateWithCertificates(c,SecPolicyCreateSSL(true,"127.0.0.1" as CFString),&t)
SecTrustSetNetworkFetchAllowed(t!,CommandLine.arguments[1]=="yes");var e:CFError?;_=SecTrustEvaluateWithError(t!,&e);print("   checked, fetch allowed:",CommandLine.arguments[1])
