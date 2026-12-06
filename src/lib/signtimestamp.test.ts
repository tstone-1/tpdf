import { describe, expect, it } from "vitest";

import { AUTHORITY_KEY } from "./validationdata";
import wording from "../../src-tauri/testdata/cli/wording.json";
import {
  CHOICE_KEY,
  LONG_TERM_KEY,
  MAX_URL_CHARS,
  SERVERS,
  addressProblem,
  noStamp,
  PRESELECTED,
  preselectedStamp,
  readLongTerm,
  readStampChoice,
  stampUrl,
  writeLongTerm,
  writeStampChoice,
} from "./signtimestamp";

/** A storage double holding `raw` under the key, or throwing. */
function holding(raw: string | null, throws = false) {
  return () => ({
    getItem: (key: string) => {
      if (throws) throw new Error("storage refused");
      return key === CHOICE_KEY ? raw : null;
    },
    setItem: () => {
      if (throws) throw new Error("storage refused");
    },
  });
}

describe("the timestamp authorities", () => {
  it("are the backend's list, name for name and address for address", () => {
    expect(SERVERS).toEqual(wording.timestamp_servers);
  });

  it("are asked only when chosen or preselected: a signing preselects one, nothing else does", () => {
    // What every caller but a signing gets for a reader who never chose.
    expect(readStampChoice(holding(null))).toEqual(noStamp());
    expect(stampUrl(noStamp())).toBeNull();
    // A signing: one of the list, asked over HTTPS, for a reader who never
    // chose and for no other --- a remembered none stays none, and so does
    // storage that throws or holds what tpdf did not write.
    expect(PRESELECTED).toBe("sectigo");
    expect(readStampChoice(holding(null), undefined, preselectedStamp)).toEqual(preselectedStamp());
    expect(stampUrl(preselectedStamp())).toBe("https://timestamp.sectigo.com");
    expect(stampUrl(preselectedStamp())).toBe(SERVERS.find((s) => s.name === PRESELECTED)?.url);
    expect(
      readStampChoice(holding(JSON.stringify(noStamp())), undefined, preselectedStamp),
    ).toEqual(noStamp());
    expect(readStampChoice(holding(null, true), undefined, preselectedStamp)).toEqual(noStamp());
    expect(readStampChoice(holding("not json"), undefined, preselectedStamp)).toEqual(noStamp());
    for (const server of SERVERS) {
      expect(stampUrl({ server: server.name, url: "" })).toBe(server.url);
    }
  });
});

describe("the remembered choice", () => {
  it("reads back what was written", () => {
    let kept: string | null = null;
    const storage = () => ({
      getItem: () => kept,
      setItem: (_key: string, value: string) => {
        kept = value;
      },
    });
    expect(writeStampChoice({ server: "other", url: "  https://tsa.example/  " }, storage)).toBe(
      true,
    );
    expect(readStampChoice(storage)).toEqual({ server: "other", url: "https://tsa.example/" });
  });

  it("clears rejected custom addresses for both preference keys, including legacy entries", () => {
    for (const key of [CHOICE_KEY, AUTHORITY_KEY]) {
      const secret = { server: SERVERS[0]!.name, url: "https://demo:example@tsa.example/" };
      const values = new Map([[key, JSON.stringify(secret)]]);
      const storage = () => ({
        getItem: (name: string) => values.get(name) ?? null,
        setItem: (name: string, value: string) => {
          values.set(name, value);
        },
      });
      expect(readStampChoice(storage, key)).toEqual({ ...secret, url: "" });
      expect(values.get(key)).not.toContain("demo:");
      writeStampChoice(secret, storage, key);
      expect(values.get(key)).toBe(JSON.stringify({ ...secret, url: "" }));
    }
  });

  it("falls back to none, whole, for anything tpdf did not write", () => {
    for (const raw of [
      "not json",
      "null",
      "42",
      JSON.stringify({ server: "verisign", url: "" }),
      JSON.stringify({ server: 3, url: "" }),
      JSON.stringify({ server: "digicert" }),
      JSON.stringify({ server: "other", url: 7 }),
      JSON.stringify({ server: "other", url: "h".repeat(MAX_URL_CHARS + 1) }),
    ]) {
      expect(readStampChoice(holding(raw)), raw).toEqual(noStamp());
    }
    expect(readStampChoice(holding(null, true))).toEqual(noStamp());
    expect(writeStampChoice(noStamp(), holding(null, true))).toBe(false);
  });
});

describe("another authority's address", () => {
  it("is asked only over http or https, with no credentials in it", () => {
    for (const good of ["http://tsa.example", "https://tsa.example/x", "  https://tsa.example  "]) {
      expect(addressProblem(good), good).toBeNull();
    }
    for (const bad of [
      "",
      "tsa.example",
      "ftp://tsa.example/",
      "javascript:alert(1)",
      "https://user:pw@tsa.example/",
      `https://tsa.example/${"x".repeat(MAX_URL_CHARS)}`,
    ]) {
      expect(addressProblem(bad), bad).not.toBeNull();
    }
  });

  it("never turns a mistyped address into no timestamp by accident", () => {
    // `stampUrl` answers null for it --- and the chooser holds *Sign* until it
    // is fixed, which `signing.test.ts` holds.
    expect(stampUrl({ server: "other", url: "ftp://x" })).toBeNull();
    expect(stampUrl({ server: "other", url: " https://tsa.example/ " })).toBe(
      "https://tsa.example/",
    );
  });
});

describe("the remembered long-term choice", () => {
  it("is unticked until written ticked, and reads back what was written", () => {
    const store = new Map<string, string>();
    const storage = () => ({
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
    });
    expect(readLongTerm(storage)).toBe(false);
    expect(writeLongTerm(true, storage)).toBe(true);
    expect(readLongTerm(storage)).toBe(true);
    expect(writeLongTerm(false, storage)).toBe(true);
    expect(readLongTerm(storage)).toBe(false);
  });

  it("reads anything tpdf did not write, or storage that throws, as unticked", () => {
    for (const raw of ["yes", "1", "TRUE", "{}"]) {
      const storage = () => ({
        getItem: (key: string) => (key === LONG_TERM_KEY ? raw : null),
        setItem: () => {},
      });
      expect(readLongTerm(storage)).toBe(false);
    }
    expect(readLongTerm(holding(null, true))).toBe(false);
    expect(writeLongTerm(true, holding(null, true))).toBe(false);
  });
});
