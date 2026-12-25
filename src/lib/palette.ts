/**
 * The command palette: type a few letters, press Enter.
 *
 * `docs/PLAN.md` §8 makes this the primary route to every command and Phase 1
 * work rather than polish, on the grounds that Acrobat's problem is not missing
 * capability but unreachable capability. Two consequences shape what is here.
 *
 * **It shows each command's keybinding.** A palette that only ran commands would
 * make a keyboard-first application *less* keyboard-driven over time, because
 * nobody would ever learn the shortcut. Showing it turns every use into a
 * lesson. The binding is a label, though: the key handler is elsewhere, and
 * nothing checks that the two agree.
 *
 * **It is plain DOM, not a Svelte component.** The same reason `viewer.ts` is:
 * `viewercheck.ts` mounts these classes directly and dispatches real events at
 * them, and a component that only exists inside `App.svelte` is a component the
 * check cannot reach. Nothing here needs reactivity that a list of a dozen rows
 * cannot afford to rebuild.
 */

import type { Command, CommandRegistry, Ranked } from "./commands";
import { catalog } from "./i18n";
import { isMac, setPrintedKeys, relabelCommands } from "./keys";

const TEXT = catalog({
  "en-US": {
    runCommand: "Run a command",
    noMatch: "No matching command",
    browse: "Scroll the document to look. Page Up and Page Down turn pages.",
  },
  "de-DE": {
    runCommand: "Befehl ausführen",
    noMatch: "Kein passender Befehl",
    browse: "Im Dokument blättern, um nachzusehen. Bild auf und Bild ab wechseln die Seite.",
  },
  "tr-TR": {
    runCommand: "Komut çalıştır",
    noMatch: "Eşleşen komut yok",
    browse: "Bakmak için belgeyi kaydırın. Page Up ve Page Down sayfa çevirir.",
  },
});

/** What the palette may do to the document behind it. */
export interface PaletteOptions {
  /** Capture the view that owns an argument, for validation at submission. */
  questionOwner?: () => () => boolean;
  /** The active input source can change while the window is open. */
  keyboardPositions?: () => Promise<Record<string, string>>;
  /**
   * Turns the document one page forward or back. Page Up and Page Down call it
   * while a value is being typed, since the input has focus and the viewer
   * would never see the keys.
   */
  turnPage?: (forward: boolean) => void;
  /**
   * Whether the screen reader speaks a new name given to the focused field.
   * NVDA does; VoiceOver in WebKit does not, and said nothing when *Extract
   * pages* asked for its range (`voiceover_check.py`, 2026-11-15). Where it
   * does not, the question is also put in the live region until something is
   * typed; where it does, that would say it twice. Not on macOS by default.
   */
  namesAreSpoken?: boolean;
}

/** Rows shown at once. More than this and the list scrolls. */
const MAX_ROWS = 12;

/** The placeholder shown while a command is being searched for. */
const SEARCH_PLACEHOLDER = (): string => TEXT().runCommand;

/** A command's title without the `...` that says it asks for something. */
function bareTitle(command: Command): string {
  return command.title.replace(/(\.{3}|…)$/, "");
}

/**
 * The field's name while it asks for `command`'s value: `Extract pages: Pages,
 * e.g. 1-3,5`. The command and the question, which is what the panel shows
 * above the field.
 */
export function askedName(command: Command): string {
  const wanted = command.argument?.placeholder ?? "";
  return wanted === "" ? bareTitle(command) : `${bareTitle(command)}: ${wanted}`;
}

export class Palette {
  private readonly registry: CommandRegistry;
  private readonly backdrop: HTMLDivElement;
  private readonly input: HTMLInputElement;
  private readonly list: HTMLDivElement;
  private readonly panel: HTMLDivElement;
  /**
   * What a screen reader hears of the value being typed: the preview, or why
   * the value is refused.
   *
   * One element, built once, whose text alone changes. Until 2026-11-15 the
   * visible row carried `role="status"` itself, and `paint` builds that row
   * anew on every keystroke; a live region inserted together with its text is
   * not announced, and NVDA 2026.2 said nothing of "Extract 2 pages · printed
   * as 1–2" while the reader typed `3-4`.
   */
  private readonly heard: HTMLDivElement;
  private readonly turnPage: ((forward: boolean) => void) | null;
  private readonly namesAreSpoken: boolean;
  private readonly keyboardPositions: PaletteOptions["keyboardPositions"];
  private readonly questionOwner: PaletteOptions["questionOwner"];
  private ownerStillCurrent: (() => boolean) | undefined;
  private layoutRequest = 0;

