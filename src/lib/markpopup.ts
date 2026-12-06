/**
 * The note on a highlight the reader made, and the button that takes it off.
 *
 * ## Why this is not `commentpopup.ts`
 *
 * That one shows what somebody else wrote in the file: an author, a date, a
 * kind, replies --- a document, whose body the reader can arm an editor over and
 * whose other fields are the file's. This one is a form over a single string
 * the reader owns from the start, plus the one destructive action a mark has. They share
 * their placement (`popup.ts`) and nothing else, and folding them together would
 * mean a widget that is a form or a document depending on where its subject came
 * from.
 *
 * **The asymmetry stayed when the reason for it went.** This paragraph used to
 * say a comment out of the file could not be edited at all, because the model
 * knew nothing about it. Since 2026-08-29 the model does: `Command::Rewrite`
 * names an annotation by the object the *file* gave it, and `commentpopup.ts`
 * has an editor of its own. What is still true is that the editor is over
 * there and not here, and the reason is the one this note opens with --- a
 * comment is a document with an author, a date and replies, and a mark is a
 * form over one string the reader owns. Folding them together now would be the
 * same mistake with one fewer excuse.
 *
 * ## The note commits when the popup closes
 *
 * Not on every keystroke, which would put a journal entry between every two
 * letters and make undo useless. Not on a button either: a reader who types and
 * clicks away has said what they wanted to say, and the alternative is a box
 * that silently discards it.
 *
 * **What is typed is reported on every keystroke all the same**, through
 * `onDraft`, and that is not a commit: it is for the page, which draws a text
 * box's words and a field's name and shows them as they are typed. Nothing
 * reaches the journal by it. `markdraft.ts` has the rest.
 *
 * **Escape commits too.** It is the ordinary "I am done with this box" key here
 * rather than a cancel, because the thing it would cancel is text somebody just
 * typed. What it cannot do is lose work, which a discarding Escape does the
 * first time it is pressed by reflex.
 *
 * The one thing that does *not* commit is removing the mark: the note goes with
 * it, so committing first would journal a note onto a highlight that the very
 * next command deletes.
 *
 * ## The swatch row is six colours, not seven
 *
 * `markcolors.ts` has a seventh, its `DEFAULT_SWATCH`, and it is deliberately
 * not here. It means *each kind's own colour* --- a concept about the marks a
 * reader has not made yet --- and a row of swatches is a row of colours you can
 * see. Every default is reachable anyway, because yellow and red are in the row
 * and they are the defaults, byte for byte.
 *
 * The `Colour:` commands are the other half and they carry all seven, because
 * from the palette a reader is setting what the *next* mark will be as often as
 * recolouring this one.
 */

import { isSaved } from "./savedfields";
import { CommentFormatting, type CommentField, type CommentStyle } from "./commentformat";
import type { MarkKind, MarkView } from "./pages";
import { catalog, message } from "./i18n";
import { PointerDrag, type DragPoint } from "./drag";
import { place, POPUP_WIDTH, PopupSubmission, type Anchor } from "./popup";
import { cssColor, PALETTE, sameColor, type MarkColor, type Swatch } from "./markcolors";

export function canRecolorMark(mark: MarkView): boolean {
  return !isSaved(mark.id) && mark.kind !== "signature" && mark.kind !== "picture";
}

