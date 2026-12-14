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
  const crc = bytes.reduce((value, byte) => (CRC_TABLE[(value ^ byte) & 0xff] ?? 0) ^ (value >>> 8), 0xffffffff);
  return (crc ^ 0xffffffff) >>> 0;
}

export function dosTime(when: Date): number {
  return (when.getHours() << 11) | (when.getMinutes() << 5) | Math.floor(when.getSeconds() / 2);
}

export function dosDate(when: Date): number {
  return ((Math.max(when.getFullYear(), DOS_EPOCH_YEAR) - DOS_EPOCH_YEAR) << 9) | ((when.getMonth() + 1) << 5) | when.getDate();
}

export function uniqueNames(names: readonly string[]): string[] {
  return names.reduce<string[]>((chosen, name) => {
    const taken = new Set(chosen.map((value) => value.toLowerCase()));
    const dot = name.lastIndexOf(".");
    const stem = dot > 0 ? name.slice(0, dot) : name;
    const extension = dot > 0 ? name.slice(dot) : "";
    const free = (copy: number): string => {
      const candidate = copy === 1 ? name : `${stem} (${copy})${extension}`;
      return taken.has(candidate.toLowerCase()) ? free(copy + 1) : candidate;
    };
    return [...chosen, free(1)];
  }, []);
}

export interface ZipEntrySize {
  name: string;
  size: number;
}

const NAME_ENCODER = new TextEncoder();

export function storedZipSize(entries: readonly ZipEntrySize[]): number {
  return entries.reduce(
    (sum, entry) => sum + LOCAL_HEADER_SIZE + CENTRAL_HEADER_SIZE + 2 * NAME_ENCODER.encode(entry.name).length + entry.size,
    END_OF_DIRECTORY_SIZE,
  );
}

class LittleEndianWriter {
  readonly bytes: Uint8Array;
  readonly #view: DataView;
  #at = 0;

  constructor(size: number) {
    this.bytes = new Uint8Array(size);
    this.#view = new DataView(this.bytes.buffer);
  }

  u16(value: number): this {
    this.#view.setUint16(this.#at, value, true);
    this.#at += 2;
    return this;
  }

  u32(value: number): this {
    this.#view.setUint32(this.#at, value, true);
    this.#at += 4;
    return this;
  }

  raw(bytes: Uint8Array): this {
    this.bytes.set(bytes, this.#at);
    this.#at += bytes.length;
    return this;
  }
}

interface Prepared {
  name: Uint8Array;
  bytes: Uint8Array;
  crc: number;
  offset: number;
}

export function storedZip(entries: readonly ZipEntry[], when: Date = new Date()): Uint8Array {
  const time = dosTime(when);
  const date = dosDate(when);
  const prepared = entries.reduce<Prepared[]>((list, entry) => {
    const last = list.at(-1);
    const offset = last ? last.offset + LOCAL_HEADER_SIZE + last.name.length + last.bytes.length : 0;
    return [...list, { name: NAME_ENCODER.encode(entry.name), bytes: entry.bytes, crc: crc32(entry.bytes), offset }];
  }, []);
  const localSize = prepared.reduce((sum, entry) => sum + LOCAL_HEADER_SIZE + entry.name.length + entry.bytes.length, 0);
  const centralSize = prepared.reduce((sum, entry) => sum + CENTRAL_HEADER_SIZE + entry.name.length, 0);
  const writer = new LittleEndianWriter(localSize + centralSize + END_OF_DIRECTORY_SIZE);
  const shared = (entry: Prepared): LittleEndianWriter =>
    writer
      .u16(ZIP_VERSION)
      .u16(UTF8_NAMES)
      .u16(STORED)
      .u16(time)
      .u16(date)
      .u32(entry.crc)
      .u32(entry.bytes.length)
      .u32(entry.bytes.length)
      .u16(entry.name.length)
      .u16(0);
  prepared.forEach((entry) => {
    writer.u32(LOCAL_HEADER);
    shared(entry).raw(entry.name).raw(entry.bytes);
  });
  prepared.forEach((entry) => {
    writer.u32(CENTRAL_HEADER).u16(ZIP_VERSION);
    shared(entry).u16(0).u16(0).u16(0).u32(0).u32(entry.offset).raw(entry.name);
  });
  writer.u32(END_OF_DIRECTORY).u16(0).u16(0).u16(prepared.length).u16(prepared.length).u32(centralSize).u32(localSize).u16(0);
  return writer.bytes;
}
