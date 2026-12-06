import { describe, expect, it, vi } from "vitest";

import type { PageId } from "./pages";
import type { SignatureImage } from "./signature";
import type { Appearance } from "./signappearance";
import {
  NOT_WRITTEN,
  UNSAVED,
  afterSigning,
  succeeded,
  askIdentity,
  CHOOSER_INTRO,
  choiceDetail,
  keyHint,
  nothingToChoose,
  signDocument,
  signedName,
  type Choice,
  type Choices,
  type Placement,
  type SignOutcome,
  type Signed,
  type SigningShell,
} from "./signing";
import type { Verdict, Why } from "./integrity";
import { CHOICE_KEY, LONG_TERM_KEY } from "./signtimestamp";
import { LOCK_UNANSWERED } from "./signlock";
import { LOCKED, NO_CERTIFICATE, WITHOUT_CERTIFICATE } from "./signing";
import { FakeElement, installFakeDom } from "./testdom";

const choice: Choice = {
  id: "abc",
  subject: "A. Signer",
  issuer: "Example CA",
  expires: "2026-01-01 00:00:00 UTC",
  method: "ECDSA P-256",
};

/** The reader's saved visual signature, as the store answers it. */
const saved: SignatureImage = { width: 1, height: 1, rgba: [0, 0, 0, 255] };

it("uses success only for a new signature read back intact, with earlier ones intact too", async () => {
  const completed = vi.fn();
  await signDocument(shell({ completed }).shell);
  expect(completed).toHaveBeenCalledOnce();
  const signed = completed.mock.calls[0]![0] as Signed;
  expect(succeeded(signed)).toBe(true);
  expect(succeeded({ ...signed, signatures: [] })).toBe(false);
  for (const verdict of ["altered", "unchecked", "broken"] as const) {
    const bad = {
      ...signed.signatures[0]!,
      integrity: { ...signed.signatures[0]!.integrity!, verdict },
    };
    expect(succeeded({ ...signed, signatures: [bad] })).toBe(false);
    expect(
      succeeded({ ...signed, signatures: [...signed.signatures, { ...bad, ours: false }] }),
    ).toBe(false);
  }
  completed.mockClear();
  await signDocument(shell({ completed, dirty: () => true }).shell);
  expect(completed).not.toHaveBeenCalled();
});

/** What the reader chose in the appearance panel. */
const chosenLook: Appearance = {
  image: saved,
  options: { label: false, name: true, date: true, reason: "Approved", location: "Hamburg" },
};

/** Where the reader dragged, on the page with id 7. */
const dragged = { page: 7 as PageId, rect: [20, 30, 170, 90] as [number, number, number, number] };

/**
 * A shell that records every question asked of it, in order, and every
 * placement `sign` was handed.
 */
function shell(overrides: Partial<SigningShell> = {}) {
  const asked: string[] = [];
  const placements: (Placement | null)[] = [];
  const signed: Signed = {
    path: "/docs/report-signed.pdf",
    field: "Signature1",
    signatures: [
      {
        field: "Signature1",
        integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "ECDSA P-256" },
        ours: true,
      },
    ],
  };
  const base: SigningShell = {
    settle: async () => {},
    dirty: () => false,
    openPath: "/docs/report.pdf",
    list: async () => {
      asked.push("list");
      return { usable: [choice], skipped: [] };
    },
    choose: async (choices) => {
      asked.push(`choose:${choices.map((c) => c.id).join("+")}`);
      const identity = choices[0]?.id;
      return identity === undefined ? null : { identity, visible: false, timestamp: null };
    },
    savedImage: async () => {
      asked.push("savedImage");
      return saved;
    },
    appearance: async (identity, image) => {
      asked.push(`appearance:${identity}:${image === saved ? "saved" : "none"}`);
      return chosenLook;
    },
    place: async () => {
      asked.push("place");
      return dragged;
    },
    saveAs: async (suggested) => {
      asked.push(`saveAs:${suggested}`);
      return { path: "/docs/report-signed.pdf", replace: false };
    },
    sign: async (identity, path, placement, timestamp) => {
      asked.push(`sign:${identity}:${path}${timestamp === null ? "" : `:${timestamp}`}`);
      placements.push(placement);
      return { signed, unstamped: null };
    },
    stampFailed: async (why) => {
      asked.push(`stampFailed:${why}`);
      return null;
    },
    longTermFailed: async (why) => {
      asked.push(`longTermFailed:${why}`);
      return null;
    },
    resume: async (pending, timestamp, longTerm) => {
      asked.push(`resume:${pending}:${timestamp}${longTerm ? ":long-term" : ""}`);
      return { signed, unstamped: null };
    },
    discard: async (pending) => {
      asked.push(`discard:${pending}`);
    },
  };
  return { asked, placements, shell: { ...base, ...overrides } };
}