/** What the popup does on the reader's behalf. The viewer supplies all three. */
export interface MarkPopupOptions {
  /** Change a signature's size while keeping its proportions. */
  onSignatureSize?: (mark: number, width: number) => void;
  /** The note was changed and the popup is closing. Only ever with new text. */
  onNote: (mark: number, note: string, styles?: CommentStyle[]) => unknown;
  /**
   * What the box holds changed while it is open on this mark.
   *
   * Every keystroke, and nothing is committed by it: {@link onNote} is still
   * the one moment the model hears. This is for the page, which draws a text
   * box's words and a field's name and would otherwise show the old ones until
   * the box closed. See `markdraft.ts`.
   *
   * Required for {@link onOpen}'s reason.
   */
  onDraft: (mark: number, note: string) => void;
  /** Remove this mark. The popup closes without committing its note. */
  onRemove: (mark: number) => void;
  /**
   * Draw this mark in this colour. Only ever with a colour it is not already.
   *
   * Unlike {@link onNote}, which waits for the box to close: a swatch press is
   * the whole gesture and the reader is looking at the mark while they make it,
   * so holding it back would mean a colour that appears when the popup is
   * dismissed. One press, one journal entry, one undo.
   */
  onRecolor: (mark: number, color: MarkColor) => void;
  /** The popup asked to be closed --- Escape, or the close button. */
  onClose: (restoreFocus?: boolean) => void;
  /**
   * The box opened on a mark, or closed. Fires only when that changed.
   *
   * **Here rather than at the viewer's four `hide` calls**, which is the
   * distinction this repository records as *"Recording a jump at the call sites
   * is a rule; recording it inside the primitive is a mechanism"*. Those four
   * carry five reasons between them --- Escape and the close button share one,
   * and the others are removing the mark, an undo taking the mark out from under
   * the box, the mark scrolling off the page, and the viewer being torn down.
   * A caller that had to announce each would be four places to forget.
   *
   * Required rather than optional, unlike the viewer's own callbacks: an
   * optional one is exactly what `onDrawn` was when it shipped unwired.
   */
  onOpen: (mark: number | null) => void;
}

const TEXT = catalog({
  "en-US": {
    highlight: "Highlight",
    underline: "Underline",
    strikeout: "Strikeout",
    squiggly: "Squiggly",
    note: "Comment",
    square: "Box",
    ellipse: "Ellipse",
    textbox: "Text box",
    field: "Form field",
    stamp: "Stamp",
    signature: "Signature",
    picture: "Picture",
    line: "Line",
    link: "Link",
    arrow: "Arrow",
    polygon: "Polygon",
    polyline: "Polyline",
    ink: "Drawing",
    together: "Shift-click another to arrange them together",
    markNote: "Mark note",
    note_: "Note",
    size: "Size: ",
    smaller: "Smaller",
    larger: "Larger",
    removeKind: (name: string) => `Remove ${name.toLowerCase()}`,
    fieldName: "Field name",
    goesTo: "Goes to: a page number or a web address",
    closeNote: "Close note",
  },
  "de-DE": {
    highlight: "Hervorhebung",
    underline: "Unterstreichung",
    strikeout: "Durchstreichung",
    squiggly: "Wellenlinie",
    note: "Kommentar",
    square: "Rechteck",
    ellipse: "Ellipse",
    textbox: "Textkasten",
    field: "Formularfeld",
    stamp: "Stempel",
    signature: "Unterschrift",
    picture: "Bild",
    line: "Linie",
    link: "Link",
    arrow: "Pfeil",
    polygon: "Polygon",
    polyline: "Linienzug",
    ink: "Zeichnung",
    together: "Umschalt-Klick auf eine weitere, um sie gemeinsam anzuordnen",
    markNote: "Notiz zur Markierung",
    note_: "Notiz",
    size: "Größe: ",
    smaller: "Kleiner",
    larger: "Größer",
    removeKind: (name: string) => `${name} entfernen`,
    fieldName: "Feldname",
    goesTo: "Ziel: eine Seitenzahl oder eine Webadresse",
    closeNote: "Notiz schließen",
  },
});

/**
 * The word a reader sees for each kind.
 *
 * Ours, in their language, not the file's --- the same posture `comments.ts`
 * takes with `labelFor`. "Strikeout" rather than the PDF's `/StrikeOut`, which
 * is a name in a file and not a word anybody says.
 */
