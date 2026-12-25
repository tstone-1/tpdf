/**
 * The dialog that shows what a document says about itself.
 *
 * ## Why a dialog and not a sixth sidebar tab
 *
 * The sidebar is for things you navigate *alongside* the page --- an outline you
 * click through, a comment list you step down, search results you walk. A
 * properties readout is none of those: it is a thing you open, read, and
 * dismiss, and it never wants to be on screen at the same time as the page it
 * describes.
 *
 * There is also a measured cost. `docs/TRAPS.md` records that five tab labels
 * already want 318 px of the sidebar's 247, which clipped one of them out of
 * reach entirely; the row wraps now, so a sixth would not vanish, but it would
 * spend a second row of chrome on every document for a panel most readers open
 * rarely.
 *
 * ## Everything it shows comes from `properties.ts`
 *
 * This file builds elements out of [`Section`]s and does nothing else. That
 * split is deliberate --- every decision in a properties readout is a decision
 * that can be *wrong*, and a wrong one is a confident false statement about a
 * document somebody is about to rely on. Those all live in a pure module with
 * tests. What is left here cannot be wrong in that way.
 *
 * ## Document text reaches the DOM here, and only as text
 *
 * A `/Producer` string, a signer's stated reason and a custom `/Info` key are
 * all attacker-controlled, exactly like an outline title. `docs/THREAT-MODEL.md`
 * T8 holds the same way it does everywhere else: every value arrives through
 * `textContent`, no element created here carries a URL-bearing attribute, and
 * the `sinks` gate is what keeps that true rather than this comment.
 */

import { type Properties, type Section, missingRootCount, sections } from "./properties";
import { catalog } from "./i18n";

const TEXT = catalog({
  "en-US": {
    title: "Document properties",
    reading: "Reading the document...",
    askRoot: "Ask Windows for the root",
    askingRoot: "Asking Windows...",
    askRootHelp:
      "Windows asks Microsoft for it. Nothing of the document is sent, and a certificate " +
      "somebody issued to themselves stays not trusted.",
    rootsMissing: (count: number) => `Certificate chains still missing a trusted root: ${count}.`,
  },
  "de-DE": {
    title: "Dokumenteigenschaften",
    reading: "Das Dokument wird gelesen...",
    askRoot: "Windows nach dem Stammzertifikat fragen",
    askingRoot: "Windows wird gefragt...",
    askRootHelp:
      "Windows fragt dafür bei Microsoft an. Nichts aus dem Dokument wird gesendet, und ein " +
      "Zertifikat, das sich jemand selbst ausgestellt hat, bleibt nicht vertrauenswürdig.",
    rootsMissing: (count: number) =>
      `Zertifikatsketten, denen noch ein vertrauenswürdiges Stammzertifikat fehlt: ${count}.`,
  },
  "tr-TR": {
    title: "Belge özellikleri",
    reading: "Belge okunuyor...",
    askRoot: "Windows’tan kök sertifikayı iste",
    askingRoot: "Windows’a soruluyor...",
    askRootHelp:
      "Windows onu Microsoft’tan ister. Belgeden hiçbir şey gönderilmez; birinin kendine verdiği sertifika güvenilmez kalır.",
    rootsMissing: (count) => `Güvenilen kökü hâlâ eksik olan sertifika zinciri: ${count}.`,
  },
});

/** Class on the backdrop, so the check harness can find it. */
const DIALOG_CLASS = "tpdf-properties";

/**
 * A modal readout of a document's properties.
 *
 * Built once and reused, like the palette: rebuilding the element on every open
 * would be simpler and would lose the reader's scroll position on a document
 * they are stepping back and forth in.
 */
export class PropertiesDialog {
  private display = 0;
  private readonly backdrop: HTMLElement;
  private readonly panel: HTMLElement;
  private readonly body: HTMLElement;
  private readonly heading: HTMLElement;
  /** What to focus when it closes, so Escape does not lose the page. */
  private returnFocus: HTMLElement | null = null;