describe("the order the questions are asked in", () => {
  it("lists, chooses, names and signs, and reports what was read back", async () => {
    const { asked, shell: s } = shell();
    const said = await signDocument(s);
    expect(asked).toEqual([
      "list",
      "choose:abc",
      "saveAs:/docs/report-signed.pdf",
      "sign:abc:/docs/report-signed.pdf",
    ]);
    expect(said).toBe(
      "Signed as Signature1 and saved to report-signed.pdf. Read back after writing, the signature is intact.",
    );
  });

  it("signs invisibly by default, asking nothing about a page or an image", async () => {
    const { asked, placements, shell: s } = shell();
    await signDocument(s);
    expect(asked).not.toContain("place");
    expect(asked).not.toContain("savedImage");
    expect(placements).toEqual([null]);
  });

  it("asks what a visible signature shows, then where, then the file, then signs", async () => {
    const {
      asked,
      placements,
      shell: s,
    } = shell({
      choose: async (choices) => {
        asked.push(`choose:${choices.map((c) => c.id).join("+")}`);
        return { identity: "abc", visible: true, timestamp: null };
      },
    });
    await signDocument(s);
    expect(asked).toEqual([
      "list",
      "choose:abc",
      "savedImage",
      "appearance:abc:saved",
      "place",
      "saveAs:/docs/report-signed.pdf",
      "sign:abc:/docs/report-signed.pdf",
    ]);
    // The panel's image and options, not the saved image the panel was offered.
    expect(placements).toEqual([
      { page: 7, rect: [20, 30, 170, 90], image: saved, options: chosenLook.options },
    ]);
  });

  it("hands the panel no image when none is saved, and signs what the panel answers", async () => {
    const offered: (SignatureImage | null)[] = [];
    const { placements, shell: s } = shell({
      choose: async () => ({ identity: "abc", visible: true, timestamp: null }),
      savedImage: async () => null,
      appearance: async (_identity, image) => {
        offered.push(image);
        return { image: null, options: { ...chosenLook.options, reason: "" } };
      },
    });
    await signDocument(s);
    expect(offered).toEqual([null]);
    expect(placements).toEqual([
      {
        page: 7,
        rect: [20, 30, 170, 90],
        image: null,
        options: { ...chosenLook.options, reason: "" },
      },
    ]);
  });

  it("stops without a word, and asks nothing more, when the reader cancels the panel", async () => {
    const {
      asked,
      placements,
      shell: s,
    } = shell({
      choose: async () => ({ identity: "abc", visible: true, timestamp: null }),
      appearance: async () => {
        asked.push("appearance");
        return null;
      },
    });
    expect(await signDocument(s)).toBeNull();
    expect(asked).toEqual(["list", "savedImage", "appearance"]);
    expect(placements).toEqual([]);
  });

  it("stops without a word when the reader escapes the placement", async () => {
    const {
      asked,
      placements,
      shell: s,
    } = shell({
      choose: async () => ({ identity: "abc", visible: true, timestamp: null }),
      place: async () => {
        asked.push("place");
        return null;
      },
    });
    expect(await signDocument(s)).toBeNull();
    expect(asked).toEqual(["list", "savedImage", "appearance:abc:saved", "place"]);
    expect(placements).toEqual([]);
  });

  it("stops without a word when the reader cancels the save panel after placing", async () => {
    const {
      asked,
      placements,
      shell: s,
    } = shell({
      choose: async () => ({ identity: "abc", visible: true, timestamp: null }),
      saveAs: async (suggested) => {
        asked.push(`saveAs:${suggested}`);
        return null;
      },
    });
    expect(await signDocument(s)).toBeNull();
    expect(asked).toEqual([
      "list",
      "savedImage",
      "appearance:abc:saved",
      "place",
      "saveAs:/docs/report-signed.pdf",
    ]);
    expect(placements).toEqual([]);
  });

  it("refuses unsaved edits before asking the OS anything", async () => {
    const { asked, shell: s } = shell({ dirty: () => true });
    expect(await signDocument(s)).toBe(UNSAVED);
    expect(asked).toEqual([]);
  });

  it("signDocument_settles_drafts_before_it_reads_dirty", async () => {
    // An answer still being typed is not an edit until something commits it,
    // so a document can read as saved with a change on screen. Settling is
    // what commits it, and only what `dirty` says afterwards is the document
    // the reader is looking at.
    let committed = false;
    const { asked, shell: s } = shell({
      settle: async () => {
        committed = true;
      },
      dirty: () => committed,
    });
    expect(await signDocument(s)).toBe(UNSAVED);
    expect(asked).not.toContain("list");
    expect(asked).toEqual([]);
  });

  it("waits for the drafts to settle before it asks anything else", async () => {
    const order: string[] = [];
    let finish = () => {};
    const { asked, shell: s } = shell({
      settle: () =>
        new Promise<void>((resolve) => {
          order.push("settle");
          finish = () => {
            order.push("settled");
            resolve();
          };
        }),
      dirty: () => {
        order.push("dirty");
        return false;
      },
    });
    const signing = signDocument(s);
    await Promise.resolve();
    await Promise.resolve();
    // Held open: neither the document nor the OS has been asked.
    expect(order).toEqual(["settle"]);
    expect(asked).toEqual([]);
    finish();
    await signing;
    expect(order).toEqual(["settle", "settled", "dirty"]);
    expect(asked[0]).toBe("list");
  });

  it("passes on a draft that could not be committed, and asks nothing", async () => {
    const { asked, shell: s } = shell({
      settle: async () => {
        throw new Error("This answer was refused.");
      },
    });
    await expect(signDocument(s)).rejects.toThrow("This answer was refused.");
    expect(asked).toEqual([]);
  });

  it("stops without a word when the reader cancels either question", async () => {
    const chooser = shell({ choose: async () => null });
    expect(await signDocument(chooser.shell)).toBeNull();
    expect(chooser.asked).toEqual(["list"]);

    const panel = shell({ saveAs: async () => null });
    expect(await signDocument(panel.shell)).toBeNull();
    expect(panel.asked).toEqual(["list", "choose:abc"]);
  });

  it("says what was found when nothing can sign, and asks nothing more", async () => {
    const found: Choices = {
      usable: [],
      skipped: [{ subject: "Old Signer", why: "it has expired" }],
    };
    const { asked, shell: s } = shell({
      list: async () => {
        asked.push("list");
        return found;
      },
    });
    expect(await signDocument(s)).toBe(nothingToChoose(found));
    expect(asked).toEqual(["list"]);
  });

  it.each([false, true])(
    "passes the chosen replacement permission (%s) to signing",
    async (replace) => {
      const permissions: boolean[] = [];
      const { shell: s } = shell({ saveAs: async () => ({ path: "signed.pdf", replace }) });
      const sign = s.sign;
      s.sign = (...args) => {
        permissions.push(args[7]);
        return sign(...args);
      };
      await signDocument(s);
      expect(permissions).toEqual([replace]);
    },
  );

  it("passes a refusal from the backend on rather than reporting success", async () => {
    const { shell: s } = shell({
      sign: async () => {
        throw new Error("This document is certified with no changes permitted");
      },
    });
    await expect(signDocument(s)).rejects.toThrow("no changes permitted");
  });
});