  private results: Ranked[] = [];
  private selected = 0;
  /** What to focus when the palette closes, so Escape does not lose the page. */
  private returnFocus: HTMLElement | null = null;
  /**
   * The command whose argument is being typed, or null when searching.
   *
   * The palette has two modes and one input. Holding the command here rather
   * than a boolean is what lets Escape go *back* to the list instead of closing
   * outright: a reader who picked the wrong command should not lose the palette
   * as well.
   */
  private asking: Command | null = null;

  constructor(registry: CommandRegistry, options: PaletteOptions = {}) {
    this.registry = registry;
    this.questionOwner = options.questionOwner;
    this.keyboardPositions = options.keyboardPositions;
    this.turnPage = options.turnPage ?? null;
    this.namesAreSpoken = options.namesAreSpoken ?? !isMac();

    this.backdrop = document.createElement("div");
    this.backdrop.className = "tpdf-palette";
    this.backdrop.style.cssText =
      "position:fixed;inset:0;display:none;z-index:50;" +
      "background:rgba(0,0,0,0.28);align-items:flex-start;justify-content:center;";

    const panel = document.createElement("div");
    this.panel = panel;
    panel.style.cssText =
      "margin-top:12vh;width:min(560px,90vw);border-radius:10px;overflow:hidden;" +
      "background:Canvas;color:CanvasText;box-shadow:0 12px 48px rgba(0,0,0,0.35);" +
      "font:13px/1.5 system-ui,-apple-system,sans-serif;pointer-events:auto;";

    this.input = document.createElement("input");
    this.input.type = "text";
    // What is typed here is a command's name, a page range or a language tag,
    // and the system's suggestions cover the first line of the list: typing
    // "de" for German put a bubble offering "De" over the answer.
    this.input.spellcheck = false;
    this.input.setAttribute("autocorrect", "off");
    this.input.setAttribute("autocapitalize", "off");
    this.input.setAttribute("autocomplete", "off");
    this.input.placeholder = SEARCH_PLACEHOLDER();
    this.input.setAttribute("aria-label", SEARCH_PLACEHOLDER());
    this.input.style.cssText =
      "width:100%;box-sizing:border-box;border:0;outline:none;font:inherit;" +
      "font-size:15px;padding:0.7rem 0.9rem;background:transparent;color:inherit;" +
      "border-bottom:1px solid color-mix(in srgb, currentColor 15%, transparent);";

    this.list = document.createElement("div");
    this.list.setAttribute("role", "listbox");
    this.list.style.cssText = `max-height:${MAX_ROWS * 32}px;overflow-y:auto;`;

    this.heard = document.createElement("div");
    this.heard.setAttribute("role", "status");
    // Hidden visually and present in the accessibility tree: `display:none`
    // would take it out of the tree and silence it (`a11y.ts`, `SR_ONLY`).
    this.heard.style.cssText =
      "position:absolute;width:1px;height:1px;margin:-1px;padding:0;overflow:hidden;" +
      "clip:rect(0 0 0 0);clip-path:inset(50%);white-space:normal;border:0;";

    panel.append(this.input, this.list, this.heard);
    this.backdrop.appendChild(panel);
    document.body.appendChild(this.backdrop);

    this.input.addEventListener("input", () => this.refresh());
    this.input.addEventListener("keydown", this.onKeyDown);
    // Clicking the backdrop, but not the panel, dismisses it.
    this.backdrop.addEventListener("pointerdown", (event) => {
      if (event.target === this.backdrop) this.close();
    });
  }

  destroy(): void {
    this.layoutRequest++;
    this.backdrop.remove();
  }

  /** Whether the palette is showing. */
  get isOpen(): boolean {
    return this.backdrop.style.display !== "none";
  }

  /** Titles currently listed, best first. For the check harness. */
  get visible(): string[] {
    return this.results.map((r) => r.command.title);
  }

  /** Title of the highlighted row, or "". For the check harness. */
  get highlighted(): string {
    return this.results[this.selected]?.command.title ?? "";
  }

