// Minimal browser on the WebKit that ships with macOS (the engine Safari uses). Not Safari: it does not
// use Safari's app, profile or settings. It accepts the same arguments the harness expects of our own app:
//   --temporary-session --window-size=1440,900 URL...      one tab per URL, the first one in front
// --quiet-window keeps the window off screen except for a 4-point, almost transparent strip that ignores
// clicks and never takes focus. macOS still treats it as visible, so WebKit does not throttle it.
import AppKit
import WebKit

let args = CommandLine.arguments.dropFirst()
let urls = args.filter { !$0.hasPrefix("--") }.compactMap { URL(string: $0) }
guard args.contains("--temporary-session"), !urls.isEmpty else { print("needs --temporary-session and a URL"); exit(2) }
let quiet = args.contains("--quiet-window")
let wh = args.first { $0.hasPrefix("--window-size=") }?.dropFirst(14).split(separator: ",").compactMap { Double($0) } ?? [1440, 900]
let size = NSSize(width: wh[0], height: wh[1])
let bar = 87.0  // room for tabs and an address bar, about the height Chrome uses

let app = NSApplication.shared
app.setActivationPolicy(quiet ? .accessory : .regular)
let screen = NSScreen.main?.frame ?? NSRect(origin: .zero, size: size)
let win: NSWindow
if quiet {
  let p = NSPanel(contentRect: NSRect(origin: NSPoint(x: screen.maxX - 4, y: screen.minY), size: size), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
  p.alphaValue = 0.02; p.ignoresMouseEvents = true; p.level = .floating; p.hidesOnDeactivate = false
  p.collectionBehavior = [.canJoinAllSpaces, .stationary, .ignoresCycle]
  win = p
} else {
  win = NSWindow(contentRect: NSRect(origin: NSPoint(x: screen.minX + 10, y: screen.minY + 10), size: size), styleMask: [.titled, .closable, .fullSizeContentView], backing: .buffered, defer: false)
  win.title = "Benchmark: system WebKit"
}
let box = NSView(frame: NSRect(origin: .zero, size: size))
win.contentView = box
let config = WKWebViewConfiguration()
config.websiteDataStore = .nonPersistent()
let views = urls.enumerated().map { i, url -> WKWebView in
  let w = WKWebView(frame: NSRect(x: 0, y: 0, width: size.width, height: size.height - bar), configuration: config)
  w.isHidden = i > 0
  box.addSubview(w)
  w.load(URLRequest(url: url))
  return w
}
if quiet { win.orderFrontRegardless() } else { win.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true) }
app.run()
