// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Video call connections and trackers: off everywhere, except where the user wants them.

use std::collections::{BTreeSet, HashSet};
use std::net::UdpSocket;

use super::*;

/// Ways to get a WebRTC connection. Each one has its own server, so that we see which one
/// got out. The first 13 come from `docs/research/data/06-receipt`. The last two take it
/// from the first, empty document of a frame and of a window, where WebKit runs no script
/// of ours.
const CALLS: &str = r#"<title>wait</title><body>
<button id=try onclick="tryAll()">x</button>
<button id=blank onclick="popup('about:blank', 12)">x</button>
<button id=slow onclick="popup('/slow', 14)">x</button><script>
  const ports = PORTS, kept = [];
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
  function call(Connection, port) {
    try {
      const c = new Connection({ iceServers: [{ urls: 'stun:127.0.0.1:' + port }] });
      kept.push(c);
      c.createDataChannel('x');
      c.createOffer().then((offer) => c.setLocalDescription(offer));
    } catch {}
  }
  const html = (port) =>
    `<script>const kept = []; ${call}; call(window.RTCPeerConnection, ${port})<\/script>`;
  const add = (tag, set) => {
    const e = document.createElement(tag);
    set?.(e);
    document.body.append(e);
    return e.contentWindow;
  };
  const popup = (address, way) => {
    call(window.open(address).RTCPeerConnection, ports[way]);
    document.title = 'popup ' + way;
  };
  const tryAll = async () => {
    call(window.RTCPeerConnection, ports[0]);
    call(window.webkitRTCPeerConnection, ports[1]);
    call(add('iframe').RTCPeerConnection, ports[2]);
    const later = add('iframe');
    const written = add('iframe').document;
    written.open();
    written.write(html(ports[4]));
    written.close();
    add('iframe', (f) => f.srcdoc = html(ports[5]));
    const blob = new Blob([html(ports[6])], { type: 'text/html' });
    add('iframe', (f) => f.src = URL.createObjectURL(blob));
    add('iframe', (f) => f.src = 'data:text/html,' + encodeURIComponent(html(ports[7])));
    add('iframe', (f) => { f.sandbox = 'allow-scripts'; f.srcdoc = html(ports[8]); });
    const other = 'http://OTHER/child#';
    add('iframe', (f) => f.src = other + encodeURIComponent(html(ports[9])));
    call(add('iframe', (f) => f.src = 'javascript:0').RTCPeerConnection, ports[10]);
    const object = add('object', (o) => { o.type = 'text/html'; o.data = 'about:blank'; });
    call(add('iframe', (f) => f.src = '/slow').RTCPeerConnection, ports[13]);
    await sleep(300);
    call(later.RTCPeerConnection, ports[3]);
    call(object?.RTCPeerConnection, ports[11]);
    document.title = 'ready';
  };
</script>"#;

/// The ways that work where calls are allowed. The others never do: one name does not
/// exist, and this browser does not load `srcdoc`, `blob:` and `data:` frames.
const WORKING: &[usize] = &[0, 2, 3, 4, 9, 10, 11, 12, 13, 14];
const NONE: &[usize] = &[];

struct Calls {
    bench: Bench,
    server: Server,
    /// One for each way.
    sockets: Vec<UdpSocket>,
}

impl Calls {
    fn new(allowed: &[&str]) -> Self {
        let bind = |_| {
            let socket = UdpSocket::bind("127.0.0.1:0").expect("a free local port");
            socket.set_nonblocking(true).expect("socket");
            socket
        };
        let sockets: Vec<_> = (0..15).map(bind).collect();
        let port = |socket: &UdpSocket| socket.local_addr().expect("address").port();
        let html =
            CALLS.replace("PORTS", &format!("{:?}", sockets.iter().map(port).collect::<Vec<_>>()));
        let server = Server::start(move |r| match r.path.as_str() {
            "/" => {
                let host = r.header("Host").expect("host");
                let (name, port) = host.split_once(':').expect("port");
                let other = if name == "localhost" { "127.0.0.1" } else { "localhost" };
                Response::html(html.replace("OTHER", &format!("{other}:{port}")))
            }
            // Until it arrives, there is an empty document.
            "/slow" => Response::html("").after(Duration::from_secs(1)),
            _ => Response::html(
                "<script>document.write(decodeURIComponent(location.hash.slice(1)))</script>",
            ),
        });
        let bench = Bench::new();
        let calls = allowed.iter().map(ToString::to_string).collect();
        bench.engine.set_exceptions(Exceptions { calls, ..Exceptions::default() });
        Self { bench, server, sockets }
    }