describe("signing a signature field the document has", () => {
  const field = {
    name: "Approved",
    page: 9 as PageId,
    rect: [40, 50, 240, 110] as [number, number, number, number],
  };
  /** A shell that also records the field each question was asked about. */
  function inField(visible: boolean) {
    const into: (string | null)[] = [];
    const made = shell({
      choose: async (_choices, name) => {
        into.push(name);
        return { identity: "abc", visible, timestamp: null };
      },
      sign: async (_identity, _path, placement, _timestamp, _longTerm, name) => {
        into.push(name);
        made.placements.push(placement);
        return {
          signed: { path: "/docs/report-signed.pdf", field: "Approved", signatures: [] },
          unstamped: null,
        };
      },
    });
    return { ...made, into };
  }

  it("draws a visible one in the field, where the field is, and drags nothing", async () => {
    const { asked, placements, into, shell: s } = inField(true);
    await signDocument(s, field);
    expect(asked).toEqual([
      "list",
      "savedImage",
      "appearance:abc:saved",
      "saveAs:/docs/report-signed.pdf",
    ]);
    expect(placements).toEqual([
      { page: 9, rect: [40, 50, 240, 110], image: saved, options: chosenLook.options },
    ]);
    // The chooser is told which field, and so is the signing.
    expect(into).toEqual(["Approved", "Approved"]);
  });

  it("writes an invisible one into the field all the same", async () => {
    const { asked, placements, into, shell: s } = inField(false);
    await signDocument(s, field);
    expect(asked).toEqual(["list", "saveAs:/docs/report-signed.pdf"]);
    expect(placements).toEqual([null]);
    expect(into).toEqual(["Approved", "Approved"]);
  });

  it("names no field, and asks for the drag, when none was given", async () => {
    const { asked, into, shell: s } = inField(true);
    await signDocument(s);
    expect(asked).toContain("place");
    expect(into).toEqual([null, null]);
  });
});

describe("the words", () => {
  it("suggests a -signed name beside the original, whatever its case", () => {
    expect(signedName("/docs/report.pdf")).toBe("/docs/report-signed.pdf");
    expect(signedName("C:\\docs\\Report.PDF")).toBe("C:\\docs\\Report-signed.pdf");
    expect(signedName("/docs/notes")).toBe("/docs/notes-signed.pdf");
  });

  it("shows the issuer even when its display name matches the subject", () => {
    expect(choiceDetail(choice)).toBe("Issued by Example CA, expires 2026-01-01 (ECDSA P-256)");
    expect(choiceDetail({ ...choice, issuer: "A. Signer" })).toBe(
      "Issued by A. Signer, expires 2026-01-01 (ECDSA P-256)",
    );
    expect(choiceDetail({ ...choice, issuer: "A. Signer CA" })).toContain("Issued by A. Signer CA");
  });

  it("names what was found but not offered, and where a picture without a certificate is", () => {
    expect(nothingToChoose({ usable: [], skipped: [] })).toBe(
      "No certificate that can sign was found in your keychain or certificate store." +
        WITHOUT_CERTIFICATE,
    );
    // The command is named as the palette names it, so the reader can find it.
    expect(WITHOUT_CERTIFICATE).toContain("Place a signature picture, without a certificate");
    expect(WITHOUT_CERTIFICATE).toContain("identifies nobody and locks nothing");
    expect(
      nothingToChoose({
        usable: [],
        skipped: [
          { subject: "Old", why: "it has expired" },
          { subject: "Mail", why: "it is not issued for signing" },
        ],
      }),
    ).toBe(
      "No certificate that can sign was found in your keychain or certificate store. " +
        "Found but not offered — Old: it has expired; Mail: it is not issued for signing." +
        WITHOUT_CERTIFICATE,
    );
  });

  it("says who asks for the PIN: the system on macOS and Windows, tpdf on Linux", () => {
    expect(keyHint(false)).toBe(
      "Your operating system may ask for access to the key or for a PIN; tpdf never sees it.",
    );
    // On Linux tpdf shows the prompt itself (pin_prompt.rs), so "never sees it" would be false.
    expect(keyHint(true)).not.toContain("never sees it");
    expect(keyHint(true)).toContain("in a window of its own");
    expect(CHOOSER_INTRO).toBe(
      "The signed document is saved as a new file; the original is not changed.",
    );
  });

  it("lists every earlier signature after the new one", () => {
    const said = afterSigning({
      path: "/docs/a-signed.pdf",
      field: "Signature3",
      signatures: [
        {
          field: "Signature1",
          integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
          ours: false,
        },
        {
          field: "Signature2",
          integrity: { verdict: "unchecked", why: "format", digest: "", method: "" },
          ours: false,
        },
        {
          field: "Signature3",
          integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
          ours: true,
        },
      ],
    });
    expect(said).toBe(
      "Signed as Signature3 and saved to a-signed.pdf. Read back after writing, the signature is intact.\n" +
        "Earlier signatures: Signature1 intact, Signature2 not checked " +
        "(tpdf does not check signatures in this format).",
    );
  });

  it("puts a new signature that did not read back intact first, and warns", () => {
    for (const verdict of ["broken", "altered", "weak", "unchecked"] as const) {
      const said = afterSigning({
        path: "/docs/a-signed.pdf",
        field: "Signature1",
        signatures: [
          {
            field: "Signature1",
            integrity: {
              verdict,
              why: verdict === "unchecked" ? "range" : null,
              digest: "",
              method: "",
            },
            ours: true,
          },
        ],
      });
      expect(
        said.startsWith("a-signed.pdf was written, but reading it back did not find"),
        verdict,
      ).toBe(true);
      expect(said).toContain("Do not rely on that copy.");
      expect(said).not.toContain("Signed as");
    }
    // And a file in which the new field is missing altogether.
    const missing = afterSigning({ path: "/x.pdf", field: "Signature1", signatures: [] });
    expect(missing).toContain("it is not in the file");
  });

  it("says which check happened for a new signature the read-back had no budget for", () => {
    // The hashing budget is one for the document and the new signature is
    // reached last. The copy is correct --- the signature was found intact
    // over the bytes that were then written --- and until 2026-10-09 this
    // was "Do not rely on that copy". The sentence `cli/tests.rs` pins for
    // the tool, word for word.
    const signed = (why: "budget" | "range"): Signed => ({
      path: "/docs/a-signed.pdf",
      field: "Signature2",
      signatures: [
        {
          field: "Signature1",
          integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
          ours: false,
        },
        {
          field: "Signature2",
          integrity: { verdict: "unchecked", why, digest: "", method: "" },
          ours: true,
          // Read, and not said: there is no reading of the signature it is on.
          timestamp: {
            when: "2026-09-28 10:11:12 UTC",
            authority: null,
            integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
            trust: null,
            attested: true,
            revocation: null,
            revocation_chain: null,
          },
        },
      ],
    });
    expect(afterSigning(signed("budget"))).toBe(
      "a-signed.pdf was written. The new signature Signature2 was intact when tpdf checked " +
        "it before writing; reading the file back did not check it again, because the " +
        "document's signatures together cover more data than tpdf checks at once.\nEarlier " +
        "signature: Signature1 intact.",
    );
    // Only for that reason: any other unchecked signature is the failure it was.
    const other = afterSigning(signed("range"));
    expect(other.startsWith("a-signed.pdf was written, but reading it back did not find")).toBe(
      true,
    );
    expect(other).toContain("Do not rely on that copy.");
  });

  it("says a verdict or a reason this version has no words for is not known, never undefined", () => {
    // What a backend one version ahead could send. Cast, because the type
    // forbids exactly what the boundary does not.
    const NEW = "something_newer";
    const said = afterSigning({
      path: "/docs/a-signed.pdf",
      field: "Signature3",
      signatures: [
        {
          field: "Signature1",
          integrity: { verdict: "unchecked", why: NEW as Why, digest: "", method: "" },
          ours: false,
        },
        {
          field: "Signature2",
          integrity: { verdict: NEW as Verdict, why: null, digest: "", method: "" },
          ours: false,
        },
        {
          field: "Signature3",
          integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
          ours: true,
        },
      ],
    });
    expect(said).not.toContain("undefined");
    expect(said).toContain(
      `Signature1 not checked (a reason this version of tpdf does not know (“${NEW}”))`,
    );
    expect(said).toContain(
      `Signature2 not known to this version — tpdf was given the answer “${NEW}”`,
    );
    // The new signature itself with an unknown verdict is the failure branch,
    // and says why in the same words.
    const ours = afterSigning({
      path: "/docs/a-signed.pdf",
      field: "Signature1",
      signatures: [
        {
          field: "Signature1",
          integrity: { verdict: NEW as Verdict, why: null, digest: "", method: "" },
          ours: true,
        },
      ],
    });
    expect(ours.startsWith("a-signed.pdf was written, but reading it back did not find")).toBe(
      true,
    );
    expect(ours).toContain(`“${NEW}”`);
    expect(ours).not.toContain("undefined");
  });

  it("never calls a signature valid, verified, authentic or genuine", () => {
    // `properties.test.ts`'s rule, for the same reason: the check is about the
    // bytes and the key, never about who holds the key.
    const said = afterSigning({
      path: "/docs/a-signed.pdf",
      field: "Signature1",
      signatures: [
        {
          field: "Signature1",
          integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
          ours: true,
        },
      ],
    });
    for (const word of ["valid", "verified", "authentic", "genuine"]) {
      expect(said.toLowerCase()).not.toContain(word);
    }
  });
});