const NAMES: Record<MarkKind, string> = {
  highlight: TEXT().highlight,
  underline: TEXT().underline,
  strikeout: TEXT().strikeout,
  // "Squiggly", where the PDF subtype, the serde name and the reader's word are
  // all the same --- the second kind of which that is true, after `ellipse`, and
  // for the same reason: there is no better everyday word, so there is nothing
  // for a third spelling to fix. `comments.ts` already answers "Squiggly" for a
  // document's own, so the two tables agree without being arranged to.
  squiggly: TEXT().squiggly,
  // "Comment", never "Note". The note is the *text*, and every mark has one ---
  // a box headed "Note" beside a field holding the note would be naming the
  // field rather than the thing being removed.
  note: TEXT().note,
  // "Box", never "Square". The PDF subtype is `/Square` and the serde name is
  // `square`, and neither is what a reader would call the rectangle they just
  // dragged round a figure --- one that is actually square is the rare case.
  // The third spelling, and the same arrangement as `note` above.
  square: TEXT().square,
  // "Ellipse", where the PDF subtype is `/Circle` and the serde name is
  // `ellipse`. The one shape kind whose three spellings do not all differ ---
  // and `/Circle` is the one that had to go, for `square`'s reason above: an
  // ellipse a reader drags out is almost never circular.
  //
  // **And it is the word `comments.ts` already uses**, found rather than
  // arranged, exactly as `ink` above was: `labelFor` has answered "Ellipse" for
  // a document's own `/Circle` since the comment panel was built. That matters
  // more here than it did there, because this is the kind a reader can make
  // *and* meet again --- draw one, save, reopen, and the mark is now something
  // `annots.rs` read out of the file. Two tables disagreeing would have named
  // one shape two ways in one window.
  ellipse: TEXT().ellipse,
  // "Text box", where the PDF subtype is `/FreeText` and the serde name is
  // `textbox`. A third spelling again: "free" in the file's name means
  // unattached to a text selection, a distinction only the specification draws.
  //
  // **This is the one kind whose note box is not optional.** For every other
  // mark the note is a remark about something drawn; here it is the thing on the
  // page, so the field a reader types in is the mark itself.
  textbox: TEXT().textbox,
  // "Form field". Its note is its name, which is why the box a reader types in
  // is labelled as a name for this kind: see {@link noteLabel}.
  field: TEXT().field,
  // "Stamp", the third kind whose PDF subtype, serde name and reader's word
  // are one word --- after "Squiggly" and "Ellipse", and for their reason.
  stamp: TEXT().stamp,
  signature: TEXT().signature,
  picture: TEXT().picture,
  // The words `comments.ts`'s `labelFor` already gives a document's own
  // `/Line`, `/Polygon` and `/PolyLine`, so one shape is named one way in one
  // window. An arrow is a `/Line` in the file and an arrow to a reader.
  line: TEXT().line,
  link: TEXT().link,
  arrow: TEXT().arrow,
  polygon: TEXT().polygon,
  polyline: TEXT().polyline,
  // "Drawing", never "Ink". `/Ink` is the file's spelling, `ink` is the serde
  // name, and inside this codebase "ink" already means how a mark is laid down
  // --- `Paint` in `save.rs`, `markBand` here. A reader who drew a line and
  // wants it gone is looking for the thing they drew, not for the substance.
  //
  // **And it is the word `comments.ts` already uses**, which was found rather
  // than arranged: `labelFor` has answered "Drawing" for a document's own
  // `/Ink` since the comment panel was built. The two tables name different
  // things --- that one labels marks the file arrived with, this one labels the
  // reader's --- so nothing forces them to agree, and a reader looking at both
  // panels would notice if they did not.
  ink: TEXT().ink,
};

/**
 * The word a reader sees for a kind, for anything that is not this popup.
 *
 * The marks panel lists the same nine kinds and has to call them the same
 * things. A second table would be two tables agreeing right up until somebody
 * renamed one --- the drift this repository already keeps `comments.ts`'s
 * `labelFor` in step with by hand, and there is no reason to add a third
 * spelling of the reader's own marks.
 */
export function nameOf(kind: MarkKind): string {
  return NAMES[kind];
}

/**
 * What a control that takes a mark of `kind` off says: one phrase for the note
 * box's button and the marks panel's, worded per language rather than by
 * lowering the name, which German nouns do not allow.
 */
