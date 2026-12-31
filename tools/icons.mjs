// Draws every icon from the SVGs in `brand`. Run `make icons` after changing one.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { launch } from './chrome.mjs';

const browser = await launch();
const page = await browser.newPage();
const svg = (name) => readFileSync(new URL(`../brand/${name}.svg`, import.meta.url), 'utf8');

/** `fill` is how much of the square the drawing takes. A Mac wants room around it. */
async function draw(name, size, fill = 1) {
  await page.setViewportSize({ width: size, height: size });
  const side = Math.round(size * fill);
  const image = `data:image/svg+xml;base64,${Buffer.from(svg(name)).toString('base64')}`;
  await page.setContent(
    `<body style="margin:0;height:100vh;display:grid;place-items:center"><img src="${image}" width="${side}" height="${side}">`,
  );
  return page.screenshot({ omitBackground: true });
}

/** Windows shows the small ones in lists and the taskbar, where two stripes would be a smudge. */
const windows = [];
for (const size of [16, 24, 32, 48, 64, 128, 256])
  windows.push([size, await draw(size < 48 ? 'small' : 'icon', size)]);
const head = Buffer.alloc(6 + 16 * windows.length);
head.writeUInt16LE(1, 2);
head.writeUInt16LE(windows.length, 4);
let at = head.length;
windows.forEach(([size, png], i) => {
  const o = 6 + 16 * i;
  head[o] = head[o + 1] = size % 256;
  head.writeUInt16LE(1, o + 4);
  head.writeUInt16LE(32, o + 6);
  head.writeUInt32LE(png.length, o + 8);
  head.writeUInt32LE(at, o + 12);
  at += png.length;
});

const mac = [];
for (const [kind, size] of [
  ['ic11', 32],
  ['ic12', 64],
  ['ic07', 128],
  ['ic08', 256],
  ['ic09', 512],
  ['ic10', 1024],
]) {
  const png = await draw('icon', size, 0.82);
  const part = Buffer.alloc(8);
  part.write(kind);
  part.writeUInt32BE(png.length + 8, 4);
  mac.push(part, png);
}
const all = Buffer.concat(mac);
const start = Buffer.alloc(8);
start.write('icns');
start.writeUInt32BE(all.length + 8, 4);

const out = new URL('../app/icons/', import.meta.url);
mkdirSync(out, { recursive: true });
writeFileSync(new URL('icon.ico', out), Buffer.concat([head, ...windows.map(([, png]) => png)]));
writeFileSync(new URL('icon.icns', out), Buffer.concat([start, all]));
for (const size of [32, 128, 256])
  writeFileSync(new URL(`${size}.png`, out), await draw('icon', size));
await browser.close();
