// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The icon of a site as 64 by 64 dots of red, green, blue and alpha. The process of the page
// opens the file, so the browser itself never has to read one that comes from a site.
//
// Do not use `fetch` here. WebKit takes a script of ours for a click of the user, and after a
// `fetch` the page keeps that for seconds. It could open windows and fill the screen.
const size = 64, links = [...document.querySelectorAll('link[rel~="icon" i][href]')];
const wide = (link) => (/svg/i.test(link.type + link.href) ? 1 : parseInt(link.sizes[0]) || 16);
const rank = (link) => (wide(link) >= size ? wide(link) : 10000 - wide(link));
const fits = (link) => !link.media || matchMedia(link.media).matches;
const best = links.filter(fits).sort((a, b) => rank(a) - rank(b))[0];
const load = async (address) => {
  const image = new Image();
  image.crossOrigin = 'anonymous';
  image.src = address;
  await image.decode();
  return image;
};
const usual = () => load('/favicon.ico');
const image = await (best ? load(best.href).catch(usual) : usual());
// It reads the dots back, so the graphics chip is of no use. Some virtual Macs have none.
const brush = new OffscreenCanvas(size, size).getContext('2d', { willReadFrequently: true });
brush.drawImage(image, 0, 0, size, size);
return Array.from(brush.getImageData(0, 0, size, size).data);