describe("the chooser", () => {
  /** Opens the chooser on a fake DOM and hands back its controls. */
  function open(
    choices: Choice[],
    storage?: () => Pick<Storage, "getItem" | "setItem">,
    into: string | null = null,
    hidden = false,
  ) {
    const dom = installFakeDom();
    const body = new FakeElement("body");
    Object.assign(globalThis.document, { body, activeElement: null });
    const create = document.createElement.bind(document);
    const spy = vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      const node = create(tag) as unknown as FakeElement & Record<string, unknown>;
      if (tag === "dialog") Object.assign(node, { showModal: () => {}, close: () => {} });
      if (tag === "input") Object.assign(node, { checked: false, focus: () => {} });
      // A label is handed its caption as a string, which the fake tree has no node for.
      if (tag === "label")
        Object.assign(node, {
          append: (...kids: unknown[]) => {
            for (const kid of kids)
              if (typeof kid !== "string") node.appendChild(kid as FakeElement);
          },
        });
      return node as unknown as HTMLElement;
    });
    const answer = askIdentity(choices, storage, into, hidden);
    const nodes = (root: FakeElement): FakeElement[] =>
      root.children.flatMap((child) => [child, ...nodes(child)]);
    const all = nodes(body) as (FakeElement & {
      checked: boolean;
      disabled?: boolean;
      value: string;
      name: string;
    })[];
    const radio = (name: string, value: string) =>
      all.find((node) => node.tagName === "input" && node.name === name && node.value === value)!;
    const button = (text: string) =>
      all.find((node) => node.tagName === "button" && node.textContent === text)!;
    const done = () => {
      spy.mockRestore();
      dom.restore();
    };
    const field = (label: string) =>
      all.find((node) => node.tagName === "input" && node.attributes.get("aria-label") === label)!;
    const alert = () => all.find((node) => node.attributes.get("role") === "alert")!;
    /** Every alert line's text: the timestamp address's, then the lock question's. */
    const alerts = () =>
      all.filter((node) => node.attributes.get("role") === "alert").map((node) => node.textContent);
    /** Answers the lock question: `last` locks, `others` does not. */
    const answerLock = (value: "last" | "others") => {
      radio("sign-lock", value).checked = true;
    };
    /** Chooses an entry in the timestamp list, as the browser does: the value, then `change`. */
    const stamp = (value: string) => {
      const list = all.find((node) => node.tagName === "select" && node.name === "sign-timestamp")!;
      list.value = value;
      list.dispatch("change", {});
    };
    return { answer, all, radio, button, field, alert, alerts, answerLock, stamp, done };
  }

  // No storage is handed over in this block, and the fake window has none:
  // storage that throws reads as no timestamp. The lock question is answered
  // "last" wherever a test is about something else.
  it("signs hidden fields without offering a visible appearance", async () => {
    const dialog = open([choice], undefined, "Approval", true);
    try {
      expect(dialog.radio("sign-appearance", "visible").checked).toBe(false);
      expect(dialog.radio("sign-appearance", "visible").disabled).toBe(true);
      expect(dialog.radio("sign-appearance", "invisible").checked).toBe(true);
      dialog.button("Cancel").dispatch("click", {});
      expect(await dialog.answer).toBeNull();
    } finally {
      dialog.done();
    }
  });

  it("offers a visible signature first when a signature field is being signed", async () => {
    const pressed = open([choice], undefined, "Approved");
    const visible = pressed.radio("sign-appearance", "visible");
    expect(visible.checked).toBe(true);
    const hintId = visible.attributes.get("aria-describedby");
    expect(hintId).toBe("sign-appearance-hint");
    expect(pressed.all.find((node) => node.attributes.get("id") === hintId)?.textContent).toContain(
      "the field Approved.",
    );
    expect(pressed.radio("sign-appearance", "invisible").checked).toBe(false);
    pressed.answerLock("last");
    pressed.button("Sign…").dispatch("click", {});
    expect(await pressed.answer).toEqual({
      identity: "abc",
      visible: true,
      timestamp: null,
      longTerm: false,
      lock: true,
    });
    pressed.done();
  });

  it("answers a visible signature unless the reader picks an invisible one", async () => {
    const first = open([choice]);
    expect(first.radio("sign-appearance", "visible").checked).toBe(true);
    expect(first.radio("sign-appearance", "invisible").checked).toBe(false);
    first.answerLock("last");
    first.button("Sign…").dispatch("click", {});
    expect(await first.answer).toEqual({
      identity: "abc",
      visible: true,
      timestamp: null,
      longTerm: false,
      lock: true,
    });
    first.done();

    const second = open([choice]);
    second.radio("sign-appearance", "visible").checked = false;
    second.radio("sign-appearance", "invisible").checked = true;
    second.answerLock("last");
    second.button("Sign…").dispatch("click", {});
    expect(await second.answer).toEqual({
      identity: "abc",
      visible: false,
      timestamp: null,
      longTerm: false,
      lock: true,
    });
    second.done();
  });

  it("asks whether anyone else signs, with no answer, and signs nothing until it has one", async () => {
    const { store, storage } = memory();
    const first = open([choice], storage);
    expect(first.radio("sign-lock", "last").checked).toBe(false);
    expect(first.radio("sign-lock", "others").checked).toBe(false);
    first.button("Sign…").dispatch("click", {});
    let settled = false;
    void first.answer.then(() => (settled = true));
    await Promise.resolve();
    expect(settled).toBe(false);
    expect(first.alerts()).toContain(LOCK_UNANSWERED);
    first.answerLock("others");
    first.button("Sign…").dispatch("click", {});
    expect((await first.answer)?.lock).toBe(false);
    first.done();

    // Not remembered: the next document asks again, from nothing.
    const second = open([choice], storage);
    expect(second.radio("sign-lock", "last").checked).toBe(false);
    expect(second.radio("sign-lock", "others").checked).toBe(false);
    second.answerLock("last");
    second.button("Sign…").dispatch("click", {});
    expect((await second.answer)?.lock).toBe(true);
    second.done();
    expect([...store.keys()].filter((key) => key.includes("Lock"))).toEqual([]);

    // Answered, the line asking for it goes, even when something else then
    // holds the chooser open. Mutation: the clearing line removed, which left
    // both alerts standing beside each other.
    const third = open([choice]);
    third.button("Sign…").dispatch("click", {});
    expect(third.alerts()).toContain(LOCK_UNANSWERED);
    third.answerLock("last");
    third.stamp("other");
    third.field("Timestamp authority address").value = "not an address";
    third.button("Sign…").dispatch("click", {});
    // The control: the chooser is held open by the address this time.
    expect(third.alerts().filter((text) => text !== "")).toHaveLength(1);
    expect(third.alerts()).not.toContain(LOCK_UNANSWERED);
    third.done();

    // The old checkbox's remembered tick is not read.
    const old = open([choice], memory({ "tpdf.signatureLock": "true" }).storage);
    expect(old.radio("sign-lock", "last").checked).toBe(false);
    old.done();
  });

  it("shows the address only while another authority is chosen", () => {
    const c = open([choice]);
    const url = c.field("Timestamp authority address");
    const holder = c.all.find((node) => node.children.includes(url))! as unknown as {
      hidden: boolean;
    };
    expect(holder.hidden).toBe(true);
    c.stamp("other");
    expect(holder.hidden).toBe(false);
    c.stamp("digicert");
    expect(holder.hidden).toBe(true);
    c.done();
  });

  it("says under the appearance what the chosen one does, and names the field it goes in", () => {
    const hint = (c: ReturnType<typeof open>) =>
      c.all.find(
        (node) =>
          node.textContent.startsWith("You choose") ||
          node.textContent.startsWith("The signature is in the file"),
      )!.textContent;
    const c = open([choice]);
    expect(hint(c)).toBe(
      "You choose what it shows, with a preview, then drag a rectangle on a page.",
    );
    c.radio("sign-appearance", "visible").checked = false;
    c.radio("sign-appearance", "invisible").checked = true;
    c.radio("sign-appearance", "invisible").dispatch("change", {});
    expect(hint(c)).toBe("The signature is in the file, not on a page.");
    c.done();
    const inField = open([choice], undefined, "Approved");
    expect(hint(inField)).toContain("it is drawn in the field Approved.");
    inField.done();
  });
});

