#!/usr/bin/env node
// Icon app của TFT Overlay: chữ T vàng nằm giữa hai mũi tên vòng (dấu đổi lại / roll), nền trong suốt. Hình tự vẽ, không dùng
// logo của Riot. Vẽ bằng mã (tô đa giác theo hàng quét, khử răng cưa 4×4), phần PNG / ICO bê từ pix. Sinh lại (kết quả đã
// commit, build không gọi):
//   node packaging/icons/gen-icons.mjs
// Ra: packaging/windows/tft-overlay.ico (16–256), packaging/icons/tft-overlay-256.png, packaging/icons/tft-overlay.svg.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const pkg = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));

// ---- Hình (lưới 48, y hướng xuống) ----

const CENTER = 24;
const RING_COLORS = ['#F7C23A', '#C97F14'];
const T_COLORS = ['#FFD452', '#E2930F'];

// Một nửa vòng: cung quay theo chiều kim đồng hồ, đầu là mũi tên. Nửa kia là chính nó xoay 180°.
function arrowPoly({ radius, width, from, to, headLength, headWidth }) {
  const at = (deg, r) => { const a = (deg * Math.PI) / 180; return [CENTER + r * Math.cos(a), CENTER + r * Math.sin(a)]; };
  const steps = 48;
  const arc = (r, a, b) => Array.from({ length: steps + 1 }, (_, i) => at(a + ((b - a) * i) / steps, r));
  const tip = to + (headLength / radius) * (180 / Math.PI);
  return [
    ...arc(radius + width / 2, from, to),
    at(to, radius + headWidth / 2), at(tip, radius), at(to, radius - headWidth / 2),
    ...arc(radius - width / 2, to, from),
  ];
}
const turned = (poly) => poly.map(([x, y]) => [2 * CENTER - x, 2 * CENTER - y]);

// Chữ T có hai chân ngắn ở đầu thanh ngang.
function letterPoly({ left, top, bar, foot, stem, bottom }) {
  const right = 2 * CENTER - left, s = stem / 2, f = foot;
  return [
    [left, top], [right, top], [right - 0.6, top + bar + f], [right - bar * 0.55, top + bar + f * 0.2], [CENTER + s, top + bar],
    [CENTER + s, bottom - 1.8], [CENTER, bottom], [CENTER - s, bottom - 1.8],
    [CENTER - s, top + bar], [left + bar * 0.55, top + bar + f * 0.2], [left + 0.6, top + bar + f],
  ];
}

// Cỡ nhỏ (thanh tác vụ, Task Manager) cần nét dày hơn để còn đọc được chữ T.
function shapes(size) {
  const small = size <= 24;
  const ring = arrowPoly(small
    ? { radius: 19.5, width: 5, from: 200, to: 312, headLength: 11, headWidth: 13 }
    : { radius: 19.5, width: 4.4, from: 196, to: 312, headLength: 9.5, headWidth: 12 });
  const letter = letterPoly(small
    ? { left: 12.5, top: 14.5, bar: 6, foot: 1.5, stem: 7, bottom: 36.5 }
    : { left: 13.5, top: 15, bar: 5, foot: 3, stem: 6.4, bottom: 36.5 });
  return [
    { poly: ring, stops: RING_COLORS }, { poly: turned(ring), stops: RING_COLORS },
    { poly: letter, stops: T_COLORS },
  ];
}

// ---- Tô: hàng quét chẵn-lẻ trên lưới mẫu con, rồi gộp 4×4 ----

function render(size) {
  const ss = 4, n = size * ss, scale = 48 / n;
  const buf = new Float32Array(n * n * 3);
  const hit = new Uint8Array(n * n);
  for (const { poly, stops } of shapes(size)) {
    const [a, b] = stops.map(hex);
    for (let row = 0; row < n; row++) {
      const y = (row + 0.5) * scale, t = y / 48;
      const color = a.map((v, k) => v + (b[k] - v) * t);
      const xs = [];
      for (let k = 0; k < poly.length; k++) {
        const [ax, ay] = poly[k], [bx, by] = poly[(k + 1) % poly.length];
        if ((ay <= y) !== (by <= y)) xs.push(ax + ((y - ay) / (by - ay)) * (bx - ax));
      }
      xs.sort((p, q) => p - q);
      for (let k = 0; k + 1 < xs.length; k += 2) {
        const c0 = Math.max(0, Math.ceil(xs[k] / scale - 0.5)), c1 = Math.min(n - 1, Math.floor(xs[k + 1] / scale - 0.5));
        for (let col = c0; col <= c1; col++) { const p = row * n + col; hit[p] = 1; buf.set(color, p * 3); }
      }
    }
  }
  const out = Buffer.alloc(size * size * 4);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let j = 0; j < ss; j++) {
        for (let i = 0; i < ss; i++) {
          const p = (y * ss + j) * n + (x * ss + i);
          if (!hit[p]) continue;
          r += buf[p * 3]; g += buf[p * 3 + 1]; b += buf[p * 3 + 2]; a++;
        }
      }
      const o = (y * size + x) * 4;
      if (a > 0) { out[o] = Math.round(r / a); out[o + 1] = Math.round(g / a); out[o + 2] = Math.round(b / a); }
      out[o + 3] = Math.round((a / (ss * ss)) * 255);
    }
  }
  return out;
}

// ---- PNG / ICO ----

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(buf) {
  let c = 0xffffffff;
  for (const byte of buf) c = CRC_TABLE[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, 'ascii');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, crc]);
}
function png(size) {
  const rgba = render(size);
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) rgba.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0)),
  ]);
}
function ico(images) {
  const head = Buffer.alloc(6 + 16 * images.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(images.length, 4);
  let offset = head.length;
  images.forEach(([size, data], i) => {
    const e = 6 + 16 * i;
    head[e] = size >= 256 ? 0 : size;
    head[e + 1] = size >= 256 ? 0 : size;
    head.writeUInt16LE(1, e + 4);
    head.writeUInt16LE(32, e + 6);
    head.writeUInt32LE(data.length, e + 8);
    head.writeUInt32LE(offset, e + 12);
    offset += data.length;
  });
  return Buffer.concat([head, ...images.map(([, d]) => d)]);
}

// ---- SVG (cùng hình, để xem / dùng ở nơi nhận vector) ----

function svg() {
  const gradient = (id, [a, b]) =>
    `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="0" y2="48"><stop offset="0" stop-color="${a}"/><stop offset="1" stop-color="${b}"/></linearGradient>`;
  const points = (poly) => poly.map((p) => p.map((v) => v.toFixed(2)).join(',')).join(' ');
  return [
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48">',
    `<defs>${gradient('ring', RING_COLORS)}${gradient('letter', T_COLORS)}</defs>`,
    ...shapes(256).map(({ poly, stops }) => `<polygon points="${points(poly)}" fill="url(#${stops === T_COLORS ? 'letter' : 'ring'})"/>`),
    '</svg>', '',
  ].join('\n');
}

fs.mkdirSync(path.join(pkg, 'windows'), { recursive: true });
fs.writeFileSync(path.join(pkg, 'icons/tft-overlay.svg'), svg());
fs.writeFileSync(path.join(pkg, 'icons/tft-overlay-256.png'), png(256));
fs.writeFileSync(path.join(pkg, 'windows/tft-overlay.ico'), ico([16, 20, 24, 32, 40, 48, 64, 128, 256].map((s) => [s, png(s)])));
console.log('wrote tft-overlay.svg, tft-overlay-256.png, tft-overlay.ico');
