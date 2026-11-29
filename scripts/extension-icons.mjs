import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";

const out = join(dirname(fileURLToPath(import.meta.url)), "..", "extension", "icons");

// 16 birimlik izgara, uygulamadaki logo ile ayni seritler ama zemin yok
const TRACK = [128, 128, 128, 0.38];
const bars = [
  { y: 2.5, parts: [[1, 15, TRACK], [1, 11, [229, 72, 59, 1]]] },
  { y: 6.5, parts: [[1, 15, TRACK], [1, 6.5, [232, 185, 40, 1]], [8, 11.5, [232, 185, 40, 1]]] },
  { y: 10.5, parts: [[1, 15, TRACK], [1, 13.5, [58, 196, 107, 1]]] },
];
const H = 3;

function inside(x, y, x0, x1, y0) {
  const r = H / 2;
  if (y < y0 || y > y0 + H) return false;
  const cy = y0 + r;
  if (x < x0 + r) return (x - (x0 + r)) ** 2 + (y - cy) ** 2 <= r * r;
  if (x > x1 - r) return (x - (x1 - r)) ** 2 + (y - cy) ** 2 <= r * r;
  return true;
}

function render(size) {
  const ss = 8;
  const px = new Float64Array(size * size * 4);
  for (let py = 0; py < size; py++) {
    for (let pxx = 0; pxx < size; pxx++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let sy = 0; sy < ss; sy++) {
        for (let sx = 0; sx < ss; sx++) {
          const x = ((pxx + (sx + 0.5) / ss) / size) * 16;
          const y = ((py + (sy + 0.5) / ss) / size) * 16;
          let c = null;
          for (const bar of bars) for (const [x0, x1, col] of bar.parts) if (inside(x, y, x0, x1, bar.y)) c = col;
          if (c) {
            r += c[0] * c[3];
            g += c[1] * c[3];
            b += c[2] * c[3];
            a += c[3];
          }
        }
      }
      const i = (py * size + pxx) * 4;
      px[i + 3] = a / (ss * ss);
      if (a > 0) {
        px[i] = r / a;
        px[i + 1] = g / a;
        px[i + 2] = b / a;
      }
    }
  }
  return px;
}

const CRC = new Int32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c;
});

function crc32(buf) {
  let c = -1;
  for (const byte of buf) c = CRC[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ -1) >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}

function png(size) {
  const px = render(size);
  const raw = Buffer.alloc(size * (size * 4 + 1));
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const i = (y * size + x) * 4;
      const o = y * (size * 4 + 1) + 1 + x * 4;
      raw[o] = Math.round(px[i]);
      raw[o + 1] = Math.round(px[i + 1]);
      raw[o + 2] = Math.round(px[i + 2]);
      raw[o + 3] = Math.round(px[i + 3] * 255);
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

for (const size of [16, 32, 48, 128]) {
  writeFileSync(join(out, `${size}.png`), png(size));
  console.log(`icons/${size}.png`);
}