describe("a lock", () => {
  const back = (lock: number | undefined, verdict: "intact" | "unchecked"): Signed => ({
    path: "/docs/report-signed.pdf",
    field: "Signature1",
    signatures: [
      {
        field: "Signature1",
        integrity: {
          verdict,
          why: verdict === "unchecked" ? "budget" : null,
          digest: "SHA-256",
          method: "ECDSA P-256",
        },
        ours: true,
        ...(lock === undefined ? {} : { lock }),
      },
    ],
  });

  it("is asked of the backend as the reader chose, and never by omission", async () => {
    for (const [chosen, wanted] of [
      [true, true],
      [false, false],
      [undefined, false],
    ] as const) {
      const calls: string[] = [];
      const { shell: s } = shell({
        choose: async () => ({
          identity: "abc",
          visible: false,
          timestamp: null,
          ...(chosen === undefined ? {} : { lock: chosen }),
        }),
        sign: async (_identity, _path, _placement, _timestamp, _longTerm, _field, lock) => {
          calls.push(`lock:${lock}`);
          return { signed: back(1, "intact"), unstamped: null };
        },
      });
      await signDocument(s);
      expect(calls, String(chosen)).toEqual([`lock:${wanted}`]);
    }
  });

  it("is said from what was read back, right after the verdict, and only beside an intact one", () => {
    expect(afterSigning(back(1, "intact"))).toBe(
      "Signed as Signature1 and saved to report-signed.pdf. Read back after writing, the " +
        "signature is intact. The signature locks the document: no changes are permitted after it.",
    );
    expect(LOCKED).toBe(" The signature locks the document: no changes are permitted after it.");
    for (const level of [0, 2, 3, undefined]) {
      expect(afterSigning(back(level, "intact")), String(level)).not.toContain(
        "locks the document",
      );
    }
    expect(afterSigning(back(1, "unchecked"))).not.toContain("locks the document");
  });
});