    /// Tries all ways on the page that is open, and tells from which ones a packet came.
    fn that_get_out(&self) -> Vec<usize> {
        let arrived = |socket: &UdpSocket| {
            std::iter::from_fn(|| socket.recv(&mut [0; 2000]).ok()).count() > 0
        };
        // Late packets of the page before.
        self.sockets.iter().for_each(|socket| _ = arrived(socket));
        for (button, title) in [("#try", "ready"), ("#blank", "popup 12"), ("#slow", "popup 14")] {
            self.bench.click(button);
            let is_done = || self.bench.state(self.bench.page).title.raw() == title;
            assert!(wait_until(is_done), "{button} did not end");
        }
        pump_for(Duration::from_secs(2));
        let out = (0..self.sockets.len()).filter(|&way| arrived(&self.sockets[way])).collect();
        // Connections go on in a window that stays open.
        for event in self.bench.events.take() {
            if let Event::WindowOpened { opened, .. } = event {
                self.bench.engine.close_page(opened).expect("close");
            }
        }
        out
    }
}

pub fn calls_are_off() {
    // Names of other sites do not help.
    for allowed in [&[][..], &["other.test", "27.0.0.1"]] {
        let calls = Calls::new(allowed);
        calls.bench.open(&calls.server.url("/"));
        assert_eq!(calls.that_get_out(), NONE, "{allowed:?}");
    }
}

pub fn calls_work_where_the_user_wants_them() {
    let calls = Calls::new(&["127.0.0.1"]);
    let b = &calls.bench;
    let (allowed, other) = (calls.server.url("/"), calls.server.other_site_url("/"));
    for (address, ways) in
        [(&other, NONE), (&allowed, WORKING), (&other, NONE), (&allowed, WORKING)]
    {
        b.open(address);
        assert_eq!(calls.that_get_out(), ways, "{address}");
    }
    for (go, ways) in
        [(WebKitEngine::back as fn(&WebKitEngine, _) -> _, NONE), (WebKitEngine::forward, WORKING)]
    {
        b.events.borrow_mut().clear();
        go(&b.engine, b.page).expect("history");
        b.wait_loaded(b.page);
        assert_eq!(calls.that_get_out(), ways);
    }

    let server = page(
        "<title>wait</title><script>(async () => {
           const [a, b] = [new RTCPeerConnection(), new RTCPeerConnection()];
           a.onicecandidate = (e) => b.addIceCandidate(e.candidate);
           b.onicecandidate = (e) => a.addIceCandidate(e.candidate);
           b.ondatachannel = (e) => e.channel.onmessage = (m) => document.title = m.data;
           const channel = a.createDataChannel('x');
           channel.onopen = () => channel.send('it works');
           await a.setLocalDescription();
           await b.setRemoteDescription(a.localDescription);
           await b.setLocalDescription();
           await a.setRemoteDescription(b.localDescription);
         })().catch((e) => document.title = e.name)</script>",
    );
    let b = Bench::new();
    b.open(&server.url("/"));
    assert!(b.title_becomes("TypeError"), "{:?}", b.state(b.page).title);
    // The port of a site does not matter.
    let calls = vec![server.host()];
    b.engine.set_exceptions(Exceptions { calls, ..Exceptions::default() });
    b.events.borrow_mut().clear();
    b.engine.reload(b.page).expect("reload");
    b.wait_loaded(b.page);
    assert!(b.title_becomes("it works"), "{:?}", b.state(b.page).title);
}

/// The names on the list, without the numbers among them.
fn list() -> Vec<String> {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../lists/trackers.txt");
    let text = std::fs::read_to_string(file).expect("the list");
    let is_name = |line: &&str| line.ends_with(|c: char| c.is_ascii_lowercase());
    text.lines().filter(is_name).map(str::to_owned).collect()
}

/// 100 names from everywhere on the list. Each `start` gives others.
fn some_of(list: &[String], start: usize) -> Vec<String> {
    list.iter().skip(start).step_by(list.len() / 100 - 1).take(100).cloned().collect()
}

/// A page that asks each host for something, in eight different ways.
fn asks(hosts: &[String]) -> String {
    let ways = [
        "<img src='http://HOST/x'>",
        "<script src='https://a.HOST/x'></script>",
        "<link rel=stylesheet href='http://a.b.HOST/x'>",
        "<iframe src='https://HOST/x'></iframe>",
        "<script>fetch('http://HOST:81/x', { mode: 'no-cors' }).catch(() => 0)</script>",
        "<script>new WebSocket('wss://HOST/x')</script>",
        "<script>navigator.sendBeacon('https://HOST/x', 'x')</script>",
        "<script>new Image().src = 'https://HOST/x'</script>",
    ];
    let ask = |(number, host): (usize, &String)| ways[number % ways.len()].replace("HOST", host);
    hosts.iter().enumerate().map(ask).collect()
}