  /**
   * Opens the palette with an empty query.
   *
   * The query is cleared rather than kept: a palette that reopens on the last
   * search makes the second use slower than the first, and the recents list
   * already covers "the thing I just did".
   */
  open(): void {
    this.returnFocus =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    this.backdrop.style.display = "flex";
    this.leave();
    this.input.placeholder = SEARCH_PLACEHOLDER();
    this.input.value = "";
    this.refresh();
    this.input.focus();
    void this.refreshShortcuts();
  }

  async refreshShortcuts(): Promise<void> {
    if (!this.keyboardPositions) return;
    const request = ++this.layoutRequest;
    let printed: Record<string, string>;
    try {
      printed = await this.keyboardPositions();
    } catch {
      return; // Keep the last known labels when the platform cannot answer.
    }
    if (request !== this.layoutRequest) return;
    setPrintedKeys(printed);
    relabelCommands(this.registry);
    if (this.isOpen && !this.asking) {
      this.paint();
      this.revealSelection();
    }
  }

  /**
   * Re-ranks against the registry as it is now, if that is what is on screen.
   *
   * For a command list that can change while the palette is open --- the recent
   * documents are refreshed from disk when it opens, and the answer lands a
   * moment later. Ignored in argument mode for the same reason {@link refresh}
   * is: the input is a value there, and rebuilding under it would run whatever
   * had risen to the top instead of the command being answered.
   */
  reload(): void {
    if (!this.isOpen || this.asking) return;
    const previous = this.results[this.selected]?.command;
    this.results = this.registry.search(this.input.value).slice(0, 64);
    if (previous) {
      const key = previous.selectionKey ?? previous.id;
      this.selected = this.results.findIndex(
        ({ command }) => (command.selectionKey ?? command.id) === key,
      );
    }
    this.paint();
    this.revealSelection();
  }

  close(): void {
    if (!this.isOpen) return;
    this.backdrop.style.display = "none";
    this.leave();
    this.returnFocus?.focus();
  }

  /**
   * Stops asking for an argument, telling the command it was not answered.
   *
   * **Every way out of argument mode but a submit comes through here** ---
   * Escape back to the list, closing, a click on the backdrop, reopening, and
   * asking for another command --- and that is the whole reason it is one
   * function: `CommandArgument.dismissed` is what releases a file an insert is
   * holding, and a route out that set `asking` to null itself would be the one
   * that leaks it. A submit clears `asking` before it closes, so it is not a
   * dismissal.
   */
  private leave(): void {
    const left = this.asking;
    this.ownerStillCurrent = undefined;
    this.asking = null;
    this.input.setAttribute("aria-label", SEARCH_PLACEHOLDER());
    this.heard.textContent = "";
    this.letDocumentThrough(false);
    left?.argument?.dismissed?.();
  }

  /**
   * Whether the document behind the palette takes the wheel and the mouse.
   *
   * On while a value is typed. The values asked for are mostly page numbers,
   * and the reader picks them by looking: "slides 2, 3-5 and 10" is decided by
   * scrolling through the deck, not remembered beforehand. A dimmed backdrop
   * that swallowed the wheel made the reader close the palette, look, and
   * start the command again for every page they were unsure of.
   *
   * So the backdrop stops being a layer: no dimming, no pointer events, and the
   * panel moves to the bottom of the window, where it covers the foot of a page
   * rather than the title of a slide. The cost is that a click outside no
   * longer closes the palette while it asks --- it reaches the document
   * instead --- and Escape remains the way out.
   *
   * Turned off in {@link leave}, which every route out of argument mode reaches,
   * a submit included through {@link close}.
   */
  private letDocumentThrough(on: boolean): void {
    const style = this.backdrop.style;
    style.pointerEvents = on ? "none" : "auto";
    style.background = on ? "transparent" : "rgba(0,0,0,0.28)";
    style.alignItems = on ? "flex-end" : "flex-start";
    this.panel.style.marginTop = on ? "0" : "12vh";
    this.panel.style.marginBottom = on ? "6vh" : "0";
  }

  /** Whether the document behind takes the wheel. For the check harness. */
  get isLettingDocumentThrough(): boolean {
    return this.backdrop.style.pointerEvents === "none";
  }

  /** Whether a value is being typed rather than a command searched for. */
  get isAsking(): boolean {
    return this.asking !== null;
  }

  /** What the input is asking for, or "". For the check harness. */
  get prompt(): string {
    return this.asking ? this.input.placeholder : "";
  }