  /**
   * `askRoot` answers the document as read after Windows was asked. Injected,
   * as every dialog's command is, so nothing here calls the backend.
   */
  constructor(
    host: HTMLElement,
    private readonly askRoot: () => Promise<Properties>,
  ) {
    this.backdrop = document.createElement("div");
    this.backdrop.className = DIALOG_CLASS;
    this.backdrop.style.cssText =
      "position:fixed;inset:0;z-index:60;" +
      "background:rgba(0,0,0,0.28);align-items:flex-start;justify-content:center;";

    this.backdrop.style.display = "none";
    this.panel = document.createElement("div");
    this.panel.setAttribute("role", "dialog");
    this.panel.setAttribute("aria-modal", "true");
    this.panel.setAttribute("aria-label", TEXT().title);
    this.panel.tabIndex = -1;
    this.panel.style.cssText =
      "margin-top:8vh;width:min(620px,92vw);max-height:78vh;overflow:auto;" +
      "border-radius:10px;background:Canvas;color:CanvasText;" +
      "box-shadow:0 12px 48px rgba(0,0,0,0.35);" +
      "font:13px/1.55 system-ui,-apple-system,sans-serif;";

    this.heading = document.createElement("h2");
    this.heading.textContent = TEXT().title;
    // Translucent row labels form stacking contexts; keep the title above them.
    this.heading.style.cssText =
      "margin:0;padding:0.85rem 1rem;font-size:15px;font-weight:600;" +
      "border-bottom:1px solid color-mix(in srgb, CanvasText 14%, transparent);" +
      "position:sticky;top:0;z-index:1;background:Canvas;";

    this.body = document.createElement("div");
    this.body.style.cssText = "padding:0.4rem 1rem 1rem;";

    this.panel.append(this.heading, this.body);
    this.backdrop.append(this.panel);
    host.append(this.backdrop);

    // A click on the backdrop itself, never one that bubbled out of the panel.
    this.backdrop.addEventListener("click", (event) => {
      if (event.target === this.backdrop) this.close();
    });
    this.backdrop.addEventListener("keydown", (event) => {
      event.stopPropagation();
      if (event.key === "Tab") {
        const stops = Array.from(
          this.panel.querySelectorAll<HTMLElement>("button:enabled, summary"),
        );
        const current = stops.indexOf(document.activeElement as HTMLElement);
        const next = event.shiftKey
          ? current <= 0
            ? stops.at(-1)
            : stops[current - 1]
          : (stops[current + 1] ?? stops[0]);
        event.preventDefault();
        (next ?? this.panel).focus();
        return;
      }
      if (event.key !== "Escape") return;
      event.preventDefault();
      this.close();
    });
  }

  /** Whether it is on screen. */
  get isOpen(): boolean {
    return this.backdrop.style.display !== "none";
  }

  /** A late reply belongs only to the display that requested it. */
  isShowing(display: number): boolean {
    return this.isOpen && this.display === display;
  }

  /**
   * Shows a readout, or the reason there is not one.
   *
   * `null` is the state before the answer arrives and is a legitimate thing to
   * show: the parse is lazy and can take a moment on a large document, and a
   * dialog that opened empty and filled in silently would read as a document
   * that states nothing about itself.
   *
   * `said` is what became of asking Windows for a root, when there is something
   * to say.
   */
  show(properties: Properties | null, problem: string, said = ""): number {
    this.display += 1;
    this.body.replaceChildren();

    if (problem) {
      this.body.append(this.message(problem, true));
    } else if (!properties) {
      this.body.append(this.message(TEXT().reading, false));
    } else {
      if (missingRootCount(properties)) this.body.append(this.rootOffer(properties, said));
      for (const section of sections(properties)) {
        this.body.append(this.section(section));
      }
    }

    this.open();
    return this.display;
  }

  /**
   * The offer to ask Windows for a root, above the signatures it is about. Only
   * ever the reader's press: opening this dialog asks nobody. A failure leaves
   * the first answer on screen and says why.
   */
  private rootOffer(properties: Properties, said: string): HTMLElement {
    const offer = document.createElement("div");
    offer.style.cssText = "margin-top:1rem;";
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = TEXT().askRoot;
    button.addEventListener("click", () => {
      button.disabled = true;
      button.textContent = TEXT().askingRoot;
      const display = this.display;
      this.askRoot().then(
        (answer) => {
          if (this.isShowing(display)) {
            const missing = missingRootCount(answer);
            this.show(answer, "", missing ? TEXT().rootsMissing(missing) : "");
          }
        },
        (why) => {
          if (this.isShowing(display)) this.show(properties, "", String(why));
        },
      );
    });
    const help = this.message(said || TEXT().askRootHelp, !!said);
    help.style.margin = "0.35rem 0 0";
    offer.append(button, help);
    return offer;
  }

