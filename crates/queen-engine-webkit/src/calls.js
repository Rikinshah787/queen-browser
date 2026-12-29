// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Video call connections (WebRTC) can tell a site the real address of this Mac, also
// behind a VPN, and no block list stops them. So this takes them away from every document
// before its own scripts run, except on the sites in `allowed`. The page in the tab
// counts, not a frame inside it.
((allowed) => {
  const above = location.ancestorOrigins;
  const site = above.length ? above[above.length - 1] : self.origin;
  // Only plain operators here. A frame can get a second document after the page has changed
  // all methods in it, and a changed method could read the list.
  let name = '';
  for (let i = site.length - 1; i > 0; i--) {
    if (site[i] === '.' || site[i] === '/') {
      for (let k = 0; k < allowed.length; k++) if (allowed[k] === name) return;
    }
    // Before a colon there was only the port.
    name = site[i] === ':' ? '' : site[i] + name;
  }
  const gone = { value: undefined, writable: false, configurable: false };
  Object.defineProperty(window, 'RTCPeerConnection', gone);
  Object.defineProperty(window, 'webkitRTCPeerConnection', gone);
})
