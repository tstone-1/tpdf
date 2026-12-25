import { describe, expect, it } from "vitest";
import { formatBytes } from "./bytes";

describe("a byte count as the window prints it", () => {
  it("prints American English by default", () => {
    expect(formatBytes(512)).toBe("512 bytes");
    expect(formatBytes(9_123_456)).toBe("8.7 MB (9,123,456 bytes)");
    expect(formatBytes(-1)).toBe("unknown");
  });

  it("prints Turkish with a decimal comma and a thousands point", () => {
    expect(formatBytes(9_123_456, "tr-TR")).toBe("8,7 MB (9.123.456 bayt)");
    expect(formatBytes(1, "tr-TR")).toBe("1 bayt");
    expect(formatBytes(Number.NaN, "tr-TR")).toBe("bilinmiyor");
  });

  it("prints German with a decimal comma and a thousands point", () => {
    expect(formatBytes(512, "de-DE")).toBe("512 Bytes");
    expect(formatBytes(9_123_456, "de-DE")).toBe("8,7 MB (9.123.456 Bytes)");
    expect(formatBytes(894_000, "de-DE")).toBe("873 KB (894.000 Bytes)");
    expect(formatBytes(Number.NaN, "de-DE")).toBe("unbekannt");
  });

  it("says one byte in the singular, and no other count", () => {
    // Mutation: `whole === 1` -> `true` or `false` -> red.
    expect(formatBytes(1)).toBe("1 byte");
    expect(formatBytes(1, "de-DE")).toBe("1 Byte");
    expect(formatBytes(0)).toBe("0 bytes");
    expect(formatBytes(2)).toBe("2 bytes");
  });
});