  private open(): void {
    if (!this.isOpen) {
      this.returnFocus =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    this.backdrop.style.display = "flex";
    this.panel.focus();
  }

  close(): void {
    if (!this.isOpen) return;
    this.backdrop.style.display = "none";
    this.returnFocus?.focus();
    this.returnFocus = null;
  }

  /**
   * One block: a heading, its rows, and any caveat under them.
   *
   * A block with a `card` is one of several signatures, and is drawn as a
   * bordered card that opens: closed, it shows its heading and its verdicts,
   * so two signatures are two things on screen before anything is read. The
   * rows stay inside the same `<section>`, under the same `<h3>`, closed or
   * open --- which is what the window checks read a section by.
   */
  private section(section: Section): HTMLElement {
    const block = document.createElement("section");
    block.style.cssText = "margin-top:1rem;";

    const title = document.createElement("h3");
    title.textContent = section.title;
    title.style.cssText =
      "margin:0 0 0.35rem;font-size:11px;font-weight:600;letter-spacing:0.04em;" +
      "text-transform:uppercase;opacity:0.62;";

    // Where the rows and the caveat go: the block itself, or a card's inside.
    let inside: HTMLElement = block;
    if (section.card) {
      block.style.cssText =
        "margin-top:0.55rem;border-radius:8px;" +
        "border:1px solid color-mix(in srgb, CanvasText 20%, transparent);" +
        "background:color-mix(in srgb, CanvasText 4%, transparent);";
      const card = document.createElement("details");
      const face = document.createElement("summary");
      face.style.cssText = "padding:0.55rem 0.75rem;cursor:pointer;";
      title.style.cssText =
        "display:inline;margin:0;font-size:11px;font-weight:600;letter-spacing:0.04em;" +
        "text-transform:uppercase;opacity:0.8;";
      const brief = document.createElement("div");
      brief.style.cssText = "margin:0.15rem 0 0 1.05rem;overflow-wrap:anywhere;";
      for (const [at, part] of section.card.entries()) {
        if (at > 0) brief.append(" · ");
        const phrase = document.createElement("span");
        phrase.textContent = part.text;
        if (part.warn) phrase.style.cssText = "font-weight:600;";
        brief.append(phrase);
      }
      face.append(title, brief);
      inside = document.createElement("div");
      inside.style.cssText =
        "padding:0.55rem 0.75rem 0.7rem;" +
        "border-top:1px solid color-mix(in srgb, CanvasText 12%, transparent);";
      card.append(face, inside);
      block.append(card);
    } else {
      block.append(title);
    }
    // A heading that only counts what follows has no rows to lay out.
    if (section.rows.length === 0 && !section.note) return block;

    const list = document.createElement("dl");
    list.style.cssText =
      "display:grid;grid-template-columns:minmax(7rem,auto) 1fr;" + "gap:0.2rem 0.9rem;margin:0;";
    for (const row of section.rows) {
      const name = document.createElement("dt");
      name.textContent = row.name;
      name.style.cssText = "opacity:0.68;";
      const value = document.createElement("dd");
      value.textContent = row.value;
      value.style.cssText = row.warn
        ? "margin:0;font-weight:600;"
        : "margin:0;overflow-wrap:anywhere;";
      list.append(name, value);
    }
    inside.append(list);

    if (section.note) {
      const note = document.createElement("p");
      note.textContent = section.note;
      note.style.cssText = "margin:0.45rem 0 0;font-size:11.5px;line-height:1.5;opacity:0.66;";
      inside.append(note);
    }

    return block;
  }

  /** A single sentence in the body, for waiting, for help or for a failure. */
  private message(text: string, failed: boolean): HTMLElement {
    const line = document.createElement("p");
    line.textContent = text;
    line.style.cssText = failed
      ? "margin:1rem 0 0;font-weight:600;"
      : "margin:1rem 0 0;opacity:0.7;";
    return line;
  }
}