/** A storage double: what was written, and what reads back. */
function memory(initial: Record<string, string> = {}) {
  const store = new Map(Object.entries(initial));
  return {
    store,
    storage: () => ({
      getItem: (key: string) => store.get(key) ?? null,
      setItem: (key: string, value: string) => void store.set(key, value),
    }),
  };
}

describe("a timestamp", () => {
  const stampedBack: Signed = {
    path: "/docs/report-signed.pdf",
    field: "Signature1",
    signatures: [
      {
        field: "Signature1",
        integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "ECDSA P-256" },
        ours: true,
        timestamp: {
          when: "2026-09-28 10:11:12 UTC",
          authority: {
            subject: "CN=DigiCert",
            subject_cn: "DigiCert SHA256 RSA4096 Timestamp Responder 2025 1",
          } as never,
          integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "RSA" },
          trust: null,
          attested: true,
          revocation: null,
          revocation_chain: null,
        },
      },
    ],
  };

  it("is asked of the chosen authority, and the closing sentence says what it attests", async () => {
    const { asked, shell: s } = shell({
      choose: async () => ({
        identity: "abc",
        visible: false,
        timestamp: "http://timestamp.digicert.com",
      }),
      sign: async (identity, path, _placement, timestamp) => {
        asked.push(`sign:${identity}:${path}:${timestamp}`);
        return { signed: stampedBack, unstamped: null };
      },
    });
    const said = await signDocument(s);
    expect(asked).toContain("sign:abc:/docs/report-signed.pdf:http://timestamp.digicert.com");
    expect(said).toBe(
      "Signed as Signature1 and saved to report-signed.pdf. Read back after writing, the " +
        "signature is intact.\nTimestamp: 2026-09-28 10:11:12 UTC, attested by DigiCert SHA256 " +
        "RSA4096 Timestamp Responder 2025 1 — the timestamp checks out under the key in its " +
        "certificate and covers this signature (SHA-256, RSA).",
    );
  });

  it("asks nobody when none was chosen", async () => {
    const { asked, shell: s } = shell();
    await signDocument(s);
    expect(asked).toContain("sign:abc:/docs/report-signed.pdf");
    expect(asked.some((a) => a.startsWith("resume") || a.startsWith("stampFailed"))).toBe(false);
  });

  /** A shell whose first signing answers that the timestamp did not come. */
  function failing(answer: "retry" | "without" | null, second: SignOutcome) {
    const url = "https://tsa.example/";
    return shell({
      choose: async () => ({ identity: "abc", visible: false, timestamp: url }),
      sign: async () => ({
        signed: null,
        unstamped: { why: "tpdf could not reach tsa.example", pending: 41 },
      }),
      stampFailed: async () => answer,
      resume: async (pending, timestamp) => {
        return pending === 41 && (timestamp === url || timestamp === null)
          ? second
          : {
              signed: null,
              unstamped: { why: `resumed ${pending} with ${timestamp}`, pending: 0 },
            };
      },
    });
  }

  it("writes nothing when it does not come, until the reader chooses to sign without one", async () => {
    const { asked, shell: s } = failing("without", {
      signed: { ...stampedBack, signatures: [{ ...stampedBack.signatures[0]!, timestamp: null }] },
      unstamped: null,
    });
    const calls: string[] = [];
    const recording: SigningShell = {
      ...s,
      stampFailed: async (why) => {
        calls.push(`stampFailed:${why}`);
        return "without";
      },
      resume: async (pending, timestamp) => {
        calls.push(`resume:${pending}:${timestamp}`);
        return {
          signed: {
            ...stampedBack,
            signatures: [{ ...stampedBack.signatures[0]!, timestamp: null }],
          },
          unstamped: null,
        };
      },
    };
    const said = await signDocument(recording);
    expect(calls).toEqual(["stampFailed:tpdf could not reach tsa.example", "resume:41:null"]);
    expect(said).toBe(
      "Signed as Signature1 and saved to report-signed.pdf. Read back after writing, the signature is intact.",
    );
    expect(asked).not.toContain("discard:41");
  });

  it("asks the same authority again when the reader tries again", async () => {
    const calls: string[] = [];
    const { shell: s } = failing("retry", { signed: stampedBack, unstamped: null });
    let round = 0;
    const said = await signDocument({
      ...s,
      stampFailed: async () => {
        round += 1;
        return round === 1 ? "retry" : "without";
      },
      resume: async (pending, timestamp) => {
        calls.push(`resume:${pending}:${timestamp}`);
        return round === 1
          ? { signed: null, unstamped: { why: "still down", pending } }
          : { signed: stampedBack, unstamped: null };
      },
    });
    expect(calls).toEqual(["resume:41:https://tsa.example/", "resume:41:null"]);
    expect(said).toContain("Timestamp:");
  });

  it("drops the signature and says nothing was written when the reader cancels", async () => {
    const { asked, shell: s } = failing(null, { signed: stampedBack, unstamped: null });
    expect(await signDocument(s)).toBe(NOT_WRITTEN);
    expect(asked).toContain("discard:41");
    expect(asked.some((a) => a.startsWith("resume"))).toBe(false);
  });
});