export function removeLabel(kind: MarkKind): string {
  return TEXT().removeKind(NAMES[kind]);
}

/** What the box says when a press with Shift would pick another mark to arrange with this one. */
export const TOGETHER = TEXT().together;

/** The least room kept between a dragged box and the host's edge, in pixels. */
const DRAG_MARGIN = 8;

/** The note editor for one mark the reader made. */
export class MarkPopup {
  private readonly signatureSize = document.createElement("div");
  private signatureWidth = 0;
  private readonly host: HTMLElement;
  private readonly element: HTMLElement;
  private readonly formatting: CommentFormatting;
  private input: CommentField;
  private readonly plain: HTMLTextAreaElement;
  private readonly opts: MarkPopupOptions;
  private readonly submission = new PopupSubmission();
  private shown: number | null = null;
  /**
   * How far the reader has dragged the box from where it is placed.
   *
   * The box sits beside its mark and can cover the next field or the line a
   * reader is working from, so its heading drags it aside. Kept as an offset
   * and not as a position, because the box is placed again on every frame
   * while it is open: a position would be overwritten by the next scroll, and
   * an offset goes with the mark. It is for one opening of one mark.
   */
  private moved = { x: 0, y: 0 };
  /** Where the box was last placed, before {@link moved}. */
  private placed = { left: 0, top: 0 };
  /**
   * The line that says Shift picks another mark to arrange with this one.
   *
   * A reader who pressed one field and then the next found the first one let
   * go, and nothing said that Shift keeps it. Shown only while it is true and
   * useful, which the viewer decides: see {@link offerTogether}.
   */
  private readonly together = document.createElement("div");
  /** The header's word, and the button's, both of which name the kind. */
  private readonly title: HTMLElement;
  private readonly remove: HTMLButtonElement;
  /** What the field held when it was last filled, so a no-op sends nothing. */
  private was = "";
  /** One button per swatch, in {@link offered} order, so `show` can mark one on. */
  private readonly swatches: HTMLButtonElement[] = [];
  /**
   * The swatches this row draws: every one that is a colour.
   *
   * Narrowed rather than filtered loosely, and the type is doing real work:
   * {@link swatches} is built one-for-one from this list and {@link showColor}
   * indexes the two together, so a `Swatch` in here whose `rgb` is `null` would
   * have no button and slide every ring one place along. With the predicate,
   * that state cannot be written.
   */
  private readonly offered: readonly (Swatch & { rgb: MarkColor })[] = PALETTE.filter(
    (entry): entry is Swatch & { rgb: MarkColor } => entry.rgb !== null,
  );