  /**
   * Opens the palette straight into a command's argument.
   *
   * This is what a keybinding for such a command calls. Routing it through the
   * palette rather than giving the command a `run` that opens a dialog keeps
   * one implementation of "ask for a value": two would drift, and the one
   * reached by the shortcut is the one nobody checks.
   */
  askFor(id: string, prepare?: () => void): void {
    const command = this.registry.find(id);
    if (!command?.argument) return;
    if (prepare) {
      // The previous question's dismissal releases its list. Install the new
      // list afterwards, before checking the command that needs it.
      this.close();
      prepare();
    }
    if (!(command.enabled?.() ?? true)) return;
    if (!this.isOpen) this.open();
    this.ask(command);
  }

  /** Switches the input to collecting a command's argument. */
  private ask(command: Command): void {
    if (!command.argument) return;
    this.leave();
    this.ownerStillCurrent = this.questionOwner?.();
    this.asking = command;
    this.letDocumentThrough(true);
    this.input.value = "";
    this.input.placeholder = command.argument.placeholder;
    // The field's name is what a screen reader says of it, and the placeholder
    // is not its name: until 2026-11-15 the field stayed "Run a command" while
    // it asked for pages, and NVDA said nothing at all when Enter chose
    // *Extract pages*. A name change on the focused field is read out.
    this.input.setAttribute("aria-label", askedName(command));
    this.paint();
    this.input.focus();
  }

  /** Leaves argument mode, back to the command list. */
  private stopAsking(): void {
    this.leave();
    this.input.placeholder = SEARCH_PLACEHOLDER();
    this.input.value = "";
    this.refresh();
  }

  /**
   * Runs the highlighted command, or asks for its argument first.
   *
   * A command that needs a value does not close the palette --- there would be
   * nowhere left to type it.
   */
  runSelected(): void {
    if (this.asking) {
      this.submitArgument();
      return;
    }
    const chosen = this.results[this.selected];
    if (chosen?.command.argument) {
      this.ask(chosen.command);
      return;
    }
    // Close first: a command that moves focus --- the find field, a dialog ---
    // must not have it taken back by `returnFocus` a moment later.
    this.close();
    if (chosen) this.registry.run(chosen.command.id);
  }

