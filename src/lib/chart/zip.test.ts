import { describe, expect, it } from "vitest";
import { crc32, dosDate, dosTime, storedZip, storedZipSize, uniqueNames } from "./zip";

interface ReadEntry {
  name: string;
  bytes: Uint8Array;
  crc: number;
  flags: number;
}

function readZip(zip: Uint8Array): ReadEntry[] {
  const view = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  const end = zip.length - 22;
  expect(view.getUint32(end, true)).toBe(0x06054b50);
  const count = view.getUint16(end + 10, true);
  let at = view.getUint32(end + 16, true);
  const decoder = new TextDecoder();
  return Array.from({ length: count }, () => {
    expect(view.getUint32(at, true)).toBe(0x02014b50);
    const flags = view.getUint16(at + 8, true);
    const crc = view.getUint32(at + 16, true);
    const size = view.getUint32(at + 24, true);
    const nameLength = view.getUint16(at + 28, true);
    const local = view.getUint32(at + 42, true);
    const name = decoder.decode(zip.subarray(at + 46, at + 46 + nameLength));
    at += 46 + nameLength;
    expect(view.getUint32(local, true)).toBe(0x04034b50);
    const localName = view.getUint16(local + 26, true);
    const start = local + 30 + localName;
    return { name, bytes: zip.slice(start, start + size), crc, flags };
  });
}

describe("storedZip", () => {
  it("computes the standard CRC-32 check value", () => {
    expect(crc32(new TextEncoder().encode("123456789"))).toBe(0xcbf43926);
    expect(crc32(new Uint8Array())).toBe(0);
  });

  it("stores every file whole, in order, under its UTF-8 name, starting with a local file header", () => {
    const first = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1, 2, 3]);
    const second = new TextEncoder().encode("second file");
    const zip = storedZip([
      { name: "North push - 1 Spawn.png", bytes: first },
      { name: "Tears of the Desert - 2 Push · late.png", bytes: second },
    ]);
    expect(Array.from(zip.subarray(0, 4))).toEqual([0x50, 0x4b, 0x03, 0x04]);
    const entries = readZip(zip);
    expect(entries.map((entry) => entry.name)).toEqual(["North push - 1 Spawn.png", "Tears of the Desert - 2 Push · late.png"]);
    expect(entries.map((entry) => Array.from(entry.bytes))).toEqual([Array.from(first), Array.from(second)]);
    expect(entries.map((entry) => entry.crc)).toEqual([crc32(first), crc32(second)]);
    expect(entries.every((entry) => entry.flags === 0x0800)).toBe(true);
  });

  it("knows an archive's size from its names and file sizes before any file is read", () => {
    const files = [
      { name: "North push - 1 Spawn.png", bytes: new Uint8Array(1200) },
      { name: "Тихая гавань - 1 Старт.png", bytes: new Uint8Array(37) },
    ];
    expect(storedZipSize(files.map((file) => ({ name: file.name, size: file.bytes.length })))).toBe(storedZip(files).length);
    expect(storedZipSize([])).toBe(storedZip([]).length);
  });

  it("dates files in the MS-DOS format zip readers expect", () => {
    const when = new Date(2026, 11, 14, 9, 30, 41);
    expect(dosTime(when)).toBe((9 << 11) | (30 << 5) | 20);
    expect(dosDate(when)).toBe((46 << 9) | (12 << 5) | 14);
  });
});

describe("uniqueNames", () => {
  it("numbers repeated names before the extension, ignoring letter case", () => {
    expect(uniqueNames(["Plan - 1 Spawn.png", "plan - 1 spawn.png", "Plan - 1 Spawn.png", "Other.png"])).toEqual([
      "Plan - 1 Spawn.png",
      "plan - 1 spawn (2).png",
      "Plan - 1 Spawn (3).png",
      "Other.png",
    ]);
  });

  it("skips a number another file already holds", () => {
    expect(uniqueNames(["Cap rush.png", "Cap rush (2).png", "Cap rush.png"])).toEqual([
      "Cap rush.png",
      "Cap rush (2).png",
      "Cap rush (3).png",
    ]);
  });
});