/// How many of these hosts were asked for, or a host below them.
fn asked(server: &Server, hosts: &[String]) -> usize {
    let proxied = server.proxied_hosts();
    let is_asked = |host: &&String| {
        proxied.iter().filter_map(|one| one.split(':').next()).any(|one| {
            one.strip_suffix(host.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
    };
    hosts.iter().filter(is_asked).count()
}

pub fn trackers_are_blocked() {
    let list = list();
    let batches: Vec<_> = (0..5).map(|n| some_of(&list, n * 100 + 7)).collect();
    // Half of the good names only look like one on the list.
    let known: HashSet<_> = list.iter().collect();
    let look_alikes =
        batches[4].iter().flat_map(|name| [format!("x{name}"), format!("{name}.example")]);
    let look_alikes = look_alikes.filter(|name| !known.contains(name)).take(50);
    let good: Vec<_> = look_alikes.chain((0..50).map(|n| format!("site{n}.example"))).collect();

    let end = |n| asks(&[format!("end{n}.example")]);
    let pages = [
        asks(&batches[0]) + &asks(&good),
        asks(&batches[1]) + &end(1),
        asks(&batches[2]) + &end(2),
        "<img src=/x?own>".to_owned(),
    ];
    let server = Server::start(move |r| {
        let number = r.path.strip_prefix("/page/").and_then(|n| n.parse::<usize>().ok());
        Response::html(number.map_or("x".into(), |n| format!("<title>{n}</title>{}", pages[n])))
    });
    let b = Bench::new();
    assert!(b.engine.wait_for_trackers(), "there is no list");
    assert_eq!(b.engine.blocks_trackers(), Some(true));
    send_everything_to(&server, &b.engine.view(b.page).expect("view"));
    let wait_for_end = |n| {
        let end = [format!("end{n}.example")];
        assert!(wait_until(|| asked(&server, &end) == 1), "page {n}");
        pump_for(Duration::from_millis(500));
    };

    b.open("http://shop.example/page/0");
    assert!(wait_until(|| asked(&server, &good) == 100), "{} of 100", asked(&server, &good));
    pump_for(Duration::from_millis(500));
    assert_eq!(asked(&server, &batches[0]), 0);
    // What the page itself wanted to show is counted. Requests by its scripts are not.
    let counted = |n: &usize| [0, 1, 2].contains(&(n % 8));
    let expected: BTreeSet<_> = (0..100).filter(counted).map(|n| batches[0][n].clone()).collect();
    let blocked = || b.state(b.page).blocked.into_iter().collect::<BTreeSet<_>>();
    assert!(wait_until(|| blocked() == expected), "{:?}", blocked());

    // The user turns it off for one site.
    let trackers = vec!["allowed.example".into()];
    b.engine.set_exceptions(Exceptions { trackers, ..Exceptions::default() });
    b.open("http://www.allowed.example/page/1");
    wait_for_end(1);
    let all = || asked(&server, &batches[1]);
    assert!(wait_until(|| all() == 100), "{} of 100", all());
    assert_eq!(blocked(), BTreeSet::new());
    // It is on again for the next site.
    b.open("http://shop.example/page/2");
    wait_for_end(2);
    assert_eq!(asked(&server, &batches[2]), 0);

    // Also when a page comes back from memory.
    let mut names = batches[3].iter();
    let mut asks_now = || {
        let name = names.next().expect("a name");
        b.script(&format!("new Image().src = 'http://{name}/x'"));
        pump_for(Duration::from_millis(500));
        asked(&server, std::slice::from_ref(name)) == 1
    };
    assert!(!asks_now());
    for (go, is_allowed) in
        [(WebKitEngine::back as fn(&WebKitEngine, _) -> _, true), (WebKitEngine::forward, false)]
    {
        b.events.borrow_mut().clear();
        go(&b.engine, b.page).expect("history");
        b.wait_loaded(b.page);
        assert_eq!(asks_now(), is_allowed);
    }

    // A tracker's own site works.
    let own = &batches[3][50];
    b.open(&format!("http://{own}/page/3"));
    let is_own = |r: &Request| r.path == "/x?own" && r.header("Host") == Some(own);
    assert!(wait_until(|| server.requests("/x").iter().any(is_own)));
}