describe("the chooser's timestamp", () => {
  function open(choices: Choice[], storage: () => Pick<Storage, "getItem" | "setItem">) {
    const dom = installFakeDom();
    const body = new FakeElement("body");
    Object.assign(globalThis.document, { body, activeElement: null });
    const create = document.createElement.bind(document);
    const spy = vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      const node = create(tag) as unknown as FakeElement & Record<string, unknown>;
      if (tag === "dialog") Object.assign(node, { showModal: () => {}, close: () => {} });
      if (tag === "input") Object.assign(node, { checked: false, focus: () => {}, value: "" });
      if (tag === "label")
        Object.assign(node, {
          append: (...kids: unknown[]) => {
            for (const kid of kids)
              if (typeof kid !== "string") node.appendChild(kid as FakeElement);
          },
        });
      return node as unknown as HTMLElement;
    });
    const answer = askIdentity(choices, storage);
    const nodes = (root: FakeElement): FakeElement[] =>
      root.children.flatMap((child) => [child, ...nodes(child)]);
    const all = nodes(body) as (FakeElement & {
      checked: boolean;
      disabled?: boolean;
      value: string;
      name: string;
    })[];
    // These tests are about the timestamp: the lock question is answered.
    all.find((node) => node.name === "sign-lock" && node.value === "last")!.checked = true;
    const list = all.find((node) => node.tagName === "select" && node.name === "sign-timestamp")!;
    /** The entry the timestamp list shows. */
    const chosen = () => list.value;
    /** Chooses an entry, as the browser does: the value, then `change`. */
    const choose = (value: string) => {
      list.value = value;
      list.dispatch("change", {});
    };
    const url = all.find(
      (node) => node.attributes.get("aria-label") === "Timestamp authority address",
    )!;
    const alert = all.find((node) => node.attributes.get("role") === "alert")!;
    const sign = all.find((node) => node.tagName === "button" && node.textContent === "Sign…")!;
    const done = () => {
      spy.mockRestore();
      dom.restore();
    };
    return { answer, chosen, choose, url, alert, sign, done };
  }

  it("preselects one authority, by name, for a reader who has never chosen", async () => {
    const { store, storage } = memory();
    const c = open([choice], storage);
    expect([c.chosen()]).toEqual(["sectigo"]);
    c.sign.dispatch("click", {});
    expect(await c.answer).toEqual({
      identity: "abc",
      visible: true,
      timestamp: "https://timestamp.sectigo.com",
      longTerm: false,
      lock: true,
    });
    c.done();
    expect(JSON.parse(store.get(CHOICE_KEY)!)).toEqual({ server: "sectigo", url: "" });
  });

  it("asks nobody for a reader who chose none, this time and the next", async () => {
    const { storage } = memory();
    const first = open([choice], storage);
    first.choose("none");
    first.sign.dispatch("click", {});
    expect((await first.answer)?.timestamp).toBeNull();
    first.done();

    const second = open([choice], storage);
    expect([second.chosen()]).toEqual(["none"]);
    second.sign.dispatch("click", {});
    expect((await second.answer)?.timestamp).toBeNull();
    second.done();
  });

  it("preselects nothing from storage it cannot read or did not write", async () => {
    const broken = () => {
      throw new Error("no storage");
    };
    for (const storage of [broken as never, memory({ [CHOICE_KEY]: "not json" }).storage]) {
      const c = open([choice], storage);
      expect([c.chosen()]).toEqual(["none"]);
      c.done();
    }
  });

  it("remembers the reader's choice and offers it next time", async () => {
    const { store, storage } = memory();
    const first = open([choice], storage);
    first.choose("globalsign");
    first.sign.dispatch("click", {});
    expect(await first.answer).toEqual({
      identity: "abc",
      visible: true,
      timestamp: "http://timestamp.globalsign.com/tsa/r6advanced1",
      longTerm: false,
      lock: true,
    });
    first.done();
    expect(JSON.parse(store.get(CHOICE_KEY)!)).toEqual({ server: "globalsign", url: "" });

    const second = open([choice], storage);
    expect([second.chosen()]).toEqual(["globalsign"]);
    second.done();
  });

  it("holds the chooser open on another authority's address it would not ask", async () => {
    const { store, storage } = memory();
    const c = open([choice], storage);
    c.choose("other");
    c.url.value = "ftp://tsa.example/";
    c.sign.dispatch("click", {});
    expect(c.alert.textContent).toContain("http:// or https://");
    expect(store.has(CHOICE_KEY)).toBe(false);
    c.url.value = " https://tsa.example/rfc3161 ";
    c.sign.dispatch("click", {});
    expect(await c.answer).toEqual({
      identity: "abc",
      visible: true,
      timestamp: "https://tsa.example/rfc3161",
      longTerm: false,
      lock: true,
    });
    c.done();
  });
});

describe("long-term validation data", () => {
  const url = "https://tsa.example/";
  const good = {
    standing: "good",
    why: null,
    source: "ocsp",
    issued: "2026-09-28 09:00:00 UTC",
    next: "2026-09-28 21:00:00 UTC",
    revoked: "",
    reason: null,
    basis: "claimed",
    moment: "2026-09-28 10:11:12 UTC",
    after_moment: false,
  } as const;
  const withData: Signed = {
    path: "/docs/report-signed.pdf",
    field: "Signature1",
    signatures: [
      {
        field: "Signature1",
        integrity: { verdict: "intact", why: null, digest: "SHA-256", method: "ECDSA P-256" },
        ours: true,
        revocation: good,
      },
    ],
  };

  it("is asked for only with a timestamp, and said when it reads back good", async () => {
    const calls: string[] = [];
    const { shell: s } = shell({
      choose: async () => ({ identity: "abc", visible: false, timestamp: url, longTerm: true }),
      sign: async (_identity, _path, _placement, timestamp, longTerm) => {
        calls.push(`sign:${timestamp}:${longTerm}`);
        return { signed: withData, unstamped: null };
      },
    });
    const said = await signDocument(s);
    expect(calls).toEqual([`sign:${url}:true`]);
    expect(said).toContain("\nRevocation: not revoked — an OCSP response in the document");

    const without: string[] = [];
    const { shell: t } = shell({
      choose: async () => ({ identity: "abc", visible: false, timestamp: null, longTerm: true }),
      sign: async (_identity, _path, _placement, timestamp, longTerm) => {
        without.push(`sign:${timestamp}:${longTerm}`);
        return { signed: withData, unstamped: null };
      },
    });
    await signDocument(t);
    expect(without).toEqual(["sign:null:false"]);
  });

  /** A shell whose first signing answers that the long-term data did not come. */
  function failing(answers: AfterStampAnswer[]) {
    const calls: string[] = [];
    const { asked, shell: s } = shell({
      choose: async () => ({ identity: "abc", visible: false, timestamp: url, longTerm: true }),
      sign: async () => ({
        signed: null,
        unstamped: { why: "no revocation data", pending: 52, stage: "long_term" },
      }),
      stampFailed: async (why) => {
        calls.push(`stampFailed:${why}`);
        return null;
      },
      longTermFailed: async (why) => {
        calls.push(`longTermFailed:${why}`);
        return answers.shift() ?? null;
      },
      resume: async (pending, timestamp, longTerm) => {
        calls.push(`resume:${pending}:${timestamp}:${longTerm}`);
        return answers.length > 0
          ? { signed: null, unstamped: { why: "still none", pending, stage: "long_term" } }
          : { signed: withData, unstamped: null };
      },
    });
    return { calls, asked, s };
  }
  type AfterStampAnswer = "retry" | "without" | null;

  it("asks its own question when it does not come, and signs without it only when told", async () => {
    const { calls, s } = failing(["without"]);
    await signDocument(s);
    expect(calls).toEqual(["longTermFailed:no revocation data", `resume:52:${url}:false`]);
  });

  it("gathers it again, keeping the timestamp, when the reader tries again", async () => {
    const { calls, s } = failing(["retry", "without"]);
    await signDocument(s);
    expect(calls).toEqual([
      "longTermFailed:no revocation data",
      `resume:52:${url}:true`,
      "longTermFailed:still none",
      `resume:52:${url}:false`,
    ]);
  });

  it("is asked again with a timestamp tried again, and never with none", async () => {
    const calls: string[] = [];
    let round = 0;
    const { shell: s } = shell({
      choose: async () => ({ identity: "abc", visible: false, timestamp: url, longTerm: true }),
      sign: async () => ({
        signed: null,
        unstamped: { why: "tsa down", pending: 60, stage: "timestamp" },
      }),
      stampFailed: async () => {
        round += 1;
        return round === 1 ? "retry" : "without";
      },
      resume: async (pending, timestamp, longTerm) => {
        calls.push(`resume:${pending}:${timestamp}:${longTerm}`);
        return round === 1
          ? { signed: null, unstamped: { why: "still down", pending, stage: "timestamp" } }
          : { signed: withData, unstamped: null };
      },
    });
    await signDocument(s);
    expect(calls).toEqual([`resume:60:${url}:true`, "resume:60:null:false"]);
  });

  it("drops the signature when the reader cancels", async () => {
    const { asked, s } = failing([null]);
    expect(await signDocument(s)).toBe(NOT_WRITTEN);
    expect(asked).toContain("discard:52");
  });
});