  /** Runs the command being asked about, if the value is usable. */
  private submitArgument(): void {
    const command = this.asking;
    if (!command?.argument) return;
    const current = this.ownerStillCurrent;
    if (current && !current()) {
      this.close();
      return;
    }
    const raw = this.input.value;
    // A refused value leaves the palette exactly as it is, still showing why.
    // Closing on a bad value would discard what was typed and say nothing.
    if (command.argument.problem(raw) !== null) return;
    // Answered, so not dismissed: cleared before the close, which would
    // otherwise report it as abandoned.
    this.asking = null;
    this.close();
    // Unless the registry would not run it after all --- a command whose
    // document went away while it was being asked --- in which case it was
    // abandoned, and whatever it holds is released.
    if ((current && !current()) || !this.registry.run(command.id, raw))
      command.argument.dismissed?.();
  }

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    if (event.isComposing) return;
    if (event.key === "ArrowDown") this.move(1);
    else if (event.key === "ArrowUp") this.move(-1);
    else if (event.key === "Enter") this.runSelected();
    else if (this.asking && this.turnPage && (event.key === "PageDown" || event.key === "PageUp")) {
      // A one-line input does nothing with these, and the viewer cannot see
      // them while the input has focus.
      this.turnPage(event.key === "PageDown");
    } else if (event.key === "Escape") {
      // One level at a time. Escaping out of a mistyped page number should
      // leave the palette open on the command list, not send the reader back
      // to the document to start again.
      if (this.asking) this.stopAsking();
      else this.close();
    } else return;
    event.preventDefault();
    // The palette owns these keys entirely; letting them reach the viewer
    // underneath would scroll the page behind the open panel.
    event.stopPropagation();
  };

  private move(delta: number): void {
    const count = this.results.length;
    if (count === 0) return;
    const from = this.selected < 0 && delta < 0 ? 0 : this.selected;
    this.selected = (from + delta + count) % count;
    this.paint();
    this.revealSelection();
  }

  private revealSelection(): void {
    this.list.children[this.selected]?.scrollIntoView({ block: "nearest" });
  }

  private refresh(): void {
    if (this.asking) {
      // In argument mode the input is a value, not a query: searching on it
      // would rebuild the command list underneath and, on Enter, run whatever
      // had risen to the top instead of the command being answered.
      this.paint();
      return;
    }
    this.results = this.registry.search(this.input.value).slice(0, 64);
    this.selected = 0;
    this.paint();
  }

  private paint(): void {
    this.list.replaceChildren();

    if (this.asking?.argument) {
      const raw = this.input.value;
      const problem = this.asking.argument.problem(raw);
      // What is being asked, and by which command, for as long as it is. The
      // placeholder said it and was gone at the first character typed, and
      // the command's name was nowhere: a reader who looked away came back to
      // "Yes; No; Not yet" over "3 choices. Then drag the field onto the
      // page." with nothing to say what the choices were for. Seen in a
      // picture of the window, 2026-10-13.
      const asked = document.createElement("div");
      asked.style.cssText = "padding:0.5rem 0.9rem 0;";
      const title = document.createElement("div");
      title.textContent = bareTitle(this.asking);
      title.style.cssText = "font-weight:600;";
      const wanted = document.createElement("div");
      wanted.textContent = this.asking.argument.placeholder;
      wanted.style.cssText = "opacity:0.6;";
      asked.append(title, wanted);
      if (this.turnPage) {
        const browse = document.createElement("div");
        browse.textContent = TEXT().browse;
        browse.style.cssText = "opacity:0.6;font-size:12px;";
        asked.append(browse);
      }
      const row = document.createElement("div");
      row.style.cssText = `padding:0.6rem 0.9rem;${problem ? "opacity:0.55;" : ""}`;
      row.textContent = problem ?? this.asking.argument.preview(raw);
      this.list.append(asked, row);
      // Only when it says something new: an unchanged text is not announced
      // again, and an empty field has nothing to say yet.
      const heard =
        raw !== "" ? row.textContent : this.namesAreSpoken ? "" : askedName(this.asking);
      if (this.heard.textContent !== heard) this.heard.textContent = heard;
      return;
    }

    if (this.results.length === 0) {
      const empty = document.createElement("div");
      empty.style.cssText = "padding:0.6rem 0.9rem;opacity:0.55;";
      empty.textContent = TEXT().noMatch;
      this.list.appendChild(empty);
      return;
    }

    this.results.forEach((result, index) => {
      const row = document.createElement("div");
      row.setAttribute("role", "option");
      row.setAttribute("aria-selected", String(index === this.selected));
      row.style.cssText =
        "display:flex;align-items:center;gap:0.75rem;padding:0.35rem 0.9rem;" +
        "cursor:default;" +
        (index === this.selected
          ? "background:color-mix(in srgb, currentColor 12%, transparent);"
          : "");

      const title = document.createElement("span");
      title.style.flex = "1";
      title.append(...highlight(result));
      row.appendChild(title);

      if (result.keyword) {
        // The word that found this row, since nothing in the title shows it.
        const word = document.createElement("span");
        word.textContent = result.keyword;
        word.style.cssText = "opacity:0.6;font-style:italic;";
        row.appendChild(word);
      }

      if (result.command.keys) {
        const keys = document.createElement("span");
        keys.textContent = result.command.keys;
        keys.style.cssText = "opacity:0.6;font-variant-numeric:tabular-nums;";
        row.appendChild(keys);
      }

      // Keep the input focused. Dispatch only once the browser confirms a click,
      // so a secondary press or the beginning of a touch scroll cannot run an edit.
      row.addEventListener("pointerdown", (event) => {
        if (event.button === 0 && event.pointerType !== "touch") event.preventDefault();
      });
      row.addEventListener("click", (event) => {
        if (event.button !== 0) return;
        this.selected = index;
        this.runSelected();
      });

      this.list.appendChild(row);
    });
  }
}

/** A command's title with the matched characters emboldened. */
function highlight(result: Ranked): Node[] {
  const { title } = result.command;
  const marks = new Set(result.positions);
  const nodes: Node[] = [];
  let run = "";
  let runMatched = false;

  const flush = (): void => {
    if (!run) return;
    if (runMatched) {
      const strong = document.createElement("strong");
      strong.textContent = run;
      nodes.push(strong);
    } else {
      nodes.push(document.createTextNode(run));
    }
    run = "";
  };

  for (let index = 0; index < title.length; index++) {
    const matched = marks.has(index);
    if (matched !== runMatched) {
      flush();
      runMatched = matched;
    }
    run += title[index];
  }
  flush();
  return nodes;
}
