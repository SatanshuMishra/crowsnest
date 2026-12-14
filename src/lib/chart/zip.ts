export interface ZipEntry {
  name: string;
  bytes: Uint8Array;
}

const LOCAL_HEADER = 0x04034b50;
const CENTRAL_HEADER = 0x02014b50;
const END_OF_DIRECTORY = 0x06054b50;
const ZIP_VERSION = 20;
const UTF8_NAMES = 0x0800;
const STORED = 0;
const LOCAL_HEADER_SIZE = 30;
const CENTRAL_HEADER_SIZE = 46;
const END_OF_DIRECTORY_SIZE = 22;
const DOS_EPOCH_YEAR = 1980;

const CRC_TABLE = Uint32Array.from({ length: 256 }, (_, index) =>
  Array.from({ length: 8 }).reduce<number>((crc) => (crc & 1 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1), index),
);

export function crc32(bytes: Uint8Array): number {
  let crc = 0xffffffff;
  for (const byte of bytes) crc = (CRC_TABLE[(crc ^ byte) & 0xff] ?? 0) ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

export function dosTime(when: Date): number {
  return (when.getHours() << 11) | (when.getMinutes() << 5) | Math.floor(when.getSeconds() / 2);
}

export function dosDate(when: Date): number {
  return ((Math.max(when.getFullYear(), DOS_EPOCH_YEAR) - DOS_EPOCH_YEAR) << 9) | ((when.getMonth() + 1) << 5) | when.getDate();
}

export function uniqueNames(names: readonly string[]): string[] {
  const taken = new Set<string>();
  return names.map((name) => {
    const dot = name.lastIndexOf(".");
    const stem = dot > 0 ? name.slice(0, dot) : name;
    const extension = dot > 0 ? name.slice(dot) : "";
    const free = (copy: number): string => (copy === 1 ? name : `${stem} (${copy})${extension}`);
    let copy = 1;
    while (taken.has(free(copy).toLowerCase())) copy += 1;
    const chosen = free(copy);
    taken.add(chosen.toLowerCase());
    return chosen;
  });
}

interface Prepared {
  name: Uint8Array;
  bytes: Uint8Array;
  crc: number;
  offset: number;
}

export function storedZip(entries: readonly ZipEntry[], when: Date = new Date()): Uint8Array {
  const encoder = new TextEncoder();
  const time = dosTime(when);
  const date = dosDate(when);
  const prepared = entries.reduce<Prepared[]>((list, entry) => {
    const last = list.at(-1);
    const offset = last ? last.offset + LOCAL_HEADER_SIZE + last.name.length + last.bytes.length : 0;
    return [...list, { name: encoder.encode(entry.name), bytes: entry.bytes, crc: crc32(entry.bytes), offset }];
  }, []);
  const localSize = prepared.reduce((sum, entry) => sum + LOCAL_HEADER_SIZE + entry.name.length + entry.bytes.length, 0);
  const centralSize = prepared.reduce((sum, entry) => sum + CENTRAL_HEADER_SIZE + entry.name.length, 0);
  const output = new Uint8Array(localSize + centralSize + END_OF_DIRECTORY_SIZE);
  const view = new DataView(output.buffer);
  let at = 0;
  const u16 = (value: number): void => {
    view.setUint16(at, value, true);
    at += 2;
  };
  const u32 = (value: number): void => {
    view.setUint32(at, value, true);
    at += 4;
  };
  const raw = (bytes: Uint8Array): void => {
    output.set(bytes, at);
    at += bytes.length;
  };
  const shared = (entry: Prepared): void => {
    u16(ZIP_VERSION);
    u16(UTF8_NAMES);
    u16(STORED);
    u16(time);
    u16(date);
    u32(entry.crc);
    u32(entry.bytes.length);
    u32(entry.bytes.length);
    u16(entry.name.length);
    u16(0);
  };
  prepared.forEach((entry) => {
    u32(LOCAL_HEADER);
    shared(entry);
    raw(entry.name);
    raw(entry.bytes);
  });
  prepared.forEach((entry) => {
    u32(CENTRAL_HEADER);
    u16(ZIP_VERSION);
    shared(entry);
    u16(0);
    u16(0);
    u16(0);
    u32(0);
    u32(entry.offset);
    raw(entry.name);
  });
  u32(END_OF_DIRECTORY);
  u16(0);
  u16(0);
  u16(prepared.length);
  u16(prepared.length);
  u32(centralSize);
  u32(localSize);
  u16(0);
  return output;
}
