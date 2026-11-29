import { mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateRawSync } from "node:zlib";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const src = join(root, "extension");
const out = join(root, "dist", "store");
const FIREFOX_ID = "splitload@splitload.app";

const targets = {
  chrome(manifest) {
    // magaza key alanini kabul etmiyo, kendi id sini veriyo
    delete manifest.key;
    return manifest;
  },
  firefox(manifest) {
    delete manifest.key;
    delete manifest.minimum_chrome_version;
    manifest.background = { scripts: ["background.js"] };
    manifest.browser_specific_settings = { gecko: { id: FIREFOX_ID, strict_min_version: "128.0" } };
    return manifest;
  },
};

function walk(dir) {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    if (name.startsWith(".")) return [];
    return statSync(full).isDirectory() ? walk(full) : [full];
  });
}

function zip(entries) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const { name, data } of entries) {
    const nameBuf = Buffer.from(name, "utf8");
    const packed = deflateRawSync(data, { level: 9 });
    const crc = crc32(data);

    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6);
    local.writeUInt16LE(8, 8);
    local.writeUInt16LE(0, 10);
    local.writeUInt16LE(0x21, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(packed.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBuf.length, 26);
    local.writeUInt16LE(0, 28);
    locals.push(local, nameBuf, packed);

    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(0x0800, 8);
    central.writeUInt16LE(8, 10);
    central.writeUInt16LE(0, 12);
    central.writeUInt16LE(0x21, 14);
    central.writeUInt32LE(crc, 16);
    central.writeUInt32LE(packed.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(nameBuf.length, 28);
    central.writeUInt32LE(offset, 42);
    centrals.push(central, nameBuf);

    offset += local.length + nameBuf.length + packed.length;
  }
  const dir = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(dir.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, dir, end]);
}

function check(manifest) {
  const icons = Object.values(manifest.icons ?? {});
  for (const icon of icons) {
    if (!statSync(join(src, icon), { throwIfNoEntry: false })) throw new Error(`missing icon ${icon}`);
  }
  for (const locale of readdirSync(join(src, "_locales"))) {
    const messages = JSON.parse(readFileSync(join(src, "_locales", locale, "messages.json"), "utf8"));
    if (messages.description.message.length > 132) throw new Error(`${locale} description is over 132 chars`);
    if (messages.name.message.length > 75) throw new Error(`${locale} name is over 75 chars`);
  }
}

const base = JSON.parse(readFileSync(join(src, "manifest.json"), "utf8"));
check(base);
mkdirSync(out, { recursive: true });

const files = walk(src)
  .filter((f) => !f.endsWith("manifest.json"))
  .sort()
  .map((f) => ({ name: relative(src, f).split(sep).join("/"), data: readFileSync(f) }));

for (const [target, transform] of Object.entries(targets)) {
  const manifest = transform(structuredClone(base));
  const entries = [{ name: "manifest.json", data: Buffer.from(JSON.stringify(manifest, null, 2)) }, ...files];
  const file = join(out, `splitload-${target}-${base.version}.zip`);
  writeFileSync(file, zip(entries));
  console.log(`${relative(root, file)}  ${entries.length} files  ${(statSync(file).size / 1024).toFixed(1)} KB`);
}