describe("the chooser's long-term checkbox", () => {
  function open(storage: () => Pick<Storage, "getItem" | "setItem">) {
    const dom = installFakeDom();
    const body = new FakeElement("body");
    Object.assign(globalThis.document, { body, activeElement: null });
    const create = document.createElement.bind(document);
    const spy = vi.spyOn(document, "createElement").mockImplementation((tag: string) => {
      const node = create(tag) as unknown as FakeElement & Record<string, unknown>;
      if (tag === "dialog") Object.assign(node, { showModal: () => {}, close: () => {} });
      if (tag === "input")
        Object.assign(node, { checked: false, disabled: false, focus: () => {}, value: "" });
      if (tag === "label")
        Object.assign(node, {
          append: (...kids: unknown[]) => {
            for (const kid of kids)
              if (typeof kid !== "string") node.appendChild(kid as FakeElement);
          },
        });
      return node as unknown as HTMLElement;
    });
    const answer = askIdentity([choice], storage);
    const nodes = (root: FakeElement): FakeElement[] =>
      root.children.flatMap((child) => [child, ...nodes(child)]);
    const all = nodes(body) as (FakeElement & {
      checked: boolean;
      disabled: boolean;
      value: string;
      name: string;
    })[];
    // These tests are about long-term data: the lock question is answered.
    all.find((n) => n.name === "sign-lock" && n.value === "last")!.checked = true;
    const list = all.find((n) => n.tagName === "select" && n.name === "sign-timestamp")!;
    /** Chooses an entry in the timestamp list, as the browser does: the value, then `change`. */
    const choose = (value: string) => {
      list.value = value;
      list.dispatch("change", {});
    };
    const box = all.find((n) => n.tagName === "input" && n.name === "sign-long-term")!;
    const sign = all.find((n) => n.tagName === "button" && n.textContent === "Sign…")!;
    const done = () => {
      spy.mockRestore();
      dom.restore();
    };
    return { answer, choose, box, sign, done };
  }

  it("is unticked, and cannot be ticked while no authority is chosen", async () => {
    // A reader who chose none: the preselection is for one who never chose.
    const { storage } = memory({ [CHOICE_KEY]: JSON.stringify({ server: "none", url: "" }) });
    const c = open(storage);
    expect(c.box.checked).toBe(false);
    expect(c.box.disabled).toBe(true);
    c.choose("digicert");
    expect(c.box.disabled).toBe(false);
    c.sign.dispatch("click", {});
    expect((await c.answer)?.longTerm).toBe(false);
    c.done();
  });

  it("is remembered, and asked for only with a timestamp", async () => {
    const { store, storage } = memory();
    const first = open(storage);
    // Sectigo is what a reader who never chose finds selected.
    first.box.checked = true;
    first.sign.dispatch("click", {});
    expect(await first.answer).toEqual({
      identity: "abc",
      visible: true,
      timestamp: "https://timestamp.sectigo.com",
      longTerm: true,
      lock: true,
    });
    first.done();
    expect(store.get(LONG_TERM_KEY)).toBe("true");

    const second = open(storage);
    expect(second.box.checked).toBe(true);
    // Ticked, and no authority: nothing more is asked of anybody.
    second.choose("none");
    second.sign.dispatch("click", {});
    expect((await second.answer)?.longTerm).toBe(false);
    second.done();
  });
});

describe("nothing to choose on Linux", () => {
  it("names smart cards and the command that adds a certificate file, not a keychain", () => {
    const said = nothingToChoose({ usable: [], skipped: [] }, true);
    expect(said).toContain("smart card");
    expect(said).toContain("Add a certificate file for signing…");
    expect(said).not.toContain("keychain");
    expect(nothingToChoose({ usable: [], skipped: [] }, false)).toContain("keychain");
  });

  it("begins with the words the field check waits for, on every platform and with anything skipped", () => {
    // `fieldcheck.ts` tells this answer from any other failure by
    // `NO_CERTIFICATE`; a wording that stopped beginning with it would make the
    // check wait for a sentence that never comes.
    const skipped = [{ subject: "Old", why: "it has expired" }];
    for (const linux of [true, false]) {
      for (const choices of [
        { usable: [], skipped: [] },
        { usable: [], skipped },
      ]) {
        expect(nothingToChoose(choices, linux).startsWith(NO_CERTIFICATE)).toBe(true);
      }
    }
  });
});