  constructor(host: HTMLElement, opts: MarkPopupOptions) {
    this.host = host;
    this.opts = opts;
    // Built here rather than in `header` and `actions`, which run once each in
    // the constructor: `show` has to rewrite both when a mark of another kind
    // takes the box over, and it can only do that if it holds them.
    this.title = document.createElement("strong");
    this.remove = document.createElement("button");

    this.element = document.createElement("div");
    this.element.setAttribute("role", "dialog");
    // Not the kind. The label names the *dialog*, and a screen reader announces
    // it when the box opens; a name that changed per mark would read as three
    // different dialogs, and the kind is the first thing inside it anyway.
    this.element.setAttribute("aria-label", TEXT().markNote);
    this.element.tabIndex = -1;
    this.element.style.cssText =
      "position:absolute;display:none;z-index:5;box-sizing:border-box;" +
      `width:${POPUP_WIDTH}px;max-height:85%;overflow-y:auto;` +
      "padding:0.6rem 0.7rem;border-radius:8px;" +
      "background:Canvas;color:CanvasText;" +
      "border:1px solid color-mix(in srgb, currentColor 25%, transparent);" +
      "box-shadow:0 6px 24px rgba(0,0,0,0.25);" +
      "font:13px/1.45 system-ui,-apple-system,sans-serif;";
    // A press inside must not reach the page underneath, where it would start a
    // text selection and --- because the press lands outside the mark --- close
    // the popup the reader is typing in.
    this.element.addEventListener("pointerdown", (event) => event.stopPropagation());
    this.element.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      // Stopped here as well as prevented: the page's own handler reads Escape
      // as "clear the selection", and the reader is asking about this box.
      event.stopPropagation();
      this.opts.onClose();
    });

    this.plain = document.createElement("textarea");
    this.plain.style.cssText =
      "box-sizing:border-box;width:100%;resize:vertical;" +
      "background:transparent;color:inherit;font:inherit;" +
      "border:1px solid color-mix(in srgb, currentColor 25%, transparent);" +
      "border-radius:5px;padding:0.3rem 0.4rem;";
    this.formatting = new CommentFormatting();
    this.input = this.formatting.field;
    const draft = () => {
      if (this.shown !== null) this.opts.onDraft(this.shown, this.input.value);
    };
    this.input.addEventListener("input", draft);
    this.plain.addEventListener("input", draft);

    this.signatureSize.textContent = TEXT().size;
    for (const [label, factor] of [
      [TEXT().smaller, 0.8],
      [TEXT().larger, 1.25],
    ] as const) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = label;
      button.style.cssText = "margin:0 6px 8px 0;padding:4px 8px";
      button.addEventListener("click", () => {
        if (this.shown !== null)
          this.opts.onSignatureSize?.(
            this.shown,
            Math.max(4, Math.min(2000, this.signatureWidth * factor)),
          );
      });
      this.signatureSize.append(button);
    }
    this.together.textContent = TOGETHER;
    this.together.hidden = true;
    this.together.style.cssText = "margin-top:0.35rem;opacity:0.6;font-size:12px;";
    this.element.append(
      this.header(),
      this.colors(),
      this.signatureSize,
      this.formatting.element,
      this.input,
      this.together,
      this.actions(),
    );
    host.appendChild(this.element);
  }

  /** The mark whose note is open, or `null`. */
  get openId(): number | null {
    return this.shown;
  }

  get body() {
    return { note: this.input.value, styles: this.formatting.styles };
  }

  get hasDraft(): boolean {
    return this.shown !== null && (this.input.value !== this.was || this.formatting.changed);
  }

  get canCloseOnScroll(): boolean {
    return this.submission.canCloseOnScroll;
  }

  /** The popup element. For the check harness. */
  get node(): HTMLElement {
    return this.element;
  }

  /**
   * The note field itself. For the check harness.
   *
   * The element rather than a `focused` boolean, because the two harnesses ask
   * the question differently and neither can ask the other's way: `viewercheck`
   * compares it with `document.activeElement` in a real webview, and the vitest
   * fake DOM records `focus()` on the element instead. A getter answering one of
   * those would leave the other unable to see the keyboard at all.
   */
  get field(): CommentField {
    return this.input;
  }

  /** The note as the box now holds it. For the check harness. */
  get text(): string {
    return this.input.value;
  }

  /**
   * Shows `mark`'s note, anchored to `at`.
   *
   * `focus` moves the keyboard into the box, which is what a reader who clicked
   * the mark to type on it wants --- unlike the comment popup, where focus would
   * take the arrow keys away from the page for no gain. There is nothing to read
   * here that is not editable.
   *
   * `together` is {@link offerTogether}'s answer for this mark as the box
   * opens; left out, the line is not shown.
   */
  show(mark: MarkView, at: Anchor, focus: boolean, together = false): void {
    // A second mark clicked while the first is open is still a close, and its
    // note has to be committed before this one takes the box over.
    if (this.shown !== null && this.shown !== mark.id) {
      this.submission.after(
        () => this.writeDraft(),
        () => this.display(mark, at, focus, together),
        () => this.input.focus(),
      );
    } else {
      this.submission.cancelNavigation();
      this.display(mark, at, focus, together);
    }
  }

  private display(mark: MarkView, at: Anchor, focus: boolean, together: boolean): void {
    const was = this.shown;
    this.shown = mark.id;
    if (was !== mark.id) this.moved = { x: 0, y: 0 };
    // Both labels follow the mark, because the box is the one place that knows
    // which mark a reader means --- the Edit menu's item says "Remove mark",
    // since it is chosen with the pointer somewhere else entirely and cannot.
    this.title.textContent = NAMES[mark.kind];
    this.remove.textContent = removeLabel(mark.kind);
    // A field's note is its name and a link's is where it goes, so the box
    // says so and is one line for both.
    const label =
      mark.kind === "field"
        ? TEXT().fieldName
        : mark.kind === "link"
          ? TEXT().goesTo
          : TEXT().note_;
    const rich = !["field", "link", "textbox"].includes(mark.kind);
    const field = rich ? this.formatting.field : this.plain;
    if (this.input !== field) {
      this.element.insertBefore(field, this.input);
      this.input.remove();
      this.input = field;
    }
    this.formatting.element.hidden = !rich;
    this.input.setAttribute("aria-label", label);
    this.plain.placeholder = label;
    this.plain.rows = mark.kind === "field" || mark.kind === "link" ? 1 : 3;
    this.syncMark(mark, was !== mark.id);
    this.signatureSize.hidden = mark.kind !== "signature" && mark.kind !== "picture";
    for (const button of this.swatches) button.hidden = !canRecolorMark(mark);
    this.together.hidden = !together;
    this.element.style.display = "block";
    this.place(at);
    if (focus) this.input.focus();
    if (was !== mark.id) this.opts.onOpen(mark.id);
  }

  /**
   * Shows or hides the line about Shift while the box stays open.
   *
   * Whether it is true is the viewer's to say and changes under an open box:
   * the mark is let go with Shift, or the only other one on the page is
   * removed. So the viewer says it again on every frame, and nothing here
   * remembers an answer.
   */
  offerTogether(on: boolean): void {
    this.together.hidden = !on;
  }

  /** The line about Shift. For the check harness. */
  get togetherLine(): HTMLElement {
    return this.together;
  }

  /** Follow journal updates without replacing the note currently being typed. */
  syncMark(mark: MarkView, changedMark = false): void {
    if (this.shown !== mark.id) return;
    // Picking the already selected sidebar row only refocuses its editor.
    // A pristine editor can still follow undo or a change in the other view.
    const rich = this.input === this.formatting.field;
    if (changedMark || (!this.hasDraft && !this.input.readOnly)) {
      const refilled = !changedMark && this.input.value !== mark.note;
      this.was = mark.note;
      if (
        changedMark ||
        refilled ||
        JSON.stringify(mark.styles ?? []) !== JSON.stringify(this.formatting.styles)
      ) {
        this.formatting.load(rich ? mark.note : "", rich ? mark.styles : []);
        if (!rich) this.input.value = mark.note;
      }
      if (refilled) this.opts.onDraft(mark.id, mark.note);
    }
    this.showColor(mark.color);
    this.signatureWidth = (mark.quads[2] ?? 0) - (mark.quads[0] ?? 0);
  }

  /**
   * Puts the keyboard in the note field.
   *
   * For the route that opens the box without taking focus --- the keyboard walk
   * through marks, which leaves it on the page so that the next press steps
   * again. Does nothing when the box is closed, so a stray Enter on a document
   * with no note open cannot focus a hidden field.
   */
  focusField(): void {
    if (this.shown === null) return;
    this.input.focus();
  }

  /**
   * Hides the popup, committing the note unless told not to.
   *
   * `commit` is false where the mark is going or already gone --- a removal, or
   * an undo that took the highlight off the page under the box. Sending a note
   * for a mark the model no longer has is a refusal the reader would see as an
   * error, for doing nothing wrong.
   */
  hide(commit = true, closed?: () => void): void {
    if (this.shown === null) return;
    const close = () => this.dismiss(closed);
    if (commit)
      this.submission.after(
        () => this.writeDraft(),
        close,
        () => this.input.focus(),
      );
    else close();
  }

  private dismiss(closed?: () => void): void {
    this.submission.cancelNavigation();
    this.shown = null;
    this.element.style.display = "none";
    this.input.value = "";
    this.opts.onOpen(null);
    closed?.();
  }

  /** File operations close this box only after its words are in the journal. */
  async settleDraft(restoreFocus = true, beforeClose?: Promise<unknown>): Promise<void> {
    const mark = this.shown;
    if (mark === null) return;
    await this.saveDraft();
    if (beforeClose) await beforeClose;
    if (this.shown === mark) this.opts.onClose(restoreFocus);
  }

  async saveDraft(): Promise<void> {
    await this.writeDraft();
  }

  private writeDraft(): void | Promise<void> {
    if (this.submission.pending) return this.submission.pending;
    const mark = this.shown;
    if (mark === null) return;
    const words = this.input.value;
    const before = this.was;
    const previousStyles = this.formatting.baseline;
    if (this.hasDraft) {
      this.formatting.baseline = this.formatting.styles;
      // A click-away during the write must not submit the same edit twice.
      this.was = words;
      return this.submission.write(
        this.input,
        () => this.opts.onNote(mark, words, ...this.formatting.args),
        () => {
          if (this.shown === mark) {
            this.was = before;
            this.formatting.baseline = previousStyles;
            this.opts.onDraft(mark, this.input.value);
          }
        },
      );
    }
  }

  /** Moves the popup to a new anchor, without rebuilding it. See `popup.ts`. */
  place(at: Anchor): void {
    if (this.shown === null) return;
    place(this.host, this.element, at);
    this.placed = {
      left: Number.parseFloat(this.element.style.left) || 0,
      top: Number.parseFloat(this.element.style.top) || 0,
    };
    this.settle();
  }

  /**
   * Puts the box where it was placed plus where it was dragged, inside the host.
   *
   * Held to the host's edges by the offset itself and not only by what is
   * drawn: an offset left pointing past an edge would have to be dragged back
   * through before the box moved again.
   */
  private settle(): void {
    const within = (value: number, size: number, room: number): number =>
      Math.max(DRAG_MARGIN, Math.min(value, Math.max(DRAG_MARGIN, room - size - DRAG_MARGIN)));
    const left = within(this.placed.left + this.moved.x, POPUP_WIDTH, this.host.clientWidth);
    const top = within(
      this.placed.top + this.moved.y,
      this.element.offsetHeight || 0,
      this.host.clientHeight,
    );
    this.moved = { x: left - this.placed.left, y: top - this.placed.top };
    this.element.style.left = `${Math.round(left)}px`;
    this.element.style.top = `${Math.round(top)}px`;
  }

  /**
   * The swatch buttons, in {@link PALETTE} order. For the check harness.
   *
   * The elements rather than a "which one is on" number, for the reason
   * {@link field} gives: `viewercheck` presses one in a real webview and reads
   * `aria-pressed` back off it, and a number would be this file agreeing with
   * itself about a row nothing had looked at.
   */
  get colorButtons(): readonly HTMLButtonElement[] {
    return this.swatches;
  }

  /** Puts the row's pressed state on whichever swatch matches `color`. */
  private showColor(color: MarkColor): void {
    this.swatches.forEach((button, at) => {
      const rgb = this.offered[at]?.rgb ?? null;
      // `null` only for an index past the end, which the one-for-one build above
      // makes unreachable --- and it rings nothing rather than ringing the first
      // swatch, so an unreachable case stays the quiet one.
      button.setAttribute("aria-pressed", String(sameColor(rgb, color)));
      // Not a border colour, which would be invisible on the swatch whose own
      // colour it is. A ring outside the button reads on every one of them.
      button.style.boxShadow = sameColor(rgb, color)
        ? "0 0 0 2px Canvas, 0 0 0 4px CanvasText"
        : "none";
    });
  }

  /**
   * The colours this mark can be drawn in.
   *
   * Buttons rather than a `<select>`: a colour is a thing you point at, and the
   * whole row is one press away where a menu is two. `aria-pressed` is what
   * carries "this is the one it is" to a screen reader, since the ring around it
   * is not something a name can say.
   */
  private colors(): HTMLElement {
    const row = document.createElement("div");
    row.setAttribute("role", "group");
    row.setAttribute("aria-label", message("markColor"));
    row.style.cssText = "display:flex;gap:0.45rem;align-items:center;margin-bottom:0.45rem;";

    for (const entry of this.offered) {
      const rgb = entry.rgb;
      const button = document.createElement("button");
      button.type = "button";
      button.setAttribute("aria-label", entry.name);
      button.title = entry.name;
      button.style.cssText =
        `width:18px;height:18px;border-radius:50%;background:${cssColor(rgb)};` +
        "border:1px solid color-mix(in srgb, CanvasText 30%, transparent);" +
        "padding:0;cursor:default;";
      button.addEventListener("click", (event) => {
        event.preventDefault();
        event.stopPropagation();
        const id = this.shown;
        if (id === null) return;
        // A colour the mark already is costs an undo step and changes nothing,
        // which is the comparison `edits.ts`'s `recolor` says lives here.
        if (button.getAttribute("aria-pressed") === "true") return;
        this.showColor(rgb);
        this.opts.onRecolor(id, rgb);
      });
      this.swatches.push(button);
      row.append(button);
    }
    return row;
  }

  /** The kind, and a close affordance for a reader who will not guess Escape. */
  private header(): HTMLElement {
    const row = document.createElement("div");
    row.style.cssText = "display:flex;gap:0.5rem;align-items:baseline;margin-bottom:0.35rem;";

    const kind = this.title;
    kind.style.cssText = "flex:1;min-width:0;cursor:move;";
    // The heading is the handle. An Escape or a pointer the browser takes away
    // puts the box back where the drag found it.
    let from = { pointer: { clientX: 0, clientY: 0 } as DragPoint, moved: this.moved };
    const drag = new PointerDrag(kind, {
      begin: (at) => {
        from = { pointer: at, moved: this.moved };
        return true;
      },
      move: (at) => {
        this.moved = {
          x: from.moved.x + at.clientX - from.pointer.clientX,
          y: from.moved.y + at.clientY - from.pointer.clientY,
        };
        this.settle();
      },
      end: (_at, committed) => {
        if (committed) return;
        this.moved = from.moved;
        this.settle();
      },
    });
    kind.addEventListener("pointerdown", (event) => {
      // Prevented so that the press selects no text and takes no focus from
      // the field being typed in.
      event.preventDefault();
      drag.start(event);
    });

    const close = document.createElement("button");
    close.type = "button";
    close.setAttribute("aria-label", TEXT().closeNote);
    close.textContent = "×";
    close.style.cssText =
      "border:0;background:none;color:inherit;opacity:0.55;font:inherit;" +
      "font-size:1.1em;line-height:1;cursor:default;padding:0 0.15rem;";
    close.addEventListener("click", (event) => {
      // Stops the popup's own handler from swallowing it, and the page's from
      // seeing a press it would treat as a click-away *and* a selection start.
      event.preventDefault();
      event.stopPropagation();
      this.opts.onClose();
    });

    row.append(kind, close);
    return row;
  }

  /** The one destructive action a mark has. */
  private actions(): HTMLElement {
    const row = document.createElement("div");
    row.style.cssText = "display:flex;justify-content:flex-end;margin-top:0.4rem;";

    const remove = this.remove;
    remove.type = "button";
    remove.style.cssText =
      "border:1px solid color-mix(in srgb, currentColor 25%, transparent);" +
      "border-radius:5px;background:none;color:inherit;font:inherit;" +
      "padding:0.2rem 0.5rem;cursor:default;";
    remove.addEventListener("click", (event) => {
      event.stopPropagation();
      const id = this.shown;
      if (id === null) return;
      this.opts.onRemove(id);
    });

    row.append(remove);
    return row;
  }
}
