import type { ArmedField } from "./fieldnames";
import type { CommentField, CommentStyle } from "./commentformat";
import { SearchRecovery } from "./searchrecovery";
import { call, physicalPageUnit } from "./ipc";
import { catalog } from "./i18n";
import { changedTextPages, type TextPage, type TextChange } from "./textedit";
import { redrawn, type FieldEdited } from "./savedfields";
/**
 * The reading surface: input, a frame loop, and a {@link Scroller} under it.
 *
 * `scroller.ts` was built to be driven by a benchmark, which supplies its own
 * scroll offset and calls `frame()` exactly as many times as it wants to
 * measure. This is the other caller --- a person with a trackpad --- and it owns
 * the three things a person needs that a benchmark does not: where the scroll
 * offset comes from, when a frame is worth running, and what to say when the
 * page on screen is not the page the document contains.
 *
 * ## The loop idles
 *
 * The benchmark runs a fixed number of frames back to back. A viewer that did
 * that would hold a core awake for as long as it was open, which on a laptop is
 * not a performance detail but the whole battery. So the loop runs only while
 * there is something to do --- the scroll is moving, or the scroller has work
 * that has not reached the screen --- and stops itself otherwise. Every input
 * path therefore has to {@link Viewer.wake}; a path that changes state without
 * waking leaves the screen stale until the next unrelated event, which looks
 * exactly like a rendering bug and is not one.
 *
 * ## What it says while it waits
 *
 * docs/PLAN.md section 9 closed the A0 vector page against "never below the
 * tier-1 placeholder" and recorded that the honest description of that pass is
 * "a blurry page that never blinks out" --- with the degraded state the UI owes
 * the user still owed. {@link ViewerStatus} is that debt: `sharp` and `any` come
 * straight out of the scroller's own coverage measurement, so what the status
 * line reports is the same number the benchmark reports, not an estimate of it.
 */

import { AccessibleText } from "./a11y";
import type { FocusClock } from "./livetext";
import {
  clipboardError,
  forgetPageSurface,
  inTextField,
  isMac,
  matches,
  namePageSurface,
  nativeCopy,
} from "./keys";
import {
  drawSignature,
  fitSignature,
  rotateSignature,
  signatureCanvas,
  validSignature,
  type SignatureImage,
} from "./signature";
import { PictureCache, pictureCanvas, rotatePixels, visible, type PicturePixels } from "./picture";
import type { TileSource } from "./tiles";
import type { GraphicRequest } from "./graphicexport";
import type { SourceRect } from "./forward";
import type { Painted } from "./comparison";
import { CommentNotes } from "./commentnotes";
import { intoCrop, outOfCrop, pageGeometry, uncropped, type CropGeometry } from "./crop";
import {
  boxQuad,
  ERASER_RADIUS,
  ICON_SIZE,
  commentGhostAt,
  commentLandsAt,
  dragsABox,
  iconQuad,
  overlayBlend,
  isMovable,
  isResizable,
  onResizeCorner,
  grown,
  RESIZE_REACH_PX,
  isPath,
  arrowHead,
  arrowWings,
  drawsALine,
  hasStrokes,
  leastCorners,
  placesCorners,
  paintOf,
  LINE_FRACTION,
  STAMP_CAP,
  STAMP_INSET,
  TEXT_INSET,
  TEXT_LEADING,
  TEXT_SIZE,
  SQUIGGLE_PERIOD,
  INK_SAMPLE,
  INK_WIDTH,
  isWash,
  markBand,
  OUTLINE_WIDTH,
  quadSwept,
  scrimBands,
  strokeSwept,
} from "./markband";
import { Picked, arrange, differs, together, type Arrangement } from "./arrange";
import { PointerDrag, type DragPoint } from "./drag";
import {
  distance,
  endTicks,
  keepOnPage,
  Measurements,
  sharedNotice,
  straighten,
  type KnownLength,
  type MeasurePoint,
} from "./measure";

/** View state to restore after a tab switch. The history uses slots in this page order. */
export interface RetainedInteraction {
  pages: PageMap;
  history: History;
  drawing: { page: PageId; kind: MarkKind; strokes: Point[][] } | null;
}

/**
 * A point on a page, in that page's laid-out space, in points.
 *
 * Deliberately not {@link ScreenPoint}, which is in client coordinates: the two
 * are the same shape with different field names for exactly that reason, since
 * a value that means one and is used as the other is a rectangle in the wrong
 * place rather than a type error.
 */
export interface Point {
  x: number;
  y: number;
}

/**
 * A point on screen, as every event that carries one reports it.
 *
 * Structural rather than `PointerEvent`, so a `contextmenu` MouseEvent and a
 * synthetic point from the check harness are the same thing to the hit tests.
 * Nothing that takes one reads any other field.
 */
export interface ScreenPoint {
  clientX: number;
  clientY: number;
}
import { canRecolorMark, MarkPopup } from "./markpopup";
import { MarkDrafts } from "./markdraft";
import { ArrangeBar, type BarCommand } from "./arrangebar";
import { colorFor, sameColor, type MarkColor } from "./markcolors";
import type { Anchor } from "./popup";
import { hitTest, viewRect, type Comment } from "./comments";
import {
  History,
  clippedLink,
  offsetLink,
  linkAt,
  linkTitle,
  onPage as linksOnPage,
  orderedLinks,
  refusalFor,
  stepAlong,
  turnedFor as linksTurnedFor,
  type Link,
  type Place,
} from "./links";
import { Lifetime } from "./lifetime";
import { DESTINATION_MARGIN_PT, type DestinationEdges, type WebTarget } from "./outline";
import {
  markWalk,
  PageMap,
  quarterTurns,
  stampWord,
  unedited,
  type MarkKind,
  type MarkView,
  type StampName,
  type PageId,
  type FilePage,
  type PageView,
  type RedactionView,
} from "./pages";
import { displayedSize, PAGE_GAP, Scroller, SINGLE, type PageSize, type Spread } from "./scroller";
import {
  matchHalves,
  PLAIN_SEARCH,
  Search,
  sameOptions,
  type Match,
  type PageMapping,
  type SearchOptions,
  type SearchScope,
  type ScopeRange,
} from "./search";
import { matchFrom, placeAfter, scopeAfter, type TextPlace } from "./findreplace";
import { Selection, incompleteMatch, type TextRedactionGroup } from "./selection";
import {
  caretAt,
  centreOfCharacter,
  lineAt,
  nearestChar,
  onText,
  runsFor,
  TextCache,
  type TextPlacement,
  // eslint-disable-next-line @typescript-eslint/no-unused-vars -- named by {@link turnQuad} in the doc comments below
  turnQuad,
  unturnQuad,
  wordAt,
  type Caret,
  type PageText,
  type Quad,
} from "./text";
import { ClickCounter } from "./clicks";
import { TextClicks, type EditTarget } from "./doubleclickedit";
import { leastSide } from "./fieldnames";
import { inkBounds, rowContent, type InkBox, type RowContent } from "./inkbounds";
import { screenScale, watchScreenScale } from "./screenscale";
import { clampZoom, fitZoom, nextStop, type FitMode, type Fitted } from "./zoom";

/** What the viewer says to the reader through `onError` and thrown errors. */
const TEXT = catalog({
  "en-US": {
    noLinks: "This document has no links.",
    noFurtherLinks: "No further links.",
    noEarlierLinks: "No earlier links.",
    nothingMarked: "You have not marked anything in this document.",
    noFurtherMarks: "No further marks.",
    noEarlierMarks: "No earlier marks.",
    pasteTooLarge: "These marks do not fit together on this page.",
    nothingToRecognise: "This page has no saved content to recognize.",
    pageChanged: "The page changed during recognition. Try again.",
    noWordsRecognised: "No words could be recognized on this page.",
    searchChanged: "The search results changed. Nothing was marked.",
    notMarked: "The entire selection could not be read. No marks were added.",
    notCopied: "Some of the selected pages' text could not be read, so nothing was copied.",
    comparisonUnknown: (page: number) =>
      `The character encoding on page ${page} could not be verified. The comparison stopped.`,
    comparisonGuessed: (page: number) =>
      `Page ${page} has text with a guessed character encoding. The comparison stopped.`,
    comparisonReadFailed: (page: number) =>
      `Could not read the text on page ${page}. The comparison stopped.`,
  },
  "en-GB": {
    nothingToRecognise: "This page has no saved content to recognise.",
    noWordsRecognised: "No words could be recognised on this page.",
  },
  "de-DE": {
    noLinks: "Dieses Dokument enthält keine Links.",
    noFurtherLinks: "Keine weiteren Links.",
    noEarlierLinks: "Keine vorherigen Links.",
    nothingMarked: "Du hast in diesem Dokument nichts markiert.",
    noFurtherMarks: "Keine weiteren Markierungen.",
    noEarlierMarks: "Keine vorherigen Markierungen.",
    pasteTooLarge: "Diese Markierungen passen nicht zusammen auf diese Seite.",
    nothingToRecognise: "Diese Seite hat keinen gespeicherten Inhalt, der erkannt werden kann.",
    pageChanged: "Die Seite hat sich während der Texterkennung geändert. Versuche es erneut.",
    noWordsRecognised: "Auf dieser Seite konnten keine Wörter erkannt werden.",
    searchChanged: "Die Suchergebnisse haben sich geändert. Nichts wurde markiert.",
    notMarked:
      "Die Auswahl konnte nicht vollständig gelesen werden. Es wurden keine Markierungen hinzugefügt.",
    notCopied:
      "Der Text einiger ausgewählter Seiten konnte nicht gelesen werden, daher wurde nichts kopiert.",
    comparisonUnknown: (page: number) =>
      `Die Zeichenkodierung auf Seite ${page} konnte nicht geprüft werden. Der Vergleich wurde abgebrochen.`,
    comparisonGuessed: (page: number) =>
      `Auf Seite ${page} ist die Zeichenkodierung unsicher. Der Vergleich wurde abgebrochen.`,
    comparisonReadFailed: (page: number) =>
      `Der Text auf Seite ${page} konnte nicht gelesen werden. Der Vergleich wurde abgebrochen.`,
  },
  "tr-TR": {
    noLinks: "Bu belgede bağlantı yok.",
    noFurtherLinks: "İleride başka bağlantı yok.",
    noEarlierLinks: "Geride başka bağlantı yok.",
    nothingMarked: "Bu belgede hiçbir şey işaretlemediniz.",
    noFurtherMarks: "İleride başka işaret yok.",
    noEarlierMarks: "Geride başka işaret yok.",
    pasteTooLarge: "Bu işaretler bu sayfaya birlikte sığmıyor.",
    nothingToRecognise: "Bu sayfada tanınacak kayıtlı içerik yok.",
    pageChanged: "Tanıma sırasında sayfa değişti. Yeniden deneyin.",
    noWordsRecognised: "Bu sayfada sözcük tanınamadı.",
    searchChanged: "Arama sonuçları değişti. Hiçbir şey işaretlenmedi.",
    notMarked: "Seçimin tamamı okunamadı. İşaret eklenmedi.",
    notCopied: "Seçili sayfaların bazı metinleri okunamadı, bu yüzden hiçbir şey kopyalanmadı.",
    comparisonUnknown: (page) =>
      `${page}. sayfadaki karakter kodlaması doğrulanamadı. Karşılaştırma durdu.`,
    comparisonGuessed: (page) =>
      `${page}. sayfada kodlaması tahmin edilen metin var. Karşılaştırma durdu.`,
    comparisonReadFailed: (page) => `${page}. sayfanın metni okunamadı. Karşılaştırma durdu.`,
  },
  "de-DE-formal": {
    nothingMarked: "Sie haben in diesem Dokument nichts markiert.",
    pageChanged: "Die Seite hat sich während der Texterkennung geändert. Versuchen Sie es erneut.",
  },
});

/** What a drag extends the selection by. */
export type SelectUnit = "char" | "word" | "line";

/** What the search box should be showing. */
export interface SearchStatus {
  /** The query being scanned for, or "". */
  query: string;
  /**
   * How a scan matches. What the toggles show.
   *
   * There is deliberately no second field for "how the results below were
   * matched": a rescan clears the matches in the same synchronous step that it
   * takes the new options, so the two could never be observed to disagree and a
   * check on them would be one that holds by construction.
   */
  options: SearchOptions;
  /** Matches found so far. */
  total: number;
  /** One-based position of the current match, or 0 when there is none. */
  index: number;
  /** Pages scanned so far, out of {@link toScan}. */
  scanned: number;
  /**
   * Pages this scan will look at: the document, or the selection it is scoped
   * to. What "finished" is measured against.
   */
  toScan: number;
  /** Whether the scan is confined to a selection the reader made. */
  scoped: boolean;
  /** Whether a scan is still running. */
  running: boolean;
  /**
   * Pages whose search failed and were skipped. Counted in {@link scanned}
   * all the same, so this is what tells a page never read from a page read
   * and found empty.
   */
  unread: number;
  /**
   * Whether every page scanned so far had no extractable text.
   *
   * "No matches" and "nothing to match against" are different answers and are
   * reported as different: a scan of a scanned document never tested the query.
   */
  textless: boolean;
  /**
   * How many pages store text that no search can read.
   *
   * A third state between "this page has text" and "this page has none": the
   * page draws characters, and its fonts declare no mapping saying what they
   * mean, so what is extracted is PDFium's guess. `textless` cannot see it ---
   * the page is not textless --- and without this "No matches." is a lie about
   * a page nobody could have searched. See `encoding.rs`.
   */
  unsearchablePages: number;
  /**
   * Whether the backend has answered the question `unsearchablePages` reports.
   *
   * Zero means "no page is unreadable" and "nobody has asked yet", and no
   * consumer that draws a line for a reader needs to tell those apart --- both
   * say nothing. The check harness does: without it, the assertion that an
   * ordinary document reports no unreadable page is satisfied by a backend that
   * never answers at all.
   */
  mappingKnown: boolean;
  /**
   * Why the query could not be run at all, or "".
   *
   * Only a pattern can fail to be a query. Distinct from `total === 0` because
   * they are different statements: one says the document does not contain the
   * query, the other says the query was never asked.
   */
  problem: string;
}

/** What the surface is currently showing, for a status line to render. */
export interface ViewerStatus {
  /** One-based, as a reader counts. */
  page: number;
  pageCount: number;
  /** CSS pixels per PDF point. */
  zoom: number;
  /**
   * What the zoom is following, if anything.
   *
   * Beside the zoom rather than instead of it: the number is what a reader
   * wants to know, and the mode is why it changed by itself when they last
   * resized the window.
   */
  fit: FitMode;
  /** Quarter-turns clockwise the view is rotated by, 0 to 3. */
  turns: number;
  /** Whether the page's lightness is inverted, for reading in the dark. */
  invert: boolean;
  /** How pages sit beside each other. */
  spread: Spread;
  /** Fraction of the visible page area backed by a sharp tile. */
  sharp: number;
  /** Fraction backed by anything at all, tier-1 placeholder included. */
  any: number;
  /** Requests outstanding, so "still working" can be distinguished from "done". */
  pending: number;
  /** Render failures awaiting a successful retry or a reopened source. */
  failed: number;
  /** Characters currently selected, so a status line can say so. */
  selected: number;
  /**
   * Strokes in the drawing being made, or `null` when none is.
   *
   * **A mode has to be visible, and this is the whole of how.** Every other tool
   * in this viewer is one-shot: it arms, the next gesture spends it, and there
   * is nothing to be stuck in. Ink is not, because a drawing is several strokes
   * --- so a reader can be in a state where the next press draws rather than
   * selects, with no other sign of it. The box's own note argues that a mode a
   * reader can enter and then not recognise is worse than one they ask for, and
   * this field is what pays that argument off: the window reads it and says what
   * is being made and which two keys end it.
   *
   * Zero is reachable and is not the same as `null`: the tool is armed and
   * nothing has been drawn yet.
   */
  drawing: number | null;
  /**
   * Corners placed in the polygon or the connected lines being drawn, or
   * `null` when neither is armed. Their own field rather than
   * {@link drawing}'s, whose words are strokes; zero is armed with no corner.
   */
  corners: number | null;
  /**
   * What this sweep of the eraser has taken, or `null` when it is not armed.
   *
   * {@link drawing}'s twin and for its reason: the eraser is the second tool
   * here that stays armed between gestures, so a reader can be in a state where
   * the next press rubs out rather than selects. Both counts at zero means
   * armed and nothing swept, which is not the same as `null`.
   *
   * `strokes` counts *across* the drawings a sweep crossed, because what the
   * reader is watching is strokes disappearing and they do not care which
   * drawing each one belonged to. `marks` counts every other kind, which has no
   * parts and so goes whole.
   *
   * **One field holding two numbers rather than two nullable fields**, so that
   * "armed" is stated once. Two fields would have to be `null` together, and a
   * pair that must agree is a pair that can disagree.
   */
  erasing: { strokes: number; marks: number } | null;
  /**
   * The one-shot tool waiting for a gesture, or `null` when none is.
   *
   * **The two above are modes a reader can be stuck in; this is one they can be
   * *lost* in**, which is a different complaint and needs its own answer. A
   * one-shot tool spends itself on the next gesture, so there is nothing to
   * escape from --- but between arming it from the palette and making that
   * gesture there is a crosshair and no words, and a reader who armed it and
   * then looked away has nothing telling them what their next press will do.
   * Naming it costs a line of chrome that comes and goes exactly as the two
   * above already do.
   *
   * `ink` never appears here. It arms like the rest and then reports through
   * {@link ViewerStatus.drawing} the moment it is armed, and two lines saying
   * the same thing in different words is worse than one.
   *
   * **`"crop"` is not a `MarkKind` and appears here anyway**, because the
   * complaint above is about being *lost*, not about making a mark: a reader who
   * armed the crop from the palette and then looked away has the same crosshair
   * and the same absence of words. Widening this field rather than adding a
   * second boolean keeps that one line of chrome one line --- two elements coming
   * and going beside each other is the toolbar-rearrangement trap, and only one
   * of the two can ever be set.
   *
   * **`"redact"` joins it on the same argument**, and it is the member whose
   * absence would cost most: a reader who armed the redaction tool and looked
   * away sees the identical crosshair a crop gives, and the two gestures are the
   * same drag with opposite meanings. The line of chrome is where they are told
   * which one their next press is.
   */
  armed: MarkKind | "crop" | "redact" | "place" | "region" | "measure" | null;
  /**
   * How many measurements are on the document. Here so that the window asks again
   * whether *Set scale* can be pressed when a line is drawn with the tool still armed.
   */
  measures: number;
  /**
   * How many pages have a measuring scale. Here for the reason above: setting one
   * draws no line, and *Use this page's scale on all pages* waits for it.
   */
  scaledPages: number;
  /** State of the find-in-document scan. */
  search: SearchStatus;
}

/**
 * What a completed drag produced, in the file's display space.
 *
 * **Both fields always, one of them empty**, rather than a union of two shapes.
 * That is deliberate and it is not laziness: this is exactly `NewMark` on the
 * wire, so the callback hands its caller the command's own arguments and there
 * is nothing to translate --- and the rule that decides which is empty lives in
 * one place, `Doc::annotate`, which refuses a mark whose kind and shape
 * disagree. A union here would put a second copy of that rule in TypeScript,
 * where it could only be checked against itself.
 */
export interface Drawn {
  field?: ArmedField;
  image?: SignatureImage;
  /** A picture's pixels, for `"picture"` alone, held the way the page's own space has them. */
  picture?: PicturePixels;
  /** Four numbers per rectangle. Empty for ink, whose rectangle is derived. */
  quads: number[];
  /** `x y x y ...` per stroke. Empty for every kind but ink. */
  strokes: number[][];
  /**
   * How thick the ink is, in points --- the nib armed when the drag ended.
   *
   * **On the shape rather than a fifth argument to {@link ViewerOptions.onDrawn}**,
   * and the reason is that it is not a fifth thing: it is part of what the
   * gesture produced, exactly as the strokes are. A caller that took it from
   * anywhere else would be reading a second copy of the setting the preview drew
   * from, which is precisely the disagreement `Viewer.setNib` exists to prevent
   * --- the preview at one weight and the saved mark at another, with nothing on
   * screen saying which is right until the file is reopened.
   *
   * Sent for every kind and read for one. `save.rs` writes a `w` for all of
   * them and only the path arm reads this, which is a decision stated there:
   * a box's border is fixed because a frame competing with its contents is a
   * worse frame.
   */
  width: number;
}

export interface ViewerOptions {
  doc: number;
  pageCount: number;
  /**
   * The number printed on the page in a zero-based slot where it is not the
   * position, for what a screen reader is told of each page (`a11y.ts`).
   */
  printedOf?: (slot: number) => string | null | undefined;
  /** The window, for when the page announcement is heard (`livetext.ts`). */
  focusClock?: FocusClock;
  /** Views of one document share its undo gesture counter. */
  nextGesture?: () => number;
  /**
   * Geometry of the pages the open reported, index-aligned from page 1.
   *
   * Usually just page 1: the open is lazy by default because collecting the
   * whole table costs 86 ms on a long document. The rest is learned as the
   * reader arrives at it --- see {@link Viewer.learnGeometry} --- and estimated
   * meanwhile by `scroller.ts`.
   */
  pages: [PageSize, ...PageSize[]];
  /** Tile edge in device pixels. Section 4 measured 1024--2048 as the range. */
  tilePx?: number;
  onStatus?: (status: ViewerStatus) => void;
  onPageGeometryChanged?: (slot: number) => void;
  /**
   * Called every frame with the top of the viewport.
   *
   * Separate from `onStatus`, which deliberately fires only when something a
   * reader would notice changed and therefore not while scrolling *within* a
   * page --- which is exactly the movement an outline highlight has to follow.
   */
  onPosition?: (page: number, top: number, destinationGeometry: number) => void;
  /**
   * Called when something the reader asked for could not be done.
   *
   * Not for a tile that failed --- that is `ViewerStatus.failed` and the status
   * line already says so. This is for a command someone typed and is standing
   * there waiting for, where silence reads as a broken application: a copy that
   * could not include every page it spans, or a clipboard that refused the
   * write. Both used to resolve to nothing and say nothing.
   */
  onError?: (message: string) => void;
  /**
   * Called when a reader activates a web link on a page.
   *
   * The viewer resolves *which* link and stops there: whether it opens is a
   * question for a confirmation this layer does not own, and the address is not
   * here to be opened with anyway --- a {@link WebTarget} carries a token and
   * two display strings, never a URL. So this is a report of an intent, and
   * `App.svelte` is what turns it into a dialog and an `open_web_link`.
   *
   * Optional, and therefore covered by `scripts/check_viewer_wiring.py`, which
   * is the gate that exists because a callback nothing supplies is a feature
   * that ships inert with three layers of tests green.
   */
  onWebLink?: (target: WebTarget) => void;
  /**
   * Called once if the document's file is truncated on disk while it is open.
   *
   * Deliberately not folded into {@link onError}, whose contract above is "a
   * command someone typed and is standing there waiting for". This is the
   * opposite: nobody asked for it, it arrives while they are reading, and the
   * cause is outside the application entirely. Keeping them apart is what lets
   * that doc comment stay true --- and lets a caller present them differently if
   * it ever wants to, without having to guess which kind a message is.
   */
  onGone?: (message: string) => void;
  /**
   * Called when the comment shown on the page changes, or `null` when it closes.
   *
   * The sidebar's selection follows it, so clicking a note on the page
   * highlights its row and the two never disagree about which comment is being
   * read. Optional, because the check harness builds a viewer with no sidebar.
   */
  onComment?: (id: number | null) => void;
  /**
   * Called when the note on one of the reader's own marks opens, or closes.
   *
   * {@link onComment}'s twin, and the marks panel's selection follows it for the
   * same reason --- pressing a mark on the page highlights its row, and neither
   * side keeps its own idea of which mark is being read.
   *
   * Fired by `markpopup.ts` rather than from here, because the box is closed in
   * four places for five reasons and one of them is a mark disappearing out from
   * under it. Only ever on a change: reopening the box on the mark it is already
   * on says nothing. A viewer being destroyed reports the close too, which is
   * what a caller wants --- the panel is going with it either way.
   */
  onMark?: (id: number | null) => void;
  /**
   * Called when the reader typed a note on one of their own marks.
   *
   * The whole note, and only when it changed --- see `markpopup.ts`. Optional
   * for the reason `onComment` is: a viewer with no model behind it can still be
   * driven, and a mark it cannot save a note for is better than one it refuses
   * to open.
   *
   * **What it returns is when the page may draw the model's words again.** The
   * box has closed and the model has not answered yet, so the page keeps
   * drawing what was typed until this settles: return the promise of the edit,
   * settled after its marks reached {@link Viewer.setMarks}. Returning nothing
   * lets the old words be drawn for the time between. See `markdraft.ts`.
   */
  onMarkNote?: (mark: number, note: string, styles?: CommentStyle[]) => unknown;
  /**
   * Called for the lines a text box would draw words in that are still being
   * typed, for a box running from `left` to `right`.
   *
   * The page shows a text box's words as they are typed and may not break
   * lines itself (`MarkView.lines`), so it asks. A rejection is not an error
   * to show anybody: the page keeps what it last drew. Optional for
   * {@link onMarkNote}'s reason; without it a text box shows its words when
   * its box closes, as it did before.
   */
  onMarkDraft?: (note: string, left: number, right: number) => Promise<string[]>;
  /**
   * Called when the reader rewrote a comment that came out of the file.
   *
   * {@link onMarkNote}'s counterpart for somebody else's annotation, and the
   * argument is the whole {@link Comment} rather than an id: the model addresses
   * one by the **object** the file gave it, and the page it needs is this
   * viewer's slot, which only the caller can translate back into a page
   * identity. Two bare numbers here would be a slot and an object number side by
   * side, which is the mistake this repository has already paid for once.
   *
   * Only ever with a body that changed, and only for a comment that has an
   * object. Optional for {@link onMarkNote}'s reason --- a viewer with no model
   * behind it still shows comments, and the Edit button simply does not appear
   * to save anything.
   */
  onCommentEdit?: (comment: Comment, body: string, styles?: CommentStyle[]) => unknown;
  /**
   * Called when the reader typed a reply to a comment and the editor closed.
   *
   * The whole comment for {@link onCommentEdit}'s reason, and here the caller
   * needs a third thing from it --- the parent's rectangle, which is where the
   * reply's own icon goes. Only ever with text that is not blank.
   *
   * Optional for {@link onMarkNote}'s reason: a viewer with no model behind it
   * still shows comments, and the Reply button simply does not save anything.
   */
  onCommentReply?: (comment: Comment, body: string, styles?: CommentStyle[]) => unknown;
  /**
   * The reader deleted a comment the file came with.
   *
   * The whole comment for {@link onCommentEdit}'s reason. Optional for
   * {@link onDrawn}'s: a viewer with no model behind it still has to show
   * comments, and one that could not be given this would have to be given a
   * no-op.
   */
  onCommentDelete?: (comment: Comment) => void;
  /** Called when the reader asked to take one of their own marks off the page. */
  onMarkRemove?: (mark: number, sweep: number) => void;
  /**
   * Called when the reader picked a colour for one of their own marks.
   *
   * Only ever with a colour the mark is not already --- the swatch row does that
   * comparison, next to the button that was pressed. Optional for
   * {@link onMarkNote}'s reason: a viewer with no model behind it still draws
   * the row and still shows which swatch is on.
   */
  onMarkRecolor?: (mark: number, color: MarkColor) => void;
  /**
   * Called when the reader finished drawing a mark, with the page it is on.
   *
   * `page` is the page's **id**, not its slot, and {@link Drawn} is in the
   * file's display space --- the same pair a `mark` command takes, because that is what
   * the caller does with it. Doing the translation here rather than at the
   * caller is the point: the slot, the crop and the two rotations are all the
   * viewer's, and a caller that had to undo them would be a second copy of
   * {@link fileRectOn}.
   *
   * Optional, so a viewer with no model behind it can still be driven. A drag
   * then draws its preview and commits nothing, which is what the harness does.
   */
  onDrawn?: (kind: MarkKind, page: PageId, drawn: Drawn, stamp: StampName | null) => void;
  /**
   * A measurement was drawn: what it reads, and whether its page has a scale yet.
   * The canvas is not read aloud, so the window says the length as well.
   */
  onMeasured?: (label: string, scaled: boolean) => void;
  /**
   * The scale of the page in view was given to the other pages, or there was none
   * to give. The words, which `measure.ts` owns.
   */
  onScaleShared?: (notice: string) => void;
  /**
   * The reader dragged one of their own marks somewhere else on its page.
   *
   * An offset in the page's **display** space, which is the space the model
   * holds a mark's quads in --- not the view's, and not client pixels. The
   * viewer is the only thing that can convert between them, because it is the
   * only thing that knows the zoom, the crop and both rotations, and a consumer
   * doing it would be a second copy of that conversion.
   *
   * Already clamped so that the mark stays on its page. `docmodel` cannot do it
   * --- the page's size in points is the renderer's answer, not the model's ---
   * so it happens here, in the same place and for the same reason `iconQuad` and
   * `boxQuad` clamp the geometry they build.
   *
   * Optional for {@link onDrawn}'s reason: a viewer with no model behind it
   * still has to be draggable, which is what lets the window check drive the
   * gesture and read the preview without committing anything.
   */
  onMarkMoved?: (id: number, dx: number, dy: number) => void;
  /** Resize a visual signature in original page display points. */
  onSignatureResize?: (id: number, width: number) => void;
  /** A picture's pixels, which its view leaves out; the size is in the view. */
  onPicturePixels?: (id: number) => Promise<Uint8Array<ArrayBuffer>>;
  /**
   * A box, an ellipse, a text box or a form field dragged by its lower right
   * corner to a new rectangle, `[left, top, right, bottom]` in the file's
   * display space. Optional for {@link onDrawn}'s reason.
   */
  onMarkResized?: (id: number, rect: [number, number, number, number]) => void;
  /**
   * Several placed rectangles given new rectangles at once, by an arrangement
   * of the picked marks: each `rect` is `[left, top, right, bottom]` in the
   * file's display space. `sweep` names the gesture, as {@link onErased}'s
   * does, so one undo puts them all back.
   */
  onMarksArranged?: (
    moves: { mark: number; rect: [number, number, number, number] }[],
    sweep: number,
  ) => void;
  /** How many marks are picked for arranging changed. */
  onPicked?: (count: number, more: boolean) => void;
  /**
   * The command with this id, as it is now: its title, whether it can run,
   * what is missing when it cannot, and how to run it.
   *
   * Asked by the bar that appears beside several picked marks, for each of its
   * buttons on every frame it is shown and again when one is pressed, so the
   * bar holds no rule of its own. The viewer has no commands; the application
   * answers out of its registry. Without an answer there is no bar.
   */
  onArrangeCommand?: (id: string) => BarCommand | undefined;

  /**
   * One sweep of the eraser: which drawing, and which of its strokes went.
   *
   * `remove` is *positions* into the strokes the viewer was last given, not
   * points --- the backend owns what a drawing is made of and this says only
   * which parts of it to drop. One call per mark the sweep crossed, which is
   * almost always one.
   *
   * `sweep` names the gesture, and every call this release makes --- here and
   * through {@link onUnmarked} --- carries the same number. It is what puts a
   * sweep across five drawings back in one press of undo rather than five.
   */
  onErased?: (mark: number, remove: number[], sweep: number) => void;
  /**
   * One mark the same sweep took whole: a highlight, a box, a note, a stamp.
   *
   * Separate from {@link onErased} because it is a different command --- that
   * one drops parts of a drawing and this one takes a mark off its page --- and
   * because a caller given `(mark, [])` would have to know that an empty list
   * means "all of it". One call per mark, as above.
   *
   * Every kind but `ink` arrives here, since nothing else is made of parts. A
   * drawing the reader rubbed every stroke out of still comes through
   * {@link onErased}: what happens to an empty drawing is the backend's
   * decision, and `edits.rs` makes it.
   *
   * `sweep` is {@link onErased}'s, and the same number for both: one release of
   * the pointer is one gesture however many marks and drawings it touched.
   */
  onUnmarked?: (mark: number, sweep: number) => void;
  /**
   * Called after a jump that Back can undo, so a caller can re-enable a button.
   *
   * Separate from `onPosition`, which fires every frame: this fires only when
   * the *history* changed, which is what a Back and Forward affordance reads.
   */
  onNavigate?: () => void;
  /**
   * The reader dragged out the part of a page they want to keep.
   *
   * `page` is the page's **id** and `rect` is in the file's display space,
   * exactly as {@link onDrawn}'s pair is and for the same reason: the slot, the
   * crop and the two rotations are the viewer's, and a caller undoing them would
   * be a second copy of `fileRectOn`.
   *
   * **It is not a crop box**, and the difference is the whole of why this stops
   * here. A crop box is in the page's own unrotated space, which is one further
   * turn away and needs the page's `/Rotate` --- something this side is never
   * told. The caller asks the backend for that turn. Handing back a display
   * rectangle keeps this callback the same shape as every other gesture's.
   *
   * Optional for {@link onDrawn}'s reason: the window harness drives the drag
   * and reads the preview without a model behind it.
   */
  onCropped?: (page: PageId, rect: [number, number, number, number]) => void;
  /**
   * The reader dragged out a region to be removed from a page.
   *
   * `rect` is `left, top, right, bottom` in the page's **display** space ---
   * the same rectangle {@link onCropped} is handed, from the same drag and the
   * same clamp. Unlike a crop it needs no further turn: the model holds a
   * pending redaction in display space, so this is the number that is stored.
   *
   * **Marking is not removing.** This puts a row in the review list and an
   * outline on the page; `docs/PLAN.md` §6 keeps the destructive step behind a
   * separate command on purpose.
   *
   * Optional for {@link onDrawn}'s reason: the window harness drives the drag
   * and reads the preview without a model behind it.
   */
  onRedacted?: (page: PageId, rect: [number, number, number, number]) => void;
  /**
   * The reader selected text with the redaction tool armed.
   *
   * The selection is still the viewer's when this is called, so the caller
   * reads it with {@link Viewer.selectionQuadsByPage}, marks it, and clears
   * it. Marking is not removing, as for {@link onRedacted}.
   */
  onRedactSelection?: () => void;
  /**
   * A plain click on the page, away from text, links and notes, with no tool
   * armed: where it landed, in the page's laid-out points, and the tile that
   * page is drawn from. The caller asks the worker what graphic is under it
   * and answers with {@link Viewer.showGraphic} (`graphicexport.ts`).
   */
  onPageClick?: (click: PageClick) => void;
  onDoubleClickText?: (target: EditTarget) => void;
  /** The copy chord with a graphic selected and no text: *Copy a graphic*. */
  onCopyGraphic?: () => void;
}

/**
 * Whether a released press is a click that asks for the graphic under it: no
 * tool armed, a single press, not on text, nothing selected, and the pointer
 * still within {@link CLICK_SLOP} of where it went down.
 */
export function isGraphicClick(
  press: { x: number; y: number; text: boolean },
  release: { clientX: number; clientY: number },
  tool: string,
  unit: string,
  selected: boolean,
): boolean {
  return (
    tool === "none" &&
    unit === "char" &&
    !press.text &&
    !selected &&
    Math.hypot(release.clientX - press.x, release.clientY - press.y) < CLICK_SLOP
  );
}

/** A plain click on a page, as {@link ViewerOptions.onPageClick} gets it. */
export interface PageClick {
  slot: number;
  pageNumber: number;
  source: TileSource;
  /** Laid-out points from the page's top left. */
  x: number;
  y: number;
  screenScale: number;
}

/** What names a selected graphic to the worker, held by the viewer that outlines it. */
export interface SelectedGraphic {
  doc: number;
  request: GraphicRequest;
  pageNumber: number;
}

/** A graphic's rectangle, laid-out points from the page's top left. */
export interface GraphicBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * How far, in CSS pixels, the pointer may move between press and release for
 * the press to count as a click on a graphic rather than a drag.
 */
const CLICK_SLOP = 4;

/**
 * Width of the scrollbar gutter, in CSS pixels.
 *
 * Exported for `viewercheck.ts`, which needs the width a page is actually
 * fitted into rather than the element's own. The difference is what made a
 * check on fit-page unable to fail: at the element's full width, a page that
 * had *not* been refitted after a rotation still appeared to fit, because the
 * 12 px it overflowed by was the gutter it was hiding under.
 */
export const SCROLLBAR_WIDTH = 12;

/** Shortest the scrollbar thumb may get on a long document. */
const MIN_THUMB = 24;

/** CSS pixels a line-mode wheel notch scrolls. */
const LINE_HEIGHT = 40;

/** CSS pixels an arrow key scrolls. */
const ARROW_STEP = 60;

/**
 * How near, in CSS pixels, a click on the last corner of a polygon or a
 * polyline must be to finish it, and how far a line must be dragged to be one.
 */
const CORNER_REACH_PX = 4;
/** How far a wheel pushes past a row's end before the next row comes, under one row at a time. */
const ROW_CHANGE_PX = 120;
/** Shortest time between two row changes made by pushing past a row's end, in milliseconds. */
const ROW_CHANGE_MS = 300;
/** A pause between pixel-wheel events starts a new page-turn gesture. */
const WHEEL_GESTURE_GAP_MS = 100;
/**
 * A letter pressed with no modifier, by character or by position: with Caps
 * Lock on `j` arrives as `J` with no Shift, and on a Cyrillic layout as `о`.
 */
function bareLetter(event: KeyboardEvent, letter: string): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return false;
  return event.key === letter || event.code === `Key${letter.toUpperCase()}`;
}
/** Which way each arrow key moves picked rectangles, as `[across, down]`. */
const NUDGES = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
} as const;
/** How soon a second press on a rectangle must follow the first to open its box, in milliseconds. */
const DOUBLE_PRESS_MS = 450;
/** How far an arrow key with Shift moves them, in points. */
const NUDGE_FAR = 10;
/** How far down and to the right of a mark its copy is placed, in points. */
const COPY_STEP = 12;

/** Fraction of a screen that Page Up/Down moves, leaving context behind. */
const PAGE_OVERLAP = 0.9;

/**
 * Milliseconds a pinch or a window drag must be still before tiles are asked
 * for.
 *
 * Long enough that a gesture arriving at display cadence never reaches the
 * renderer mid-way --- 100 ms is six frames at 60 Hz --- and short enough that
 * a reader who has stopped does not notice waiting for the page to sharpen. Not
 * measured against a preference; it is the usual figure for a settle and the
 * cost of being wrong either way is a fraction of a second.
 */
const ZOOM_SETTLE_MS = 100;

/**
 * Pages a copy asks for at once.
 *
 * Small enough that a tile the reader is waiting for never queues behind more
 * than a handful of extractions, large enough that a copy of a long selection
 * is not one round trip per page. See `Viewer.readSelection`.
 */
const COPY_CHUNK = 16;

/**
 * How opaque a mark's ink is on the overlay, by whether it is a wash or a line.
 *
 * **Two renderers draw these marks and they must agree.** This is the overlay's,
 * painted over a tile; the other is the appearance stream `save.rs` writes,
 * drawn by PDFium once the file has been saved and reopened. `annot-probe`
 * (`--mode ink` for the wash, `--mode rule` for a line) is what says the saved
 * file's ink lands where this one did. `docs/PLAN.md` §10 question 8 is this
 * decision.
 *
 * **The alphas differ from the file's and the colours no longer do.** This was
 * `const MARK_FILL = "rgba(255, 230, 51, 0.85)"` --- the highlight's colour
 * written out a second time, with a comment saying it was `edits.ts`'s
 * `1, 0.9, 0.2`. The overlay now reads {@link MarkView.color}, which is the
 * value that actually went to the model and into the file, so there is one
 * statement of it rather than two that agree today. Measured before the change
 * rather than assumed: `Math.round(0.9 * 255)` is 230, so a highlight is drawn
 * in exactly the pixels the literal named, and a line comes out at
 * `217, 38, 38`, which is the red `annot_probe` measures for a rule.
 *
 * The *alpha* stays ours, because it is a fact about painting over a tile rather
 * than about the mark: the file's wash is 40% and needs to be stronger here. A
 * line is opaque in both, for the reason `is_wash` gives --- a translucent line
 * reads as a smudge.
 */
const WASH_ALPHA = 0.85;
const LINE_ALPHA = 1;

/**
 * Lays down the zigzag of a squiggle, fitted to a band.
 *
 * Traces without painting, for {@link traceEllipse}'s reason: both callers set
 * their own stroke, and the committed mark's colour is not the preview's.
 *
 * **Straight segments, matching `save.rs`.** A curve would look the same at this
 * size and would be a second approximation to keep in step across two languages;
 * `lineTo` and `l` say the same thing exactly. The trough sits half a stroke
 * above the band's foot and the peak half a stroke below its top, so the wave
 * stays inside the band the hit test and the popup anchor use.
 *
 * The last segment is clipped to the band's right edge and interpolated rather
 * than snapped to a peak --- a wave that climbed to full height in a tenth of a
 * period ends on a near-vertical tick, which reads as a stray mark.
 */
function traceSquiggle(
  ctx: CanvasRenderingContext2D,
  left: number,
  top: number,
  width: number,
  height: number,
  thickness: number,
): void {
  const low = top + height - thickness / 2;
  const high = top + thickness / 2;
  const half = (height * SQUIGGLE_PERIOD) / 2;
  ctx.beginPath();
  if (half <= 0 || low <= high) return;
  ctx.moveTo(left, low);
  let x = left;
  let up = true;
  while (x < left + width) {
    const next = Math.min(x + half, left + width);
    const reached = (next - x) / half;
    const from = up ? low : high;
    const to = up ? high : low;
    ctx.lineTo(next, from + (to - from) * reached);
    x = next;
    up = !up;
  }
}

/**
 * Lays down the path of the ellipse inscribed in a rectangle.
 *
 * **Traces, does not paint.** Both callers set their own stroke first --- the
 * committed mark in the reader's colour, the drag preview dashed in
 * `PREVIEW_STROKE` --- and a helper that stroked for them would need a colour
 * argument and a dash argument to say the same two things twice.
 *
 * `ctx.ellipse` rather than the four Bézier arcs `save.rs` writes, and the two
 * agree: `KAPPA` is the approximation a content stream needs because PDF has no
 * ellipse operator, and a canvas has one. Using it here keeps the overlay exact
 * and leaves the approximation in the one place that cannot avoid it.
 *
 * No inset, for the box's reason: the stroke straddles the path and half of it
 * falls outside the rectangle, which is correct on a canvas with no clip and
 * wrong in an appearance stream, whose `/BBox` would cut it away.
 */
function traceEllipse(
  ctx: CanvasRenderingContext2D,
  left: number,
  top: number,
  width: number,
  height: number,
): void {
  ctx.beginPath();
  // Radii must not be negative: the caller normalises its corners, and
  // `Math.abs` is the cheaper half of saying so at the boundary that would
  // throw rather than trusting every future caller to have done it.
  ctx.ellipse(
    left + width / 2,
    top + height / 2,
    Math.abs(width) / 2,
    Math.abs(height) / 2,
    0,
    0,
    Math.PI * 2,
  );
}

/**
 * Draws a comment's icon in the box a mark gives it.
 *
 * **Ours only until the file is saved.** Every reader synthesises its own icon
 * for a `/Text` annotation --- which is why `save.rs` writes no appearance
 * stream for one --- so this is what a reader sees while they are working, and
 * Acrobat's or Preview's bubble is what they see afterwards. The two will not
 * be the same picture. They are in the same place and the same size, which is
 * what `ICON_SIZE` is for, and that is the property worth having: a comment
 * must not move when the file is saved.
 *
 * A rounded box with a tail, outlined in a darker shade of its own fill so it
 * stays visible on yellow paper and on a dark inverted page alike. Drawn with
 * the canvas's own primitives rather than an image, because an icon that needs
 * a resource is an icon that can fail to load.
 */
function drawBubble(
  ctx: CanvasRenderingContext2D,
  left: number,
  top: number,
  width: number,
  height: number,
  stroke = BUBBLE_EDGE,
): void {
  // The tail hangs below the box, so the body takes the upper three quarters
  // and the point sits on the bottom edge of the rectangle the mark owns. That
  // keeps everything drawn inside the quad, which is the same discipline
  // `markBand` follows for a line and for the same reason: the saved `/Rect` is
  // what other readers clip their own icon to.
  const body = height * 0.78;
  const radius = Math.min(width, body) * 0.28;
  const fill = ctx.fillStyle;

  ctx.beginPath();
  ctx.roundRect(left, top, width, body, radius);
  ctx.moveTo(left + width * 0.28, top + body);
  ctx.lineTo(left + width * 0.3, top + height);
  ctx.lineTo(left + width * 0.52, top + body);
  ctx.closePath();
  ctx.fill();

  // The outline, and it is not decoration: the fill is the mark's own colour,
  // which on a yellow-ish page or under a highlight is close to invisible. A
  // stroke at 55% of the fill against black gives an edge in every combination
  // without introducing a second colour to keep in step with `MARK_COLORS`.
  ctx.save();
  ctx.strokeStyle = stroke;
  ctx.lineWidth = Math.max(1, Math.min(width, height) * 0.06);
  ctx.stroke();
  ctx.restore();
  ctx.fillStyle = fill;
}

/** A mark's colour as the canvas wants it, from the value the model holds. */
function markInk(color: readonly [number, number, number], wash: boolean): string {
  const [r, g, b] = color.map((v) => Math.round(v * 255));
  return `rgba(${r}, ${g}, ${b}, ${wash ? WASH_ALPHA : LINE_ALPHA})`;
}
/** The size a placed form field's name is drawn at, in points before zoom. */
const FIELD_LABEL_PT = 9;
const SELECTION_FILL = "rgba(80, 140, 255, 0.35)";
/**
 * The dashed rectangle a drag draws before it is committed.
 *
 * The selection's blue rather than the mark's red: a preview is the
 * application's own feedback about a gesture in progress, in the colour
 * everything else about a gesture in progress uses, and drawing it in the
 * mark's colour would make a half-drawn box indistinguishable from a made one
 * at a glance.
 */
const PREVIEW_STROKE = "rgba(80, 140, 255, 0.95)";
/** The tint inside a selected graphic's outline. */
const GRAPHIC_FILL = "rgba(80, 140, 255, 0.12)";

/** A measurement's line. Magenta, which technical drawings rarely use. */
const MEASURE_STROKE = "rgb(200, 30, 120)";
const MEASURE_LABEL_FILL = "rgb(255, 244, 170)";
const MEASURE_LABEL_INK = "rgb(0, 0, 0)";
/** In screen pixels, not points: a measurement stays readable at any zoom. */
const MEASURE_WIDTH_PX = 1.5;
const MEASURE_TICK_PX = 5;
const MEASURE_LABEL_PX = 12;
/**
 * The wash inside the comment tool's ghost bubble.
 *
 * {@link PREVIEW_STROKE}'s blue at a fifth, for {@link paintCommentGhost}'s
 * reason: a dashed outline of a 20 pt icon is a handful of marks and is hard to
 * see over a dense page, and anything more opaque hides the words the reader is
 * choosing between.
 */
const GHOST_FILL = "rgba(80, 140, 255, 0.2)";
/**
 * The wash over the part of a page a crop would throw away.
 *
 * **Grey and not the preview blue, because it means the opposite thing.** Every
 * other preview in this file marks what the reader is *making*; this marks what
 * they are about to lose, and the kept rectangle is the hole in it. A blue scrim
 * would read as "this is the selection" over exactly the region that is not.
 *
 * Dark rather than light so that it works on a white page, which is nearly all
 * of them, and at a third so the discarded content stays legible --- a reader
 * adjusting a crop is looking at what falls outside it as much as at what falls
 * in.
 */
const CROP_SCRIM = "rgba(0, 0, 0, 0.33)";
/**
 * What a pending redaction is drawn in, before it is applied.
 *
 * **Not black**, which is the one colour it must not be. A black rectangle over
 * words is what a redaction that does not work looks like --- the failure this
 * whole subsystem exists to refuse --- so a *pending* one has to read as an
 * instruction rather than as a result. Red at a third says "this is going" while
 * leaving the words underneath readable, which is what step 2 is for: a reader
 * checking a region cannot check one they cannot see through.
 *
 * The applied result is not drawn by this file at all. It is whatever the page
 * becomes once the content is gone, rendered by PDFium like any other page.
 */
const REDACT_FILL = "rgba(190, 30, 45, 0.30)";
/** The edge of a pending redaction. The same red, opaque, so the region has a
 * definite boundary a reader can judge an over-selection against. */
const REDACT_EDGE = "rgba(190, 30, 45, 0.95)";
/**
 * How much heavier the picked region's edge is drawn.
 *
 * Weight rather than a second colour, because the colour is the whole of what
 * says *this is a redaction* --- a picked region drawn in another ink would
 * read as a different kind of thing rather than as the same thing named. The
 * factor is chosen rather than measured: it has to survive `Math.max(1, ...)`
 * at low zoom, where the unpicked edge is already clamped to one device pixel
 * and any factor below about three leaves the two indistinguishable.
 */
const PICKED_EDGE_SCALE = 3;
/**
 * The outline a committed comment's bubble is drawn with.
 *
 * A parameter of {@link drawBubble} with this as its default rather than a
 * literal inside it, because the ghost the comment tool follows the pointer
 * with is the same shape in a different colour --- and a second copy of the
 * shape is how the preview and the mark come to disagree about where the tail
 * hangs. See {@link paintCommentGhost}.
 */
const BUBBLE_EDGE = "rgba(0, 0, 0, 0.55)";
/**
 * Overlay fills, all painted with `multiply` so the glyphs stay legible.
 *
 * The current match is a different hue rather than a darker shade of the same
 * one: on a page with many hits, "which of these am I on" has to survive being
 * read at a glance and next to a highlight of the other colour.
 */
const MATCH_FILL = "rgba(255, 214, 0, 0.55)";
const CURRENT_MATCH_FILL = "rgba(255, 132, 0, 0.75)";
/** The lines a LaTeX source line made, after a forward search. */
const SOURCE_FILL = "rgba(0, 140, 255, 0.35)";
/**
 * The words a comparison found changed: red on the side they were removed
 * from, green on the side they were added to, and stronger for the change the
 * reader is on. `changelist.ts` washes the same words in the same hues.
 */
const REMOVED_FILL = "rgba(230, 60, 60, 0.3)";
const CURRENT_REMOVED_FILL = "rgba(230, 60, 60, 0.6)";
const ADDED_FILL = "rgba(40, 170, 70, 0.3)";
const CURRENT_ADDED_FILL = "rgba(40, 170, 70, 0.6)";
/** Room left above the first source box when the view lands on it, in points. */
const SOURCE_MARGIN_PT = 36;

/**
 * `PointerEvent.button` for the middle button.
 *
 * Named because `1` reads as "the second button" and is not: `button` numbers
 * the *physical* button --- 0 primary, 1 middle, 2 secondary --- while
 * `buttons` is a bit field where the middle button is 4. The two are easy to
 * write for each other and a wrong one produces a gesture that never fires
 * rather than one that misfires, which is the quiet direction.
 */
const MIDDLE_BUTTON = 1;

/**
 * Captures a pointer, tolerating one that does not exist.
 *
 * `setPointerCapture` throws `NotFoundError` for an id the browser has no active
 * pointer for, which is every id a synthetic `PointerEvent` carries --- so the
 * viewer check would take out the whole drag path rather than exercising it.
 * Capture is a convenience here: it keeps a drag alive past the edge of the
 * window, and losing it costs that and nothing else.
 */
function capture(element: HTMLElement, pointerId: number): void {
  try {
    element.setPointerCapture(pointerId);
  } catch {
    // No such pointer; the drag still works, it just ends at the window edge.
  }
}

/** Releases a capture that may never have been taken. */
function release(element: HTMLElement, pointerId: number): void {
  try {
    element.releasePointerCapture(pointerId);
  } catch {
    // Never captured; nothing to release.
  }
}

/**
 * The tool a reader armed, or `{ kind: "none" }` when a press means what it
 * always did.
 *
 * **A mode, in an application whose stated principle is contextual actions
 * rather than modes** (`docs/PLAN.md` §8), so it is worth saying why there is no
 * alternative. Every existing gesture on a page reads a point and acts on what
 * is under it; drawing reads two points and acts on the paper between them, and
 * nothing in a press can distinguish "select this text" from "draw a box here"
 * without being told first.
 *
 * What the principle *does* decide is that every tool but the eraser is
 * **one-shot**: armed by a command, spent by one rectangle, and dropped by
 * Escape or by the document closing. A reader can never be stuck in one and
 * never has to find the way out, which is the failure the principle is actually
 * about. A tool that stays armed is the obvious next step and is a decision, not
 * an oversight.
 *
 * **One field rather than four, and the reason is the invariant.** The crop, the
 * redaction, the eraser and the drawing kinds are mutually exclusive --- one
 * hand, one tool --- and while each had a field of its own that rule lived in
 * four arming methods, each clearing the other three, and in a comment saying no
 * two could be set. Every gesture then had to ask which of them meant it, and
 * the state where two are live was expressible and merely never written. Here it
 * is not expressible: arming is one assignment and the invariant is the type.
 *
 * The stamp rides in the `draw` variant for the same reason. There is no stamp
 * tool without a stamp, so the two describe one arming and are spent together;
 * held beside the kind they were a second piece of state that could disagree
 * with it about which tool was armed.
 *
 * **`crop` and `redact` are two variants and not one with a destination**, even
 * though the two gestures are the same drag over the same clamp and share a
 * `PointerDrag`. What a drag *commits* is the whole difference between them ---
 * a crop hides part of a page and a redaction is a step towards destroying it
 * --- so one variant with the outcome read from somewhere else is one bug away
 * from cropping when the reader asked to redact.
 *
 * `erase` is not a `MarkKind` for the mirror of that reason: nothing it does
 * creates a mark, so it is not a kind of one. Nor is `measure`, whose lines are
 * not in the document at all.
 */
export type ArmedTool =
  | { kind: "none" }
  | {
      kind: "draw";
      mark: MarkKind;
      stamp: StampName | null;
      field?: ArmedField;
      image?: SignatureImage;
      picture?: PicturePixels;
    }
  | { kind: "erase" }
  | { kind: "crop" }
  | { kind: "redact" }
  | { kind: "place" }
  | { kind: "region" }
  | { kind: "measure" };

/**
 * Where the reader put a visible digital signature: the page's id and the
 * rectangle in the file's display space, the pair {@link ViewerOptions.onCropped}
 * is handed.
 */
export interface Placed {
  page: PageId;
  rect: [number, number, number, number];
}

/**
 * A region the reader dragged out to copy or save as a picture: what its tile
 * is rendered from, the rectangle as the page is laid out, in points, the
 * page's number for the file's name, and the pixels a point on screen.
 */
export interface Region {
  source: TileSource;
  quad: Quad;
  pageNumber: number;
  screenScale: number;
}

/**
 * Strokes the straight lines through `points`, in device pixels, for a line,
 * an arrow, a polygon or a polyline: closed for a polygon, and with an open
 * head `head` device pixels long at the last point for an arrow. What
 * `draw_segments` in `save/marks.rs` writes, for the overlay and the preview.
 */
function strokeSegments(
  ctx: CanvasRenderingContext2D,
  points: readonly { x: number; y: number }[],
  kind: MarkKind,
  head: number,
): void {
  const [first, ...rest] = points;
  if (!first) return;
  ctx.beginPath();
  ctx.moveTo(first.x, first.y);
  for (const point of rest) ctx.lineTo(point.x, point.y);
  if (kind === "polygon") ctx.closePath();
  ctx.stroke();
  const tip = points[points.length - 1];
  const from = points[points.length - 2];
  if (kind !== "arrow" || !tip || !from) return;
  const wings = arrowWings(from, tip, head);
  if (!wings) return;
  ctx.beginPath();
  ctx.moveTo(wings[0].x, wings[0].y);
  ctx.lineTo(wings[1].x, wings[1].y);
  ctx.lineTo(wings[2].x, wings[2].y);
  ctx.stroke();
}

/**
 * Nothing armed.
 *
 * A shared value rather than an object per disarm: it is immutable, every reader
 * of it only ever asks its `kind`, and one constant is one thing to grep for.
 */
const NO_TOOL: ArmedTool = { kind: "none" };

export class Viewer {
  private readonly root: HTMLElement;
  private readonly opts: ViewerOptions;
  private readonly surfaceHost: HTMLDivElement;
  private readonly overlay: HTMLCanvasElement;
  private readonly overlayCtx: CanvasRenderingContext2D | null;
  private readonly track: HTMLDivElement;
  private readonly thumb: HTMLDivElement;
  private readonly text: TextCache;
  /**
   * The text of the pages inserted from other files, one cache per file.
   *
   * Keyed by the other file's render handle, and a cache of its own rather than
   * more keys in {@link text}, because a `TextCache` is a cache of *one*
   * document's pages: its keys are page numbers of that file, its requests name
   * that handle, and page 3 of two files is two different pages. Created on the
   * first page that needs one and kept for the life of the viewer, which is the
   * life of the handle --- the backend releases it with this document.
   */
  private readonly otherText = new Map<number, TextCache>();
  private readonly a11y: AccessibleText;

  private readonly searcher: Search;
  /**
   * How the *next* scan will match, which is not always how the current results
   * were matched --- see {@link Search.options}.
   */
  private searchOptions: SearchOptions = PLAIN_SEARCH;
  /**
   * Index into `searcher.matches` of the match the viewport is on, or -1.
   *
   * Kept here rather than in {@link Search}, which only accumulates: which hit
   * a reader is looking at is a property of the surface, and the scan has to be
   * able to finish without moving anyone.
   */
  private currentMatch = -1;
  private jumpToFirstMatch = true;
  /** Where the scan in progress looks for its first match, or null for its start. */
  private searchFrom: TextPlace | null = null;
  private scan: Promise<void> = Promise.resolve();

  private selection: Selection | null = null;
  private selectionIntent = 0;
  /** Where the search may look, or null for the whole document. */
  private searchScope: SearchScope | null = null;
  private adjustedScope: SearchScope | null = null;
  /**
   * The boxes a LaTeX source line made, marked by a forward search
   * (`synctex.rs`): one page, rectangles in points from the file's displayed
   * top-left corner. Until Escape or the next forward search.
   *
   * Held by the page's identity, as {@link shownRegion} is, so a page moved by
   * an edit keeps its boxes and a deleted one takes them with it rather than
   * leaving them on whatever moved into its slot.
   */
  private sourceBoxes: { page: PageId; rects: readonly SourceRect[] } | null = null;
  /**
   * The changed words on this side of a comparison, in slots, and which change
   * the reader is on. See `comparison.ts`.
   */
  private differences: {
    spans: readonly Painted[];
    side: "removed" | "added";
    current: number;
  } | null = null;
  /** Whether a pointer is currently extending the selection. */
  private selectionPointer: number | null = null;
  /** Counts clicks, so a double- and triple-click can be told apart. */
  private readonly clicks = new ClickCounter();
  private readonly textClicks = new TextClicks();
  /**
   * What a drag extends by: a character, a word, or a line.
   *
   * Set from the click count at the press and held for the whole drag, which is
   * what makes dragging after a double-click extend word by word rather than
   * dropping back to characters the moment the pointer moves.
   */
  private selectUnit: SelectUnit = "char";
  /**
   * The unit the drag started in, kept whole.
   *
   * A word- or line-granular selection has to cover the unit it *began* in
   * however far the pointer travels, and which end of that unit is the anchor
   * flips depending on the direction. Storing the caret alone loses the
   * information needed to flip it back.
   */
  private anchorUnit: { page: number; from: number; to: number } | null = null;

  private readonly scroller: Scroller;
  /** The scroll offset as stored; read and written through {@link scrollTop}. */
  private scrollY = 0;
  /**
   * How far a wheel has pushed past the end of the row on screen, under one
   * row at a time, and when the view last moved to another row. See
   * {@link scrollBy}.
   */
  private overscroll = 0;
  private lastRowChange = -Infinity;
  private lastWheelTime = -Infinity;
  private lastWheelDirection = 0;
  /** See {@link setPresenting}. */
  private presenting = false;
  private zoom = 1;
  /** Quarter-turns clockwise the view is rotated by, 0 to 3. */
  private turns = 0;
  private destinationGeometry = 0;

  /**
   * Whether the page's lightness is inverted, for reading in the dark.
   *
   * Off by default and never inferred from the system theme. Inverting a page
   * changes what the document looks like, and a reader who has turned their
   * desktop dark has not thereby asked for that --- the chrome follows the
   * system, the page waits to be asked.
   */
  private invert = false;
  /**
   * What the zoom is tracking, if anything.
   *
   * A fit has to survive a resize, and the first resize is not optional: the
   * constructor runs before the layout that gives `root` a width, so the zoom
   * it computes is against a viewport of one pixel. Anchoring the initial fit
   * to a mode rather than to a measurement means the correction arrives through
   * the same path every later resize uses.
   *
   * It was a boolean until fit-page existed, and the change is not cosmetic:
   * two fits both have to be re-applied on a resize and a rotation, so the
   * viewer has to remember *which* one, not merely that it is fitting.
   */
  private fit: FitMode = "width";
  /** Content boxes per placeholder bitmap; see {@link inkOf}. */
  private readonly inkCache = new WeakMap<ImageBitmap, InkBox | null>();
  /** Pages of the last content fit that had no placeholder to measure yet. */
  private contentWaiting: number[] = [];
  /** Whether the content fit waiting on them came from the command, which lands on the content. */
  private contentLanding = false;

  private frameHandle = 0;
  private running = false;
  /**
   * Where a middle-button drag started, and where the view was when it did.
   *
   * `null` whenever no such drag is in progress, which is what
   * {@link showCursor} reads. Both the pointer's start position **and** the
   * view's are kept, so each move is applied as a displacement from the press
   * rather than accumulated from the previous move: an accumulated pan drifts
   * against the pointer whenever a move is clamped at a bound, and the reader
   * then has to drag back further than they dragged out.
   */
  private panFrom: {
    pointer: number;
    x: number;
    y: number;
    top: number;
    pan: number;
  } | null = null;
  /** Every comment in the document, in page order. Empty until it arrives. */
  private commentItems: readonly Comment[] = [];
  private sourceLinks: readonly Link[] = [];
  private linkItems: readonly Link[] = [];
  /**
   * The links of one page, already turned into the view's space.
   *
   * Memoised because a hover hit-tests on every pointer move, and `turnedFor`
   * allocates: on a page carrying the per-page maximum that is 4,000 objects
   * per mouse movement. Keyed by both things that invalidate it --- which page,
   * and how the view is turned --- rather than cleared from the two places that
   * change them, which is a rule someone has to keep following.
   */
  private turnedLinks: { page: number; turns: number; items: Link[] } | null = null;
  /** Whether the pointer is currently over a link, so the cursor is set once. */
  private overLink = false;
  /** The tooltip on the surface while the pointer is over a link. */
  private linkTitleShown = "";
  /**
   * Whether the pointer is on text while the redaction tool is armed.
   *
   * The cursor is the only thing that says which of the tool's two gestures a
   * press will start: the text cursor for marking words, the crosshair for a
   * rectangle. `false` whenever another tool, or none, is armed.
   */
  private overRedactText = false;
  private history = new History();
  /** True while the history is driving a jump, so it is not re-recorded. */
  private replaying = false;
  /**
   * Every link in the order a reader meets them, computed once per document.
   *
   * Kept beside `linkItems` rather than sorted on demand: a keyboard reader
   * presses "next link" repeatedly, and re-sorting a document's worth of links
   * on each press is work proportional to how fast they are reading.
   */
  private linkWalk: readonly Link[] = [];
  /** The link the keyboard is on, or `null`. */
  private focusedLink: Link | null = null;
  /** The ring drawn over the focused link. */
  private readonly ring: HTMLElement;
  /**
   * The place a list outside the viewer asked to be shown, or null.
   *
   * Held by the page's **id** and placed by its slot each frame, so the ring
   * stays on the page it was drawn for when another page is deleted or moved
   * above it. See {@link showRegion}.
   */
  private shownRegion: { page: PageId; rect: [number, number, number, number] } | null = null;
  /** The ring over {@link shownRegion}. {@link ring}'s twin, for a place that is not a link. */
  private readonly regionRing: HTMLElement;
  /** The comment notes open on the page, as many as the reader opened. */
  private readonly notes: CommentNotes;
  private readonly markNote: MarkPopup;
  /**
   * What is being typed in {@link markNote}, for {@link paintMarks} to draw in
   * place of the model's words. All of it is `markdraft.ts`'s; this only joins
   * the box, the callback that wraps and the frame loop.
   */
  private readonly drafts = new MarkDrafts({
    wrap: (note, left, right) => this.opts.onMarkDraft?.(note, left, right),
    changed: () => this.wake(),
  });
  private readonly arrangeBar: ArrangeBar;

  /**
   * The tool a reader armed. See {@link ArmedTool}, which carries the reasoning.
   *
   * Read through {@link drawArmed}, {@link cropArmed}, {@link redactArmed} and
   * {@link eraseArmed} wherever a value rather than a discriminant is wanted, so
   * that the window harness and this file ask the same question of the same
   * field.
   */
  private current: ArmedTool = NO_TOOL;
  /** Changes even when a later cancellation puts the same NO_TOOL object back. */
  private toolRevision = 0;
  /**
   * Who is waiting for {@link armPlacement}'s rectangle, while `place` is armed.
   *
   * **Settled by the setter below and nowhere else**, with `null`, the moment
   * the tool becomes anything but `place`. Seven sites replace the tool ---
   * five armings, Escape and a cancelled drag --- and the waiter is a signing
   * sequence holding the document's task queue, so a site that forgot it would
   * leave that queue stuck behind a promise nothing settles. One setter is one
   * place to forget nothing.
   */
  private placing: ((placed: Placed | null) => void) | null = null;
  /** Who is waiting for {@link armRegion}'s rectangle; settled as `placing` is. */
  private regioning: ((region: Region | null) => void) | null = null;
  private get tool(): ArmedTool {
    return this.current;
  }
  private set tool(next: ArmedTool) {
    this.toolRevision++;
    this.current = next;
    if (next.kind !== "place" && this.placing) {
      const waiting = this.placing;
      this.placing = null;
      waiting(null);
    }
    if (next.kind !== "region" && this.regioning) {
      const waiting = this.regioning;
      this.regioning = null;
      waiting(null);
    }
  }
  private readonly signatureImages = new Map<number, HTMLCanvasElement>();
  private signaturePreview: HTMLCanvasElement | null = null;
  /** The pictures on the pages, fetched once a mark and drawn from canvases. */
  private readonly pictures = new PictureCache<HTMLCanvasElement>(
    async (id) => {
      const size = this.markById(id)?.picture;
      const fetch = this.opts.onPicturePixels;
      if (!size || !fetch) throw new Error("no picture to fetch");
      return pictureCanvas({ ...size, rgba: await fetch(id) });
    },
    () => this.wake(),
  );

  /**
   * How thick the next drawing is, in points.
   *
   * **A setting rather than part of an arming**, which is where it parts company
   * with the stamp in {@link ArmedTool}. A stamp is chosen *as* the tool --- there
   * is no stamp tool without one --- so it is spent when the drag commits. A nib
   * outlives the pen: a reader who picks "broad" and then puts the pen away and
   * takes it out again is still drawing broad, which is what a pen is.
   *
   * **It lives here rather than in `App.svelte`, and that is what makes the
   * preview honest.** The preview is painted from this and the committed mark
   * carries it out on {@link Drawn.width}, so the line a reader watches and the
   * line they get are one number. A copy in the caller would be a second piece
   * of state that could disagree with the one the preview drew from --- the same
   * argument the armed stamp makes, applied to a setting instead of to a
   * tool.
   */
  private nib: number = INK_WIDTH;
  /**
   * The finished strokes of the drawing in progress, and the page they are on.
   *
   * **Ink is the first tool that is not one-shot, and the reason is the format
   * rather than a preference.** `/InkList` is a list of lists precisely so that
   * one annotation holds several strokes, and a drawing normally is several: a
   * circle and the arrow into it, a crossed-out word, anything handwritten. The
   * writer, the model and `annot-probe --mode strokes` were all built for that
   * from the start --- the probe sends two strokes --- and until this existed the
   * window could produce exactly one, so the harness was creating a document no
   * reader of tpdf could.
   *
   * The slot is held with them because every stroke of one drawing must land on
   * one page: an annotation belongs to a page, so a second stroke started on the
   * next page down is not part of this mark. It is refused rather than moved.
   */
  private inking: { slot: number; strokes: Point[][] } | null = null;

  /**
   * What the sweep in progress has touched: strokes by mark id, and whole marks.
   *
   * **Accumulated across the whole drag and committed on release**, exactly as
   * {@link inking} accumulates strokes and commits on Enter. A reader sweeping
   * across four strokes did one thing, so it is one call and one undo; sending
   * each stroke as it is touched would cost four presses of undo to put back a
   * gesture that took one movement of the hand.
   *
   * The doomed strokes stop being painted the moment they are added, which is
   * the whole of the preview --- there is no separate ghost to keep in step.
   *
   * **Two sets rather than one, because they are two commands.** A drawing
   * loses strokes and survives, which is `Erase`; every other kind has no part
   * to lose, so the nib takes the mark, which is `Unannotate`. Folding them
   * into one map --- an empty stroke set standing for "all of it" --- would put
   * that distinction in a caller's head instead of in the type, and the caller
   * that reads it wrong sends the wrong command.
   */
  private doomed: {
    slot: number;
    marks: Map<number, Set<number>>;
    /** Marks the nib crossed that are taken whole, by id. */
    whole: Set<number>;
    /** Where the nib was at the last report, so the sweep tests its travel. */
    last: Point;
  } | null = null;

  /** Local counter for a standalone viewer without a document gesture allocator. */
  private lastGesture = 0;

  /**
   * Box corners use laid-out coordinates. Stroke vertices use file coordinates
   * so pending ink and polygon corners survive a change of view.
   *
   * Held rather than recomputed from the drag, because the overlay paints it
   * once a frame and the drag reports client coordinates --- which mean
   * something different after a scroll. Both corners are stored on the page, so
   * a preview follows the page rather than the window.
   */
  private drawing: {
    slot: number;
    fileSpace: boolean;
    from: Point;
    to: Point;
    /**
     * Every point the pointer visited, for ink. `[from]` for a box, unused.
     *
     * Kept beside `from`/`to` rather than replacing them, because the two are
     * still what a box's preview and its committed quad are built from --- and
     * because {@link drawPreview}, which the window harness reads, is about a
     * rectangle. A drawing's preview is the same rectangle, growing as the hand
     * moves, which is what tells a reader the tool is live.
     */
    points: Point[];
  } | null = null;

  /**
   * The rectangle being dragged for a crop, in the slot's laid-out space.
   *
   * Its own field rather than a mode inside {@link drawing}, because the two are
   * committed by different callbacks and clamped against the same page for
   * different reasons --- and because a preview painted from one field that
   * sometimes means a mark and sometimes means a crop is the "one predicate
   * answering two questions" trap wearing a rectangle.
   */
  private cropDrawing: { slot: number; from: Point; to: Point } | null = null;
  /** The graphic a click selected, outlined until the next press elsewhere. */
  private graphic: { slot: number; box: GraphicBox; held: SelectedGraphic } | null = null;
  /** How many times the graphic selection has ended; see {@link graphicTicket}. */
  private graphicEnds = 0;
  /** Where the press that may become a click went down, and whether on text. */
  private press: { x: number; y: number; text: boolean } | null = null;

  /**
   * The crop's drag, which owns its own listener pair.
   *
   * A third `PointerDrag` for the reason there are two: each one's `begin`
   * refuses a press the others want. This one refuses unless the crop tool is
   * armed, `drawDrag` refuses unless a drawing tool is, and `moveDrag` refuses
   * unless the press landed on a mark the reader may move. One instance would
   * have to ask which of the three it was at every callback.
   */
  private readonly cropDrag: PointerDrag;
  /** The measure tool's drag. A third, because what it keeps is neither a rectangle nor a mark. */
  private readonly measureDrag: PointerDrag;
  /**
   * Every measurement on this document. On screen only: see `measure.ts`.
   * Replaced by {@link restoreMeasures}, because a tab switch rebuilds the viewer.
   */
  private measures = new Measurements();
  /** The line being dragged, in its slot's laid-out points. */
  private measuring: {
    slot: number;
    from: MeasurePoint;
    to: MeasurePoint;
    ready: Promise<boolean>;
  } | null = null;
  /**
   * Where the pointer is, in the page's own space, while a tool is armed.
   *
   * Only the comment tool reads it, and only to paint the ghost bubble that says
   * where a press would land --- {@link paintDrawing}. Recorded for every armed
   * kind rather than for that one, because the cost is two numbers per pointer
   * move and the alternative is a condition here that has to be kept in step
   * with the condition that paints.
   *
   * `null` when nothing is armed, and when the pointer has left the surface: a
   * ghost left behind at the last place the pointer was seen is a bubble drawn
   * where a press cannot happen.
   */
  private armedAt: { slot: number; x: number; y: number } | null = null;

  /**
   * The mark being dragged to a new place, and how far it has come.
   *
   * `dx`/`dy` are in the page's own display space and are what the overlay adds
   * to the mark's quads while the drag is live --- the mark is *not* moved in
   * the model until the pointer comes up, so an Escape or a `pointercancel`
   * puts it back by clearing this and nothing else. Same posture as
   * {@link drawing}: what is on screen mid-gesture is a preview, and the model
   * hears once.
   *
   * `slot` is where the mark is laid out, held so that the clamp has a page size
   * to work against without asking which page the pointer has since wandered on
   * to --- a mark belongs to one page, exactly as a box does.
   */
  private moving: {
    id: number;
    slot: number;
    from: Point;
    dx: number;
    dy: number;
    /**
     * The mark's laid-out rectangle when the press took its lower right
     * corner, and `null` for a move. A resize is the same gesture with one
     * difference: `dx` and `dy` are added to the corner and not to the mark.
     */
    grow: Quad | null;
    /**
     * The other picked marks, which a drag of one of several moves with it.
     * Empty for a mark dragged alone and for a resize.
     */
    others: readonly number[];
  } | null = null;

  private readonly moveDrag: PointerDrag;

  /** The mark the last press landed on, and when: what makes the next press on it a second one. */
  private lastPress: { id: number; at: number } | null = null;

  /**
   * The placed rectangles a reader has picked to arrange. A plain press on
   * one picks it alone; a press with Shift adds it or takes it out.
   */
  private readonly arranging = new Picked();

  /**
   * The box's drag, which owns its own listener pair.
   *
   * Constructed once, in the constructor, because it registers nothing until
   * {@link PointerDrag.start} takes a press --- an idle one costs a field.
   */
  private readonly drawDrag: PointerDrag;

  /**
   * Whether {@link destroy} has run. Checked wherever a continuation re-enters.
   *
   * Almost everything here is asynchronous and almost none of it is cancellable:
   * a text extraction is an IPC round trip that resolves whenever it resolves,
   * and `TextCache.load` never rejects --- a failure resolves to `null`. So a
   * document closed while any of that is outstanding leaves `.then` callbacks
   * holding a viewer that has been torn down, and the one they all reach is
   * {@link wake}, which was idempotent about *running* and said nothing about
   * *destroyed*: it restarted the frame loop.
   *
   * What that costs is worth spelling out, because a resurrected loop does not
   * look like a leak from anywhere. The zombie tick drives the destroyed
   * scroller, which requests tiles for a document the backend has closed; they
   * fail; the backoff arms a retry; the retry wakes the zombie again, every
   * eight seconds, forever. And each tick fires the *old* `onStatus` and
   * `onPosition` closures, which in `App.svelte` write the module-level `status`
   * --- so a closed document keeps driving the sidebar and the header of the one
   * that replaced it.
   */
  private readonly life = new Lifetime();
  /**
   * Wake scheduled for a request whose backoff has not elapsed.
   *
   * The loop idles when there is no work, and a backed-off request is not work
   * yet --- so without this a tile that failed once would sit unretried until
   * some unrelated input happened to restart the loop, which for a transient
   * failure is a blank square that never fills. One timer, rearmed on each idle,
   * gives the scroller exactly one retry per backoff. See `scroller.ts`'s
   * `nextRetryMs`, which deliberately reports nothing for a request that is
   * already due.
   */
  private retryTimer = 0;
  /**
   * Frames to run after the last piece of work settles.
   *
   * One is not enough: the frame that drains an arrival is also the frame that
   * draws it, and the coverage the status line reports is measured after that.
   * Two means the reported state is always the state on screen.
   */
  private tail = 0;

  /**
   * Which page of the file is in which slot, and everything derived from it.
   *
   * The one copy of the translation on this side. Replaced whole by
   * {@link setPages} when the model answers, never edited --- see `pages.ts`.
   */
  private pages: PageMap;
  /** A saved absolute point awaiting real geometry. The view snapshot keeps a
   * late reply from overriding navigation, zoom, rotation or a page edit. */
  private restoredPoint: {
    page: number;
    top: number;
    scroll: number;
    zoom: number;
    fit: FitMode;
    turns: number;
    pages: PageMap;
  } | null = null;

  private lastStatus = "";
  private readonly observer: ResizeObserver;
  /** Stops following the screen's scale factor. */
  private readonly unwatchScale: () => void;
  /**
   * The surface's size as it was last measured, or `null` before it ever has
   * been. See {@link viewportSize} for why this is held rather than read.
   */
  private viewport: { width: number; height: number } | null = null;
  private trackDrag: { pointer: number; offset: number } | null = null;

  constructor(root: HTMLElement, opts: ViewerOptions) {
    this.root = root;
    this.opts = opts;

    root.replaceChildren();
    root.style.position = "relative";
    root.style.overflow = "hidden";
    // Focusable so the arrow keys reach it without a global key listener that
    // would keep firing after the viewer is gone.
    root.tabIndex = 0;
    root.style.outline = "none";
    // The copy chord pressed here is for the page while the page has a
    // selection, whatever interface text is still selected elsewhere.
    namePageSurface(root, () => this.hasSelection);

    // A document nobody has edited, which is what every document is at the
    // instant it opens. Replaced by the model's own answer as soon as
    // `edit_state` returns --- `App.svelte` deliberately does not hold the first
    // page behind that round trip, so the viewer needs an order before it.
    this.pages = unedited(opts.pageCount);
    this.text = new TextCache(opts.doc, this.recovery.text);
    this.a11y = new AccessibleText(
      root,
      opts.pageCount,
      opts.printedOf,
      opts.focusClock,
      (page, links) => this.croppedLinks(page, links),
      (id) => this.followLink(id),
    );
    this.searcher = new Search(
      opts.doc,
      opts.pageCount,
      () => this.onSearchProgress(),
      (slot) => this.pages.addressOf(slot, opts.doc),
      this.recovery.search,
      (doc, page) => this.recovery.has(doc, page),
    );

    this.surfaceHost = document.createElement("div");
    this.surfaceHost.style.cssText = "position:absolute;left:0;top:0;";
    // The tiles carry no text a screen reader can reach, and the parallel DOM in
    // `a11y.ts` carries all of it -- so leaving the canvases in the tree would
    // offer a reader a large, empty region to get lost in.
    this.surfaceHost.setAttribute("aria-hidden", "true");
    root.appendChild(this.surfaceHost);

    // Above the tiles and transparent to the pointer. A separate layer rather
    // than a pass inside the scroller, so the class that owns the tile cache
    // does not also have to know what a selection is.
    this.overlay = document.createElement("canvas");
    this.overlay.style.cssText = "position:absolute;left:0;top:0;pointer-events:none;";
    this.overlay.style.mixBlendMode = overlayBlend(this.invert);
    this.overlay.setAttribute("aria-hidden", "true");
    root.appendChild(this.overlay);
    this.overlayCtx = this.overlay.getContext("2d");

    this.track = document.createElement("div");
    this.track.style.cssText =
      `position:absolute;top:0;right:0;bottom:0;width:${SCROLLBAR_WIDTH}px;` +
      `background:color-mix(in srgb, CanvasText 12%, transparent);`;
    this.thumb = document.createElement("div");
    this.thumb.style.cssText =
      `position:absolute;left:2px;right:2px;top:0;height:0;border-radius:4px;` +
      `background:color-mix(in srgb, CanvasText 38%, transparent);`;
    this.track.appendChild(this.thumb);
    root.appendChild(this.track);

    // Page 1 by name rather than through {@link zoomFor}, which asks the
    // scroller which page is being read and the scroller does not exist yet. The
    // answer at this instant is page 1 in any case, and the fit that matters
    // arrives through the ResizeObserver: the constructor runs before the layout
    // that gives `root` a width, so this one is against a viewport of one pixel.
    this.zoom = fitZoom("width", this.viewportSize(), displayedSize(opts.pages[0], 0));
    this.scroller = new Scroller(this.surfaceHost, {
      doc: opts.doc,
      pageCount: opts.pageCount,
      pages: opts.pages,
      zoom: this.zoom,
      turns: 0,
      invert: false,
      // Measured verdict, docs/PLAN.md section 4: over ~3,300 timed frames the
      // per-tile-canvas layout dropped three frames and stalled once, while
      // this one dropped none at identical coverage and 3--4x lower per-frame
      // cost. It was written as the escalation path and is the default.
      layout: "viewport",
      tilePx: opts.tilePx ?? 1024,
      dpr: screenScale(),
      viewport: this.viewportSize(),
      prefetchScreens: 1,
      cacheTiles: 48,
      maxInFlight: 4,
      cancel: true,
      // Passed straight through rather than handled here. The viewer has nothing
      // useful to do about it --- it cannot re-read the file, and what is already
      // painted is worth keeping --- so the only correct action is at the level
      // that owns the window and can tell the reader.
      onGone: (message) => this.opts.onGone?.(message),
      onPlaceholder: (page) => this.placeholderArrived(page),
    });

    this.sizeOverlay();

    // Built once and reused: it is one element, it is hidden when nothing is
    // shown, and rebuilding it per comment would lose the reader's scroll
    // position inside a long note every time the page moved.
    // Hosted by the root rather than by the tile surface: the surface is
    // `aria-hidden`, and a dialog inside it would be unreachable by a screen
    // reader --- which is the one reader who cannot see the mark it is anchored
    // to either.
    this.notes = new CommentNotes(root, {
      onFront: (id) => this.opts.onComment?.(id),
      // A hidden editor must give the scrolling keys back to the page.
      onClosed: (restoreFocus) => {
        if (restoreFocus) this.root.focus();
      },
      onRewrite: (comment, body, ...style) => this.opts.onCommentEdit?.(comment, body, ...style),
      onReply: (comment, body, ...style) => this.opts.onCommentReply?.(comment, body, ...style),
      onDiscard: (comment) => this.opts.onCommentDelete?.(comment),
    });

    // The reader's own marks get their own box, for the reason `markpopup.ts`
    // gives. Hosted by the root and built once, exactly as above.
    this.markNote = new MarkPopup(root, {
      onNote: (mark, note, ...style) => {
        const submitted = this.opts.onMarkNote?.(mark, note, ...style);
        this.drafts.committed(mark, note, submitted);
        return submitted;
      },
      onDraft: (id, note) => {
        const mark = this.markById(id);
        if (mark) this.drafts.typed(mark, note);
      },
      onRecolor: (mark, color) => this.opts.onMarkRecolor?.(mark, color),
      onSignatureSize: (mark, width) => this.opts.onSignatureResize?.(mark, width),
      onRemove: () => this.removeOpenMark(),
      onClose: (restoreFocus) => this.closeMark(restoreFocus),
      onOpen: (mark) => {
        this.drafts.opened(mark);
        this.opts.onMark?.(mark);
      },
    });

    // The arrangements for several picked marks, hosted by the root for the
    // reason the two boxes above are.
    this.arrangeBar = new ArrangeBar(root, {
      command: (id) => this.opts.onArrangeCommand?.(id),
    });

    // The keyboard's position on the page, drawn as an outline over the focused
    // link. Hosted by the root rather than the tile surface for the same reason
    // the popup is: the surface is `aria-hidden`.
    //
    // A drawn element rather than a rectangle on the overlay canvas, because the
    // canvas is repainted by the render loop and this has to survive a frame in
    // which nothing rendered --- and because `outline-offset` and the focus
    // colour are then the platform's rather than ours to guess.
    this.ring = document.createElement("div");
    this.ring.setAttribute("aria-hidden", "true");
    const ringStyle =
      "position:absolute;display:none;pointer-events:none;z-index:4;" +
      "border-radius:2px;outline:2px solid Highlight;outline-offset:2px;" +
      "background:color-mix(in srgb, Highlight 12%, transparent);";
    this.ring.style.cssText = ringStyle;
    root.appendChild(this.ring);

    // The same ring for a place a list names: a passage of text the page does
    // not show has nothing on the page to point at, so the ring is all a
    // reader gets. Not the link's element, because both can be up at once.
    this.regionRing = document.createElement("div");
    this.regionRing.setAttribute("aria-hidden", "true");
    this.regionRing.dataset.testid = "shown-region";
    this.regionRing.style.cssText = ringStyle;
    root.appendChild(this.regionRing);

    // The box's drag. Its three callbacks are the whole of the gesture; the
    // arithmetic they call is in `markband.ts`, which the file's writer mirrors.
    // **Its own `PointerDrag`, not a mode inside the one below.** The two read
    // the same events and mean opposite things: `drawDrag` refuses a press that
    // lands on nothing armed, and this one refuses a press that does *not* land
    // on a mark the reader may move. One instance would have to ask which it was
    // at every callback, which is the shape of the "one predicate answering two
    // questions" trap --- and `PointerDrag` deliberately allows only one live
    // drag per instance, so two gestures need two of them.
    this.moveDrag = new PointerDrag(root, {
      moveOnRelease: true,
      begin: (_at: DragPoint) => {
        // Never starts itself: `onSelectStart` decides which mark was pressed and
        // sets `moving` before calling `start`, because that decision needs the
        // hit-test ladder --- a comment of the document's outranks a mark of the
        // reader's at a shared point --- and this callback sees only a pair of
        // coordinates.
        return this.moving !== null;
      },
      move: (at: DragPoint) => {
        const live = this.moving;
        if (!live) return;
        // The page the *mark* is on, not the page under the pointer. A mark
        // belongs to one page and cannot be dragged onto the next --- the same
        // rule the box's drag states, and here it is stronger: an annotation
        // moved across a page boundary would have to change which page object
        // owns it, which is a different command from moving it.
        const now = this.pointOn(live.slot, at);
        const want = { dx: now.x - live.from.x, dy: now.y - live.from.y };
        // Several dragged together stop together: each one's clamp is asked
        // of what the ones before it left, and a clamp only ever shortens.
        const bound = live.grow
          ? this.clampGrow(live.id, live.slot, live.grow, want)
          : live.others.reduce(
              (so, other) => this.clampMove(other, live.slot, so),
              this.clampMove(live.id, live.slot, want),
            );
        if (bound.dx === live.dx && bound.dy === live.dy) return;
        live.dx = bound.dx;
        live.dy = bound.dy;
        this.wake();
      },
      end: (_at: DragPoint, committed: boolean) => {
        const live = this.moving;
        this.moving = null;
        this.wake();
        if (!live || !committed) return;
        // **A press that did not move is not a move.** It is how a reader opens
        // a note, which `onSelectStart` has already done on the way in --- so a
        // zero offset here would journal a command for a click, and undo would
        // then step through every note the reader had ever opened.
        if (live.dx === 0 && live.dy === 0) return;
        if (live.grow) {
          // The whole rectangle, and not a pair of offsets: on a turned view
          // the corner under the hand is not the file's lower right, and
          // mapping the rectangle is what `fileRectOn` already does correctly.
          const rect = {
            ...live.grow,
            right: live.grow.right + live.dx,
            bottom: live.grow.bottom + live.dy,
          };
          this.opts.onMarkResized?.(live.id, this.fileRectOn(live.slot, rect));
          return;
        }
        // Several at once are one gesture, reported as an arrangement is:
        // each mark's new rectangle, under one name, so one undo puts all back.
        if (live.others.length > 0) {
          this.movePicked([live.id, ...live.others], live.slot, live.dx, live.dy);
          return;
        }
        // Into the model's space at the last possible moment. Everything above
        // is laid-out points, because that is the space the reader's hand and
        // the page's edge are both in; the model holds the file's.
        const sent = this.fileDelta(live.slot, live.dx, live.dy);
        this.opts.onMarkMoved?.(live.id, sent.dx, sent.dy);
      },
    });

    // The crop's drag. Deliberately the plainest of the three: it has no
    // sampling, no per-page refusal beyond the first press, and nothing to keep
    // between drags --- a crop replaces whatever crop the page had, so there is
    // no equivalent of ink's several strokes.
    this.cropDrag = new PointerDrag(root, {
      moveOnRelease: true,
      begin: (at: DragPoint) => {
        if (
          this.tool.kind !== "crop" &&
          this.tool.kind !== "redact" &&
          this.tool.kind !== "place" &&
          this.tool.kind !== "region"
        ) {
          return false;
        }
        const { page, x, y } = this.pageAndPoint(at);
        this.cropDrawing = { slot: page, from: { x, y }, to: { x, y } };
        this.wake();
        return true;
      },
      move: (at: DragPoint) => {
        const live = this.cropDrawing;
        if (!live) return;
        // The page the drag *started* on, not the one under the pointer. A crop
        // is a property of one page --- cropping two at once is a different
        // command --- so the moving end is measured in that page's space by
        // `pointOn` and clamped to it by `boxQuad`, exactly as a box's is.
        // `pageAndPoint` here would answer in the next page's space once the
        // pointer crossed its top edge, and a drag ending 30 points into it
        // would become one ending 30 points down the first.
        live.to = this.pointOn(live.slot, at);
        this.wake();
      },
      end: (_at: DragPoint, committed: boolean) => {
        const live = this.cropDrawing;
        this.cropDrawing = null;
        this.wake();
        if (!committed || !live) {
          // Cancelled. The tool goes with it, because Escape means "stop" and
          // `cancelDraw` has already cleared it --- this is the browser's own
          // `pointercancel` arriving by the same door.
          if (
            this.tool.kind === "crop" ||
            this.tool.kind === "redact" ||
            this.tool.kind === "place" ||
            this.tool.kind === "region"
          ) {
            this.tool = NO_TOOL;
          }
          this.showCursor();
          return;
        }
        // `boxQuad` and not a crop-specific clamp: the two want exactly the
        // same thing --- a proper rectangle, inside the page, big enough to
        // have been dragged rather than clicked --- and a second copy would be
        // a second bound to keep in step with `MIN_BOX`.
        //
        // A four-point crop is a legal crop and a useless one, but that is the
        // reader's rectangle and it is undoable and plainly visible. What the
        // bound is for is separating a click from a drag, which is the same
        // separation a mark needs.
        const quad = boxQuad(live.from, live.to, this.laidSize(live.slot));
        const id = quad ? this.pages.idOf(live.slot) : undefined;
        if (!quad || id === undefined) {
          // A click rather than a drag, and the tool stays armed --- `boxQuad`'s
          // own note says why. Spending it here would make a slipped click cost
          // the reader the command with nothing on screen to say so.
          return;
        }
        // Which of the two was armed, read before either is cleared. Both are
        // spent here and cleared *before* the callback for `onDrawn`'s reason:
        // a caller that arms something again must not be undone by these lines.
        const marking = this.tool.kind === "redact";
        // Taken before the tool is dropped: the setter settles a waiter it
        // still finds with `null`, which is the cancel, and this is the commit.
        const placing = this.placing;
        this.placing = null;
        // The region's waiter, and what its tile is rendered from, read
        // before the tool goes for the same reason.
        const regioning = this.regioning;
        this.regioning = null;
        const source = regioning ? this.scroller.tileSource(live.slot) : undefined;
        // The redaction tool is not in this list: it stays armed for the next
        // region, and `armRedact` says why.
        if (
          this.tool.kind === "crop" ||
          this.tool.kind === "place" ||
          this.tool.kind === "region"
        ) {
          this.tool = NO_TOOL;
        }
        this.showCursor();
        // The same display rectangle either way, and the callbacks part company
        // there: `onCropped`'s caller turns it into a crop box, which needs the
        // page's own `/Rotate` and a further turn; `onRedacted`'s does not,
        // because the model holds a redaction in exactly this space.
        if (regioning) {
          // In the laid-out space, which is the tile's: no turn or crop to
          // undo, because the worker renders the page as it is laid out.
          regioning(
            source
              ? {
                  source,
                  quad,
                  pageNumber: live.slot + 1,
                  screenScale: this.zoom * (window.devicePixelRatio || 1),
                }
              : null,
          );
          return;
        }
        const rect = this.fileRectOn(live.slot, quad);
        if (placing) placing({ page: id, rect });
        else if (marking) this.opts.onRedacted?.(id, rect);
        else this.opts.onCropped?.(id, rect);
      },
    });

    // The measure tool's drag. The tool stays armed afterwards, as the redaction
    // tool does: measuring is usually several lines in a row, and each one needs
    // the reader's eye on the page rather than on a command.
    this.measureDrag = new PointerDrag(root, {
      moveOnRelease: true,
      begin: (at: DragPoint) => {
        if (this.tool.kind !== "measure") return false;
        const { page, x, y } = this.pageAndPoint(at);
        const from = keepOnPage({ x, y }, this.laidSize(page));
        const id = this.pages.idOf(page);
        if (id === undefined) return false;
        const ready = this.preparePageUnit(page, id);
        if (!ready) return false;
        this.measuring = { slot: page, from, to: from, ready };
        this.wake();
        return true;
      },
      move: (at: DragPoint) => {
        const live = this.measuring;
        if (!live) return;
        // `pointOn` and not `pageAndPoint`: a line stays on the page it started
        // on, and past the gap the other answers in the next page's space.
        const held = straighten(live.from, this.pointOn(live.slot, at), at.shiftKey === true);
        live.to = keepOnPage(held, this.laidSize(live.slot));
        this.wake();
      },
      end: (_at: DragPoint, committed: boolean) => {
        const live = this.measuring;
        this.measuring = null;
        this.wake();
        if (!committed || !live) {
          if (this.tool.kind === "measure") this.tool = NO_TOOL;
          this.showCursor();
          return;
        }
        // A click leaves the ruler armed.
        if (distance(live.from, live.to) * this.zoom < CORNER_REACH_PX) return;
        const id = this.pages.idOf(live.slot);
        if (id === undefined) return;
        const line = this.measures.add(
          id,
          this.filePointOn(live.slot, live.from),
          this.filePointOn(live.slot, live.to),
        );
        this.wake();
        const measures = this.measures;
        void live.ready.then((ok) => {
          if (
            ok &&
            !this.life.ended &&
            this.measures === measures &&
            this.pages.slotOfId(id) !== undefined &&
            measures.all.at(-1) === line
          ) {
            this.opts.onMeasured?.(
              measures.label(line, undefined, this.pageNumber),
              measures.scaled(id),
            );
          }
        });
      },
    });

    this.drawDrag = new PointerDrag(root, {
      moveOnRelease: true,
      begin: (at: DragPoint) => {
        if (this.tool.kind !== "draw" && this.tool.kind !== "erase") return false;
        const { page, x, y } = this.pageAndPoint(at);
        if (this.tool.kind === "erase") {
          // The page the sweep started on, and it does not move --- the same
          // rule the box's drag states below, for the same reason: a mark
          // belongs to one page, so a sweep that wanders onto the next one
          // erases nothing there rather than something the reader could not see
          // themselves aiming at.
          this.doomed = {
            slot: page,
            marks: new Map(),
            whole: new Set(),
            last: { x, y },
          };
          this.sweep(x, y);
          this.wake();
          return true;
        }
        // **A drawing lives on one page**, so a second stroke that starts on a
        // different one is refused rather than moved onto the first. Refusing
        // lets the press go on to whatever would have had it --- a selection, a
        // link --- which is the honest answer: the reader pressed somewhere this
        // drawing cannot reach, and silently dragging their stroke a page
        // upwards would be worse than doing nothing.
        if (this.inking && this.inking.slot !== page) return false;
        // On the page for `move`'s reason: a press in the gap below a page
        // answers for that page with a point just past its edge.
        const laid = keepOnPage({ x, y }, this.laidSize(page));
        const fileSpace = hasStrokes(this.tool.mark);
        const start = fileSpace ? this.filePointOn(page, laid) : laid;
        if (fileSpace) {
          const id = this.pages.idOf(page);
          if (id !== undefined) void this.preparePageUnit(page, id);
        }
        this.drawing = {
          slot: page,
          fileSpace,
          from: start,
          to: { ...start },
          points: [{ ...start }],
        };
        this.wake();
        return true;
      },
      move: (at: DragPoint) => {
        if (this.doomed) {
          // Measured on the page the sweep started on, for the reason the
          // drawing's branch below gives: past that page's bottom the point
          // lies below every mark on it, where `pageAndPoint` would put it at
          // the top of the first page and sweep a line up the whole of it.
          const { x, y } = this.pointOn(this.doomed.slot, at);
          this.sweep(x, y);
          this.wake();
          return;
        }
        const live = this.drawing;
        if (!live) return;
        // The page is the one the drag *started* on and is deliberately not
        // re-read here. A box spanning two pages is not a thing a PDF can hold
        // --- an annotation belongs to one page --- so a drag that wanders onto
        // the next one is measured on the first by `pointOn` and clamped to it
        // by `keepOnPage` rather than silently moving. The clamp is here and
        // not only in `boxQuad` because ink, line and corner points reach the
        // model as they are, and nothing after this keeps them on the page.
        const laid = keepOnPage(this.pointOn(live.slot, at), this.laidSize(live.slot));
        const { x, y } = live.fileSpace ? this.filePointOn(live.slot, laid) : laid;
        live.to = { x, y };
        // **Sampled, not every event.** A pointer reports at the display's rate
        // and a slow hand produces dozens of points inside one millimetre, none
        // of which changes the line and all of which go into the file and over
        // the IPC boundary. `INK_SAMPLE` is in the page's own points, so the
        // spacing is the same on the paper whatever the zoom --- sampling in
        // client pixels would put four times as many points in a stroke drawn
        // at 400% as in the identical stroke drawn at 100%.
        const last = live.points[live.points.length - 1];
        if (!last || Math.abs(x - last.x) >= INK_SAMPLE || Math.abs(y - last.y) >= INK_SAMPLE) {
          live.points.push({ x, y });
        }
        this.wake();
      },
      end: (_at: DragPoint, committed: boolean) => {
        const swept = this.doomed;
        if (swept) {
          this.doomed = null;
          this.wake();
          // Cancelled mid-sweep: the strokes come back, because nothing was
          // sent. `cancelDraw` has already disarmed the tool if this arrived by
          // Escape; a `pointercancel` leaves it armed, which is right --- the
          // reader did not ask to stop erasing.
          if (!committed) return;
          // **Minted here rather than at the press**, so a sweep the reader
          // cancelled spends no number. Nothing looks anything up by it --- the
          // backend only asks whether two adjacent journal entries carry the
          // same one --- so all it has to be is different from the gesture
          // before and the gesture after.
          const sweep = this.gesture();
          for (const [mark, strokes] of swept.marks) {
            if (strokes.size === 0) continue;
            // Sorted so that the list a reader's gesture produces does not
            // depend on the order their hand happened to cross the strokes.
            // Nothing downstream requires it; a diagnostic quoting the list is
            // readable because of it.
            this.opts.onErased?.(
              mark,
              [...strokes].sort((a, b) => a - b),
              sweep,
            );
          }
          // One call per mark, matching the loop above, and every one of them
          // carrying `sweep`: a sweep that crossed a highlight and a stamp did
          // two things to the document and the reader undoes them together,
          // because they let go of the pointer once.
          //
          // ⚠ **Until 2026-08-30 this comment ended "the reader undoes them one
          // at a time, which is what the eraser has always done to two separate
          // drawings"**, and it was an accurate description of a defect. Three
          // other comments in three other files said the gesture was one undo,
          // which was true only of a sweep that stayed inside one drawing ---
          // and `docs/PLAN.md` ranked the eraser's nib as a question rather
          // than a defect *because* a sweep was one press of undo away.
          for (const mark of swept.whole) this.opts.onUnmarked?.(mark, sweep);
          return;
        }
        const live = this.drawing;
        const kind = this.drawArmed;
        this.drawing = null;
        this.wake();
        if (!committed || !live || !kind) {
          // Cancelled. The tool goes with it, because Escape means "stop", and
          // `cancelDraw` has already cleared it --- this is the browser's own
          // `pointercancel` arriving by the same door.
          if (this.tool.kind === "draw") this.tool = NO_TOOL;
          this.showCursor();
          return;
        }
        if (kind === "ink") {
          // **The last point is added unconditionally**, because the sample
          // above may have dropped it: a stroke that ends with a short movement
          // would otherwise stop where the last kept sample was, which shortens
          // every line by up to `INK_SAMPLE` and is most visible on the short
          // strokes where it matters least to the eye and most to a tick or a
          // cross.
          const last = live.points[live.points.length - 1];
          if (!last || last.x !== live.to.x || last.y !== live.to.y) {
            live.points.push({ ...live.to });
          }
          // Two points is the minimum a stroke can be drawn from, and it is the
          // same bound `Stroke::is_drawable` applies in the model --- stated
          // here as well so that a press that never moved keeps the tool armed
          // rather than spending it on a refusal the reader cannot see. A click
          // is not a failure; it is a reader who has not started yet.
          if (live.points.length < 2) return;
          // **Kept, not committed.** The tool stays armed and the stroke joins
          // the drawing; Enter finishes it and Escape throws it away. That is
          // the whole difference from the box, and it is what `/InkList` being
          // a list of lists is for. See `inking`.
          this.inking ??= { slot: live.slot, strokes: [] };
          this.inking.strokes.push(live.points);
          this.wake();
          return;
        }
        if (placesCorners(kind)) {
          // **A corner per click.** The release is the corner, kept in the one
          // stroke the drawing in progress holds, and the tool stays armed.
          // A click on the last corner again finishes, as Enter does: the
          // double-click every drawing program takes to close a shape.
          this.inking ??= { slot: live.slot, strokes: [[]] };
          const corners = this.inking.strokes[0]!;
          const last = corners[corners.length - 1];
          const near = CORNER_REACH_PX / this.zoom;
          if (
            last &&
            Math.abs(last.x - live.to.x) <= near &&
            Math.abs(last.y - live.to.y) <= near
          ) {
            this.finishDrawing();
            return;
          }
          corners.push({ ...live.to });
          this.wake();
          return;
        }
        if (drawsALine(kind)) {
          // **One drag, end to end.** A click that never moved keeps the tool
          // armed, as the box's does: a line of no length is not one.
          const id = this.pages.idOf(live.slot);
          if (
            Math.hypot(live.to.x - live.from.x, live.to.y - live.from.y) * this.zoom <
            CORNER_REACH_PX
          )
            return;
          if (id === undefined) return;
          if (this.tool.kind === "draw") this.tool = NO_TOOL;
          this.showCursor();
          const ends = [live.from.x, live.from.y, live.to.x, live.to.y];
          this.opts.onDrawn?.(kind, id, { quads: [], strokes: [ends], width: this.nib }, null);
          return;
        }
        // **A comment is placed, not dragged out, so it reads one point and not
        // the rectangle.** Every other armed kind needs two corners and refuses
        // a click, which is right for a shape and wrong for a pin: a reader
        // choosing *Add comment* has already said what they want and is only
        // saying where. The point is the release (`commentLandsAt`), which is
        // where the ghost the reader was watching is, so it is the mark they get.
        const lands = commentLandsAt(live.from, live.to);
        let quad =
          kind === "note"
            ? iconQuad(lands.x, lands.y, this.laidSize(live.slot))
            : boxQuad(live.from, live.to, this.laidSize(live.slot));
        const image = this.tool.kind === "draw" ? this.tool.image : undefined;
        const picture = this.tool.kind === "draw" ? this.tool.picture : undefined;
        if (kind === "signature" && image && quad) quad = fitSignature(quad, image);
        if (kind === "picture" && picture && quad) quad = fitSignature(quad, picture);
        const id = quad ? this.pages.idOf(live.slot) : undefined;
        if (!quad || id === undefined) {
          // **A click rather than a drag, and the tool stays armed.** Silent,
          // because nothing went wrong --- `boxQuad` refuses a rectangle too
          // small to be one and the reader simply tries again. Spending the
          // tool here would make a slipped click cost them the command as well,
          // and there is nothing on screen to say why.
          return;
        }
        // Spent, and cleared *before* the callback so that an `onDrawn` which
        // arms it again is not undone by this line. The stamp is read out first
        // because it rides in the same variant: disarming takes it with the
        // kind, which is what makes the two one arming rather than two.
        const stamp = this.tool.kind === "draw" ? this.tool.stamp : null;
        const field = this.tool.kind === "draw" ? this.tool.field : undefined;
        if (this.tool.kind === "draw" && field?.kind !== "radio") this.tool = NO_TOOL;
        this.showCursor();
        this.opts.onDrawn?.(
          kind,
          id,
          {
            quads: this.fileRectOn(live.slot, quad),
            strokes: [],
            width: this.nib,
            ...(field && { field }),
            ...(image
              ? { image: rotateSignature(image, -this.scroller.effectiveTurns(live.slot)) }
              : {}),
            ...(picture
              ? { picture: rotatePixels(picture, -this.scroller.effectiveTurns(live.slot)) }
              : {}),
          },
          stamp,
        );
      },
    });

    root.addEventListener("wheel", this.onWheel, { passive: false });
    root.addEventListener("keydown", this.onKeyDown);
    root.addEventListener("pointerdown", this.onSelectStart);
    root.addEventListener("pointerdown", this.onPanStart);
    // Always on, unlike the drag's own `pointermove`: a reader has to be told a
    // run of text is a link *before* pressing it, and the press is too late.
    root.addEventListener("pointermove", this.onHover);
    this.track.addEventListener("pointerdown", this.onTrackPointerDown);

    this.observer = new ResizeObserver(() => this.onResize());
    this.observer.observe(root);
    this.unwatchScale = watchScreenScale((scale) => this.onScreenScale(scale));

    this.wake();
  }

  destroy(): void {
    // First, so anything that lands during the teardown below finds it set.
    this.life.end();
    this.stop();
    // A signature placement still waiting is answered "nothing placed": the
    // document it was for is going, and its sequence must not wait forever.
    this.tool = NO_TOOL;
    // Before the listeners go: an open note is a `position:absolute` box over a
    // surface that is about to be replaced, and the next document's first frame
    // would otherwise paint under somebody else's comment.
    //
    // **Both without committing**, and the reason is one sentence for the pair:
    // a document being closed is not a reader finishing a sentence, and the
    // model behind this viewer is going away with it --- the text would be sent
    // to a handle nobody holds. The comment popup needed this the day it learned
    // to commit; before that its `hide` had nothing to suppress.
    this.notes.closeAll(false);
    this.markNote.hide(false);
    this.clearLinkFocus();
    clearTimeout(this.retryTimer);
    this.a11y.destroy();
    this.searcher.cancel();
    this.observer.disconnect();
    this.unwatchScale();
    forgetPageSurface(this.root);
    this.root.removeEventListener("wheel", this.onWheel);
    this.root.removeEventListener("keydown", this.onKeyDown);
    this.root.removeEventListener("pointerdown", this.onSelectStart);
    this.root.removeEventListener("pointerdown", this.onPanStart);
    // A pan adds these three and its own end takes them away again --- removed
    // here too, because `destroy` can arrive with the button still down.
    this.root.removeEventListener("pointermove", this.onPanMove);
    this.root.removeEventListener("pointerup", this.onPanEnd);
    this.root.removeEventListener("pointercancel", this.onPanEnd);
    this.root.removeEventListener("pointermove", this.onHover);
    // A drag adds these three and its own `pointerup` or `pointercancel` takes
    // them away again --- which a document closed mid-drag never reaches.
    // Removing a listener that was never added is a no-op, so this needs no
    // flag to consult; what it must not do is rely on `life.ended`, which stops
    // the frame loop and does nothing about a move still extending a selection
    // and still asking the backend for the text of every page it crosses.
    this.root.removeEventListener("pointermove", this.onSelectMove);
    this.root.removeEventListener("pointerup", this.onSelectEnd);
    this.root.removeEventListener("pointercancel", this.onSelectCancel);
    this.track.removeEventListener("pointerdown", this.onTrackPointerDown);
    // The scrollbar's drag is the same shape, and the same closed document can
    // be left in the middle of one.
    this.track.removeEventListener("pointermove", this.onTrackPointerMove);
    this.track.removeEventListener("pointerup", this.onTrackPointerUp);
    this.track.removeEventListener("pointercancel", this.onTrackPointerUp);
    // And the box's, which owns its own listener pair rather than the two
    // above. `dispose` ends a live drag without committing it, which is the
    // right answer for a document being closed mid-gesture: the model it would
    // have sent the box to is going away with it.
    this.moveDrag.dispose();
    this.drawDrag.dispose();
    this.cropDrag.dispose();
    this.measureDrag.dispose();
    this.scroller.destroy();
    this.root.replaceChildren();
  }

  /** Gives the surface keyboard focus. */
  focus(): void {
    this.root.focus();
  }

  /**
   * Whether the frame loop has stopped.
   *
   * The claim this class makes about battery is that it does not run a frame
   * loop while nothing is happening, and a claim like that needs something that
   * can observe it --- otherwise it is a comment. `viewer-check` asserts both
   * directions: idle after the document settles, and *not* idle while work is
   * outstanding.
   */
  get idle(): boolean {
    return !this.running;
  }

  /** Current scroll offset, in CSS pixels from the top of the document. */
  get offset(): number {
    return this.scrollTop;
  }

  /** Furthest the document can be scrolled, in CSS pixels. */
  get maxOffset(): number {
    return this.scroller.maxScroll;
  }

  /** Current zoom, in CSS pixels per PDF point. */
  get currentZoom(): number {
    return this.zoom;
  }

  /**
   * A page's tier-1 placeholder, for the page strip to borrow.
   *
   * The strip renders at the same 150 px, so a page the viewer has already
   * prepared costs it nothing --- which on the A0 sheet is the difference
   * between showing the page being read immediately and 1.5 s of blank row.
   */
  placeholderFor(page: number): ImageBitmap | null {
    return this.scroller.placeholderFor(page);
  }

  /**
   * Starts the frame loop if it is not already running.
   *
   * Every state change goes through here. It is idempotent on purpose: callers
   * should not have to know whether the loop happens to be awake --- nor whether
   * the viewer is still alive, which is what the first line answers. That is the
   * whole of the post-destroy guard: every async continuation in this class ends
   * up here, so refusing here is refusing all of them at once. See
   * {@link life}.
   */
  wake(): void {
    if (this.life.ended) return;
    this.tail = 2;
    clearTimeout(this.retryTimer);
    this.retryTimer = 0;
    if (this.running) return;
    this.running = true;
    this.frameHandle = requestAnimationFrame(this.tick);
  }

  private stop(): void {
    clearTimeout(this.retryTimer);
    this.retryTimer = 0;
    if (!this.running) return;
    this.running = false;
    cancelAnimationFrame(this.frameHandle);
  }

  /**
   * Arranges one wake for the earliest backed-off request, if there is one.
   *
   * `now` is the frame's own clock reading, not a fresh one. The frame decided
   * which requests were due against that instant; taking a second reading here
   * would silently drop any request that came due between the two --- it was not
   * issued, and no wake would be armed for it. See `scroller.ts`'s
   * `nextRetryMs`.
   */
  private scheduleRetry(now: number): void {
    clearTimeout(this.retryTimer);
    this.retryTimer = 0;
    const wait = this.scroller.nextRetryMs(now);
    if (wait === null) return;
    this.retryTimer = setTimeout(() => this.wake(), wait);
  }

  private readonly tick = (): void => {
    const now = performance.now();
    // Before the frame, so a correction reaches the tile requests this frame
    // issues rather than the next one's: a page laid out at the wrong width is
    // asked for at the wrong width, and every one of those tiles is then thrown
    // away by the correction that follows it.
    this.learnGeometry();
    const stats = this.scroller.frame(this.scrollTop, now);
    // Read once and handed down. Every one of the calls below wants the same
    // list, `visiblePages` walks the page tops and allocates an array each
    // time, and it was being asked about ten times a frame for an answer that
    // cannot change between them --- nothing here scrolls or relays out. Taken
    // after `learnGeometry`, which is the one thing in the frame that can move
    // the layout, and before anything reads it.
    const visible = this.scroller.visiblePages();
    this.prefetchText(visible);
    this.syncAccessibleText(visible);
    this.syncComment(visible);
    this.syncMark(visible);
    this.syncArrangeBar();
    if (this.focusedLink) this.placeRing();
    if (this.shownRegion) this.placeRegion();
    this.paintOverlay(visible);
    this.paintThumb();
    this.report(stats);
    const at = this.scroller.pageAt(this.scrollTop);
    const displayedTop = Math.max(0, (this.scrollTop - this.scroller.pageTopOf(at)) / this.zoom);
    this.opts.onPosition?.(at, displayedTop, this.destinationGeometry);

    // Work outstanding keeps the loop awake indefinitely; `tail` covers the
    // frames after the last of it settles, and is refilled by every input.
    if (this.scroller.pendingWork > 0) this.tail = 2;
    else this.tail--;

    if (this.tail <= 0) {
      this.running = false;
      // Going idle is the one moment a backed-off request needs somebody to
      // come back for it.
      this.scheduleRetry(now);
      return;
    }
    this.frameHandle = requestAnimationFrame(this.tick);
  };

  /**
   * Tells the scroller the real size of any visible page it is guessing at.
   *
   * The open is lazy --- `render.rs` sends page 1's geometry alone, because
   * collecting the whole table costs 86 ms on a long document --- so every other
   * page starts out estimated. This is where the estimate is corrected, and it
   * costs nothing extra: {@link prefetchText} already asks for the text of every
   * visible page, every `PageText` carries the page's size, and the round trip
   * was happening anyway. There is no second request and no new command.
   *
   * A page is asked about once. Once its size is known it stops being read from
   * the cache, which also keeps this off the LRU: `peek` counts as a use, and
   * touching every visible page here as well as in the paint path would be
   * bookkeeping for an answer already held.
   *
   * The re-anchor is the half that is easy to leave out. The scroll offset is
   * CSS pixels down a document that has just changed length, so a correction
   * three pages up moves the reader without them touching anything --- which on
   * a long document is far enough that they have simply lost their place. What is
   * preserved is the page and the fraction through it, exactly as
   * {@link rotateBy} preserves them across a change of proportions.
   */
  private learnGeometry(): void {
    const pending = this.restoredPoint;
    const restored =
      pending &&
      pending.scroll === this.scrollTop &&
      pending.zoom === this.zoom &&
      pending.fit === this.fit &&
      pending.pages === this.pages &&
      pending.turns === this.scroller.effectiveTurns(pending.page)
        ? pending
        : null;
    this.restoredPoint = null;
    const readingPage = this.currentPage();
    const anchor = restored?.page ?? this.scroller.pageAt(this.scrollTop);
    const pitch = this.scroller.pagePitchOf(anchor);
    const through = pitch > 0 ? (this.scrollTop - this.scroller.pageTopOf(anchor)) / pitch : 0;

    // Collected and applied in one pass. Each correction relays the whole
    // document out, and on the frames after a lazy open there is a screenful of
    // them --- every one but the last undone before anything was drawn.
    const learnt: { page: number; size: PageSize }[] = [];
    const visible = this.scroller.visiblePages();
    // An absolute offset can lie beyond the estimated page height, so the
    // remembered page may not be in the provisional viewport at all.
    if (restored) {
      for (const page of this.scroller.rowOf(restored.page)) {
        if (!visible.includes(page)) visible.push(page);
      }
    }
    for (const page of visible) {
      if (this.scroller.knowsPageSize(page)) continue;
      const text = this.textOn(page);
      if (!text) continue;
      // `PageText` reports the page as *displayed*, so every turn in force has
      // to come back out before this is the document's geometry --- the page's
      // own edit turn as well as the view's, since `TextCache.peek` applies
      // both. The two are the same thing at an even number of quarter-turns,
      // which is why getting it wrong is invisible until somebody rotates a
      // mixed document. Measured wrong before the page turn was included: a
      // page turned before it had ever been on screen learned its size
      // transposed, 800x600 for a 600x800 page, and kept it.
      const shown = { width_pt: text.width_pt, height_pt: text.height_pt };
      learnt.push({
        page,
        size: displayedSize(shown, -this.scroller.effectiveTurns(page)),
      });
    }
    const layoutChanged = this.scroller.notePageSizes(learnt);
    // Learning the exact estimate also settles a pending row and can clamp its offset.
    if (!layoutChanged && !(restored && learnt.length && this.knowsRow(anchor))) {
      if (restored) this.rememberRestoredPoint(restored.page, restored.top);
      return;
    }

    this.destinationGeometry++;
    // The fit follows the page being read, so a page that has just turned out to
    // be A3 is refitted rather than left at the previous page's scale. Before
    // the re-anchor: a fit changes the zoom, which changes the pitch the
    // fraction below is resolved against.
    // A restored point is absolute, unlike an ordinary provisional scroll.
    // Put it against the corrected layout before asking which page fills the
    // viewport: its top edge may still belong to the preceding page's gap.
    if (restored)
      this.scrollTop = this.scroller.pageTopOf(anchor) + this.restoredOffset(anchor, restored.top);
    this.applyFit(false, restored ? this.currentPage() : readingPage);
    this.scrollTop = Math.max(
      0,
      Math.min(
        this.scroller.pageTopOf(anchor) +
          (restored
            ? this.restoredOffset(anchor, restored.top)
            : through * this.scroller.pagePitchOf(anchor)),
        this.scroller.maxScroll,
      ),
    );
    if (restored) this.rememberRestoredPoint(restored.page, restored.top);
    this.wake();
  }

  /**
   * The page a reader would say they are on.
   *
   * Taken at the middle of the viewport rather than its top edge, so the number
   * changes when most of the screen changes rather than as soon as the previous
   * page's last line scrolls out.
   */
  private currentPage(): number {
    return this.scroller.pageAt(this.scrollTop + this.viewportSize().height / 2);
  }

  get frontPageId(): PageId | undefined {
    return this.pages.idOf(this.currentPage());
  }

  thumbnailGeometry(slot: number) {
    const source = this.scroller.tileSource(slot);
    return (
      source && { size: this.displayedPage(slot), turns: source.turns ?? 0, crop: source.crop }
    );
  }

  /**
   * The displayed page number (from 1), rotation and crop for PowerPoint
   * copy. The command checks the working document before exporting this slot.
   */
  pageInView():
    { number: number; turns: number; crop: [number, number, number, number] | null } | undefined {
    const slot = this.currentPage();
    const source = this.scroller.tileSource(slot);
    if (!source) return undefined;
    return {
      number: slot + 1,
      turns: source.turns ?? 0,
      crop: source.crop ? [...source.crop] : null,
    };
  }

  /**
   * Emits a status only when something a reader could notice has changed.
   *
   * The summary below is the whole of that decision, so every field the UI
   * renders has to appear in it. One that does not is a control that sticks:
   * with an empty query the search toggles and the scope move nothing else in
   * here, so the button keeps its old `class:on` and its old `aria-pressed`
   * while the viewer's setting has already flipped --- silently, and for a
   * screen reader as well as on screen.
   */
  private report(stats: { sharp: number; any: number }): void {
    const status: ViewerStatus = {
      page: this.currentPage() + 1,
      pageCount: this.opts.pageCount,
      zoom: this.zoom,
      fit: this.fit,
      turns: this.turns,
      invert: this.invert,
      spread: this.scroller.spread,
      sharp: stats.sharp,
      any: stats.any,
      pending: this.scroller.pendingWork,
      failed: this.scroller.unresolvedFailures,
      selected: this.selectedCount(),
      drawing: this.drawnStrokes,
      corners: this.placedCorners,
      erasing: this.swept,
      // Never while `drawing` is reporting. `drawnStrokes` answers `0` for an
      // armed pen as well as for one mid-drawing, so the two would otherwise
      // both name ink and the window would say it twice.
      // The crop and the redaction first, because none of the three can be set
      // together --- every arming method clears the other two --- so the order
      // is a statement about which is checked, not about which wins.
      armed:
        this.tool.kind === "redact"
          ? "redact"
          : this.tool.kind === "crop"
            ? "crop"
            : this.tool.kind === "place"
              ? "place"
              : this.tool.kind === "region"
                ? "region"
                : this.tool.kind === "measure"
                  ? "measure"
                  : this.drawnStrokes === null
                    ? this.drawArmed
                    : null,
      measures: this.measures.count,
      scaledPages: this.scaledPages,
      search: this.searchStatus(),
    };
    const summary = [
      status.page,
      status.zoom,
      status.fit,
      status.turns,
      status.invert,
      status.spread.columns,
      status.spread.coverAlone,
      status.spread.rightToLeft,
      status.spread.continuous,
      !!status.spread.wheelPages,
      Math.round(status.sharp * 100),
      Math.round(status.any * 100),
      status.pending > 0,
      status.failed,
      status.selected,
      // **The three mode fields, and they were missing.** This string is what
      // decides whether `onStatus` fires at all, so a field absent from it is a
      // field the window is told about only when something else happens to move
      // --- and a tool being armed moves nothing else: no tile is pending, the
      // selection is empty, the page and the zoom are where they were. So the
      // line that exists to make a mode visible could be a frame late, or never
      // arrive. Found while adding `armed`, which would have inherited it.
      status.drawing,
      status.corners,
      // Both halves, because either can move on its own: a sweep across a
      // drawing and a highlight changes one number per mark it crosses, and a
      // field left out of this string is a field the window is told about only
      // when something else happens to move.
      status.erasing?.strokes ?? null,
      status.erasing?.marks ?? null,
      status.armed,
      status.measures,
      status.scaledPages,
      status.search.query,
      status.search.options.matchCase,
      status.search.options.wholeWord,
      status.search.options.regex,
      status.search.scoped,
      status.search.total,
      status.search.index,
      status.search.scanned,
      status.search.running,
      status.search.textless,
      status.search.unsearchablePages,
    ].join("/");
    if (summary === this.lastStatus) return;
    this.lastStatus = summary;
    this.opts.onStatus?.(status);
  }

  /**
   * The surface's size in CSS pixels, from the last measurement.
   *
   * **Cached, and the frame loop is why.** `clientWidth` and `clientHeight` are
   * layout reads: asking for one after a style has been written in the same
   * frame makes the engine flush the layout before it can answer. The tick
   * writes styles --- the scrollbar thumb, an open note, the link ring --- and
   * then asks this about a dozen times, so every frame paid for a forced
   * synchronous layout that the answer never depended on.
   *
   * What changes the answer is the element being resized, and the observer
   * already hears about that. So the reading is taken there, in
   * {@link onResize}, and everything on the frame path reads what it left.
   *
   * The fallback measures once and keeps it. `ResizeObserver` fires on
   * `observe`, so in a browser the cache is filled before the first frame ---
   * but the constructor needs a size before the observer exists at all, and the
   * fake DOM the tests run against has an observer that never calls back.
   * Falling back to a live read rather than to a guess means the untested path
   * and the tested one give the same answer.
   *
   * Pointer handlers still read the element directly, through
   * `getBoundingClientRect`: they need where the surface *is*, not only how big
   * it is, and they run one per event rather than a dozen per frame.
   */
  private viewportSize(): { width: number; height: number } {
    const known = this.viewport;
    if (known) return known;
    const measured = this.measureViewport();
    this.viewport = measured;
    return measured;
  }

  /** Reads the surface's size out of the element. See {@link viewportSize}. */
  private measureViewport(): { width: number; height: number } {
    return {
      width: Math.max(1, this.root.clientWidth - SCROLLBAR_WIDTH),
      height: Math.max(1, this.root.clientHeight),
    };
  }

  /**
   * The size of the page being read, as displayed, i.e. after the view rotation.
   *
   * The page being read rather than page 1, which is what a fit is about: on a
   * document with an A3 insert, fit-width means "fit the sheet in front of me",
   * and fitting every page to page 1's width leaves the wide one overflowing the
   * window with no way to see its edge.
   */
  private displayedPage(page = this.currentPage()): PageSize {
    // Both turns, for the reason `Scroller.effectiveTurns` gives: a fit is about
    // the sheet in front of the reader, and a page an edit has turned is a
    // different shape from the one the file describes. Through that method
    // rather than adding here, which is what the method exists to stop: this
    // line held the only other copy of the sum, and six further places held the
    // view's half of it alone and were wrong.
    return displayedSize(this.scroller.pageSize(page), this.scroller.effectiveTurns(page));
  }

  /**
   * A page's size in points, real or estimated.
   *
   * **Estimated when the page has not rendered yet** --- see
   * {@link knowsPageSize}, which is how a caller that cannot live with a guess
   * tells the two apart. Both callers can: the check harness reads it to assert
   * a layout, and `App.svelte` reads it to size a blank page, where the estimate
   * is the mean of the document's own pages and is exact wherever they all
   * match.
   *
   * Unturned, which is the page's own size rather than what the reader is
   * looking at --- {@link displayedSize} is the other one, and a `/MediaBox`
   * wants this one.
   */
  pageSize(page: number): PageSize {
    return this.scroller.pageSize(page);
  }

  /** Whether a page's size is the document's own rather than an estimate. */
  knowsPageSize(page: number): boolean {
    return this.scroller.knowsPageSize(page);
  }

  /** The zoom `mode` asks for, against the viewport and page as they are now. */
  private zoomFor(mode: Fitted, page?: number): number {
    if (mode === "content") return this.contentZoom(page ?? this.currentPage());
    const viewport = this.viewportSize();
    if (this.scroller.spread.columns === 1) {
      return fitZoom(mode, viewport, this.displayedPage(page));
    }
    // Two columns fit as one sheet: the row's pages side by side, less the gap
    // between them. A page alone in its row keeps the other column empty at its
    // own width, as the scroller lays it out.
    const sizes = this.scroller
      .rowOf(page ?? this.currentPage())
      .map((one) => this.displayedPage(one));
    const [first, second] = sizes as [PageSize, PageSize | undefined];
    return fitZoom(
      mode,
      { width: viewport.width - PAGE_GAP, height: viewport.height },
      {
        width_pt: first.width_pt + (second ?? first).width_pt,
        height_pt: Math.max(first.height_pt, second?.height_pt ?? 0),
      },
    );
  }

  /**
   * A page's content box, measured on its tier-1 placeholder.
   *
   * `undefined` while the page has no placeholder yet, `null` for a blank page.
   * Kept per bitmap, so a new placeholder (after a rotation, an edit or a
   * change to inverting) is measured again and the old answer goes with it.
   */
  private inkOf(page: number): InkBox | null | undefined {
    if (this.pages.madeSizeOf(page)) return null; // An inserted blank has no bitmap to wait for.
    const bitmap = this.scroller.placeholderFor(page);
    if (!bitmap) return undefined;
    if (this.inkCache.has(bitmap)) return this.inkCache.get(bitmap) ?? null;
    let ink: InkBox | null = null;
    const canvas = document.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (context) {
      context.drawImage(bitmap, 0, 0);
      ink = inkBounds(
        context.getImageData(0, 0, bitmap.width, bitmap.height).data,
        bitmap.width,
        bitmap.height,
      );
    }
    this.inkCache.set(bitmap, ink);
    return ink;
  }

  /**
   * The content of `page`'s row, its pages in the order they sit on screen.
   *
   * A page with no placeholder yet counts as printed edge to edge, so the fit
   * is no larger than fit-page until it is measured; its page is remembered,
   * and {@link placeholderArrived} fits again when the bitmap lands.
   */
  private rowContentOf(page: number): { pages: number[]; content: RowContent | null } {
    const pages = this.scroller
      .rowOf(page)
      .sort((a, b) => this.scroller.pageOrigin(a).left - this.scroller.pageOrigin(b).left);
    const waiting: number[] = [];
    const content = rowContent(
      pages.map((one) => {
        const ink = this.inkOf(one);
        if (ink === undefined) waiting.push(one);
        return {
          ...this.displayedPage(one),
          ink: ink === undefined ? { left: 0, top: 0, right: 1, bottom: 1 } : ink,
        };
      }),
    );
    this.contentWaiting = waiting;
    return { pages, content };
  }

  /** The zoom at which the content of `page`'s row fits the window. */
  private contentZoom(page: number): number {
    const { content } = this.rowContentOf(page);
    // Blank pages have no content to fit; the page is the nearest thing.
    if (!content) return this.zoomFor("page", page);
    const viewport = this.viewportSize();
    return fitZoom(
      "content",
      { width: viewport.width - PAGE_GAP * content.gaps, height: viewport.height },
      content,
    );
  }

  /**
   * Puts the content of the reader's row in the middle of the window.
   *
   * After the zoom: the fit makes the content as large as the window allows,
   * and this moves the view sideways and down so that the margins it left out
   * are off screen. The pan cannot move a row narrower than the window, which
   * is then wholly in view already.
   */
  private landOnContent(page = this.currentPage()): void {
    const { pages, content } = this.rowContentOf(page);
    const start = content === null ? undefined : pages[content.first];
    if (content === null || start === undefined) return;
    const viewport = this.viewportSize();
    const origin = this.scroller.pageOrigin(start);
    const wide = content.width_pt * this.zoom + PAGE_GAP * content.gaps;
    this.scroller.setPan(
      this.scroller.pan + origin.left + content.left_pt * this.zoom - (viewport.width - wide) / 2,
    );
    const tall = content.height_pt * this.zoom;
    this.scrollTo(origin.top + content.top_pt * this.zoom - (viewport.height - tall) / 2);
    this.wake();
  }

  /** Fits the content again when a page it was waiting to measure arrives. */
  private placeholderArrived(page: number): void {
    if (this.fit !== "content" || !this.contentWaiting.includes(page)) return;
    const land = this.contentLanding;
    const reading = this.currentPage();
    this.applyFit(false, reading);
    if (land) this.landOnContent(reading);
    this.contentLanding = this.contentWaiting.length > 0 && land;
    this.wake();
  }

  /**
   * Re-applies the current fit, if there is one.
   *
   * The single place a fit is recomputed, called from the four events that
   * invalidate one: a resize, a rotation, a restore, and the command that asks
   * for the fit in the first place.
   *
   * It goes through {@link setZoom}, so the reader's place is anchored on the
   * viewport centre --- which is what a resize wants. A rotation and a restore
   * overwrite the scroll offset immediately afterwards with a place they have
   * computed themselves, so the anchoring is discarded there rather than
   * fighting them, and they need no separate path.
   */
  private applyFit(settle = false, page?: number): void {
    if (this.fit === "none") return;
    this.setZoom(this.zoomFor(this.fit, page), settle);
  }

  /**
   * The scroll offset, in CSS pixels down the document.
   *
   * A setter so that one row at a time holds wherever the offset is set: eight
   * places assign it directly to keep the reader's place through a zoom, a
   * rotation or a change of layout, and each would otherwise have to remember
   * to keep the view inside a row.
   */
  private get scrollTop(): number {
    return this.scrollY;
  }

  private set scrollTop(top: number) {
    if (this.scroller.spread.continuous) {
      this.scrollY = top;
      return;
    }
    const span = this.scroller.rowSpan(top);
    this.scrollY = Math.max(span.top, Math.min(top, span.bottom));
  }

  /**
   * Scrolls by `delta`; under one row at a time, within the row, and past its
   * end to the next row or the one before.
   *
   * A key moves to the next row at once (`now`). A wheel has to push past the
   * end by {@link ROW_CHANGE_PX} first, and a row change waits
   * {@link ROW_CHANGE_MS} after the last one: a trackpad's momentum sends a
   * stream of events after the finger has lifted, and without both it would
   * turn several pages for one swipe.
   */
  private scrollBy(delta: number, change: "now" | "pushed" = "pushed"): void {
    if (this.scroller.spread.continuous) {
      this.scrollTo(this.scrollTop + delta);
      return;
    }
    const span = this.scroller.rowSpan(this.scrollTop);
    const atEnd = delta > 0 ? this.scrollTop >= span.bottom : this.scrollTop <= span.top;
    if (!atEnd) {
      this.overscroll = 0;
      // Clamped to this row here: the setter would clamp to whichever row the
      // target lands in, and a long swipe would then jump rows.
      this.scrollTo(Math.max(span.top, Math.min(this.scrollTop + delta, span.bottom)));
      return;
    }
    this.overscroll += delta;
    const now = performance.now();
    const far = change === "now" || Math.abs(this.overscroll) >= ROW_CHANGE_PX;
    if (!far || (change === "pushed" && now - this.lastRowChange < ROW_CHANGE_MS)) return;
    this.overscroll = 0;
    this.lastRowChange = now;
    if (delta > 0) {
      this.nextPage();
    } else {
      // Backwards lands at the end of the row before, where reading it
      // backwards continues.
      this.previousPage();
      this.scrollTo(this.scroller.rowSpan(this.scrollTop).bottom);
    }
  }

  private scrollTo(top: number): void {
    const clamped = Math.max(0, Math.min(top, this.scroller.maxScroll));
    if (clamped === this.scrollTop) return;
    this.scrollTop = clamped;
    this.wake();
  }

  /**
   * Sets the zoom, keeping the point at the centre of the viewport fixed.
   *
   * Anchoring on the centre rather than the top is what makes a zoom step feel
   * like magnification instead of a jump: the scroll offset is in CSS pixels
   * and the whole document just changed length underneath it.
   */
  setZoom(zoom: number, settle = false): void {
    const next = clampZoom(zoom);
    if (next === this.zoom) return;

    this.keepCentre(() => {
      this.zoom = next;
      // `settle` is set by the two zooms that arrive as a stream of events rather
      // than as one: a trackpad pinch, which is a wheel event per frame, and a
      // window drag, which is a resize per frame. The zoom itself is applied at
      // once --- the geometry and the stretched placeholder follow the gesture ---
      // and only the sharp tiles wait, because rendering a screenful of them at a
      // scale the reader has already left is work nobody ever sees. See
      // `Scroller.quieten`.
      this.scroller.setZoom(next, settle ? ZOOM_SETTLE_MS : 0);
    });
  }

  /**
   * Draws the page again for another screen scale factor: the window moved to
   * another monitor, or the system's setting changed. Zoom and place stay.
   */
  private onScreenScale(scale: number): void {
    this.keepCentre(() => this.scroller.setDpr(scale));
    this.sizeOverlay();
  }

  /** Runs `relay`, which moves the pages, and puts what was mid-window back there. */
  private keepCentre(relay: () => void): void {
    const half = this.viewportSize().height / 2;
    const row = this.currentPage();
    const offset = this.scrollTop + half - this.scroller.pageTopOf(row);
    const continuous = this.scroller.spread.continuous;
    const rowHeight = this.scroller.pagePitchOf(row) - PAGE_GAP;
    const inGap = continuous && offset >= rowHeight;
    const inRow = offset / this.zoom;
    relay();
    const top = this.scroller.pageTopOf(row);
    // The gap below each row stays the same size in CSS pixels at every zoom.
    const scaled = inGap
      ? this.scroller.pagePitchOf(row) - PAGE_GAP + (offset - rowHeight)
      : inRow * this.zoom;
    const target = top + scaled - this.viewportSize().height / 2;
    this.scrollTop = continuous
      ? Math.max(0, Math.min(target, this.scroller.maxScroll))
      : Math.max(top, Math.min(target, this.scroller.rowSpan(top).bottom));
    this.wake();
  }

  /** Steps to the next zoom stop in `direction`. */
  zoomStep(direction: 1 | -1): void {
    const next = nextStop(this.zoom, direction);
    // At either end of the ladder there is no step to take, and pinning the fit
    // off for a keypress that changed nothing would silently stop the zoom
    // following the next resize.
    if (next === null) return;
    this.chooseZoom(next);
  }

  /** A reader's zoom command returns the wheel to scrolling within the current page or pair. */
  chooseZoom(level: number | Fitted, settle = false): void {
    const previous = this.zoom;
    const newFit = typeof level !== "number" && level !== this.fit;
    if (typeof level === "number") this.setZoomFixed(level, settle);
    else this.setFit(level);
    // A new fit may finish measuring content after the command returns.
    if (this.spread.wheelPages && (previous !== this.zoom || newFit)) {
      this.scroller.setSpread({ ...this.spread, wheelPages: false });
      this.overscroll = 0;
    }
  }

  /** Sets a zoom that stays put: the fit stops following the window. */
  setZoomFixed(zoom: number, settle = false): void {
    this.fit = "none";
    this.setZoom(zoom, settle);
    this.wake();
  }

  /**
   * Fits the page to the window, and keeps it fitted.
   *
   * One entry point for both fits rather than a method each, because the only
   * difference between them is which zoom {@link fitZoom} returns --- everything
   * about surviving a resize and a rotation is shared, and two copies of that
   * is how one of them ends up not surviving a rotation.
   */
  setFit(mode: Fitted): void {
    this.fit = mode;
    this.applyFit();
    // Fit content also moves the view onto the content, now and again once
    // every page of the row has been measured.
    if (mode === "content") {
      this.landOnContent();
      this.contentLanding = this.contentWaiting.length > 0;
    }
    this.wake();
  }

  /** Quarter-turns clockwise the view is currently rotated by. */
  get rotation(): number {
    return this.turns;
  }

  /** Whether the page's lightness is currently inverted. */
  get inverted(): boolean {
    return this.invert;
  }

  /**
   * Turns page inversion on or off.
   *
   * Nothing about the layout moves, so unlike a rotation there is no place to
   * preserve --- the reader stays exactly where they were and the pixels arrive
   * again in the other polarity. What they see meanwhile is the tier-1
   * placeholder, itself re-rendered inverted, which is the same degradation any
   * zoom or rotation already produces.
   */
  setInverted(invert: boolean): void {
    if (invert === this.invert) return;
    this.invert = invert;
    this.scroller.setInvert(invert);
    this.overlay.style.mixBlendMode = overlayBlend(invert);
    this.wake();
  }

  /** What the scroller composited into, for a check that must read pixels. */
  get compositedSurface(): HTMLCanvasElement | null {
    return this.scroller.compositedSurface;
  }

  /**
   * The overlay canvas, so a window check can read what a mark actually looks
   * like.
   *
   * **This exists because there was no check on the overlay at all, and the
   * defect that fact allowed was reported by a reader.** Every mark was filled
   * across its whole quad in one colour, so an underline and a strikeout both
   * appeared as a highlight while the document was open --- and the saved file
   * was correct the whole time, which made it the worse shape of wrong: the mark
   * changed under the reader when they saved and reopened it. `annot-probe`
   * measures the *file's* pixels and can say nothing about these.
   *
   * Separate from {@link compositedSurface}, which is the tile surface: the
   * marks are drawn on a canvas above it, and reading the wrong one would report
   * the page rather than what is over it.
   */
  get overlaySurface(): HTMLCanvasElement {
    return this.overlay;
  }

  /**
   * The size on screen of the page being read, as the scroller laid it out.
   *
   * The page being read, for the same reason {@link displayedPage} is: it is the
   * page a fit is computed against, so a check comparing the two has to be
   * looking at the same one. Identical on a uniform document.
   */
  get pageBoxCss(): { width: number; height: number } {
    return this.scroller.pageBoxCssOf(this.currentPage());
  }

  /** A page's size on screen, whichever page a caller means. */
  pageBoxCssOf(page: number): { width: number; height: number } {
    return this.scroller.pageBoxCssOf(page);
  }

  /**
   * CSS-pixel top of a page in the scrolled document.
   *
   * For the check harness, which asserts that the gap between two pages' tops is
   * the *first* page's own height. `goToPage` scrolls there and is not a
   * substitute: it clamps to `maxScroll`, so the last page's top is unreadable
   * through it on any document shorter than the window.
   */
  pageTopCss(page: number): number {
    return this.scroller.pageTopOf(page);
  }

  /**
   * Rotates the view by `delta` quarter-turns, keeping the reader on their page.
   *
   * A landscape page turned upright is a different length, so the scroll offset
   * that was three pages down is now somewhere else entirely --- and on a long
   * document "somewhere else" is far enough that the reader has simply lost
   * their place. The page is preserved rather than the offset, and the fraction
   * *through* that page with it, which is the closest thing to "the same place"
   * that survives a change of proportions.
   *
   * Rotating never touches the document. It is a property of the view, and the
   * page's own `/Rotate` is left exactly as the file has it --- changing that is
   * a page operation, and belongs with the ones that write.
   */
  rotateBy(delta: number): void {
    const next = quarterTurns(this.turns + delta);
    if (next === this.turns) return;

    const page = this.currentPage();
    const before = this.scroller.pagePitchOf(page);
    const through = before > 0 ? (this.scrollTop - this.scroller.pageTopOf(page)) / before : 0;

    this.applyTurns(next);
    // A rotation changes the page's aspect, so a view that was fitted is no
    // longer fitted to anything. Refitting is what makes the command feel like
    // turning a sheet of paper rather than cropping one --- and under fit-page
    // it is the difference between seeing the turned page and seeing a third of
    // it, since a landscape page fitted upright is far too tall.
    // The old scroll offset now points into a different layout. Keep fitting
    // the sheet captured before the turn, then restore its relative position.
    this.applyFit(false, page);

    this.scrollTop = Math.max(
      0,
      Math.min(
        this.scroller.pageTopOf(page) + through * this.scroller.pagePitchOf(page),
        this.scroller.maxScroll,
      ),
    );
    // The selection is a range of character indices and survives untouched: a
    // rotation is an isometry, so the same characters are still selected and
    // `runsFor` draws their highlight in the new orientation because the boxes
    // it reads have turned with the view.
    this.wake();
  }

  /**
   * Whether the document is being presented: a press turns the page. Set by
   * the window with the rest of presentation (`fullscreen.ts`).
   */
  setPresenting(presenting: boolean): void {
    this.presenting = presenting;
  }

  /**
   * Reads the colour around the pages again, after the window changed it ---
   * presentation shows the pages on black.
   */
  rereadSurround(): void {
    this.scroller.rereadSurround();
    this.wake();
  }

  /** How pages sit beside each other. */
  get spread(): Spread {
    return this.scroller.spread;
  }

  /**
   * Lays pages out one to a row, or two facing, keeping the reader on the page
   * they were reading and as far down it as they were.
   *
   * Refitted for {@link rotateBy}'s reason: a fit-width that fitted one page is
   * twice too wide for a row of two.
   */
  setSpread(spread: Spread): void {
    const page = this.currentPage();
    const before = this.scroller.pagePitchOf(page);
    const through = before > 0 ? (this.scrollTop - this.scroller.pageTopOf(page)) / before : 0;
    if (!this.scroller.setSpread(spread)) return;
    this.applyFit(false, page);
    this.lastWheelTime = -Infinity;
    this.scrollTop = Math.max(
      0,
      Math.min(
        this.scroller.pageTopOf(page) + through * this.scroller.pagePitchOf(page),
        this.scroller.maxScroll,
      ),
    );
    this.wake();
  }

  /**
   * Turns the view, and everything keyed to its orientation.
   *
   * Three consumers, and each is separately capable of being wrong while the
   * other two are right --- a scroller laying pages out upright inside a
   * correctly turned window, a text layer selecting the page's other axis. The
   * viewer check asserts all three.
   */
  private applyTurns(next: number): void {
    // The outline is drawn from a box in the page's points as the view was
    // turned when it was found; under another turn it outlines nothing there.
    this.endGraphic();
    this.turns = next;
    this.destinationGeometry++;
    this.text.setTurns(next);
    for (const other of this.otherText.values()) other.setTurns(next);
    this.scroller.setTurns(next);
  }

  /**
   * Turns one page of the *document*, which is what a save writes.
   *
   * Distinct from {@link rotateBy} in the only way that matters: that one
   * changes how the whole document is looked at and writes nothing, and this one
   * changes one page and makes the document differ from the file on disk. They
   * compose --- a page turned by an edit inside a view turned by the reader is
   * turned by the sum, and the scroller and the text layer are handed the same
   * number so they cannot disagree about which.
   *
   * The model is the authority: this is told what a page's turn *is*, never by
   * how much to change it, because the arithmetic belongs to the journal that
   * has to replay it. `App.svelte` calls the backend and hands the answer here.
   *
   * Re-anchors like {@link rotateBy}, and for the same reason --- a turned page
   * is a different height, so everything below it has moved and a reader left at
   * the same offset is looking somewhere else. Refits for the same reason too:
   * under fit-page a page that has just become landscape is otherwise shown at a
   * scale chosen for the portrait one.
   */
  setPageTurns(page: number, turns: number): void {
    if (page < 0 || page >= this.opts.pageCount) return;
    if (this.scroller.pageExtraTurns(page) === quarterTurns(turns)) return;

    const anchor = this.currentPage();
    const before = this.scroller.pagePitchOf(anchor);
    const through = before > 0 ? (this.scrollTop - this.scroller.pageTopOf(anchor)) / before : 0;

    // The text cache is keyed by the page of the file; the scroller by the slot.
    // Both are told the same number of turns, which is what stops the tiles and
    // the caret disagreeing about which way a page is facing.
    const at = this.textAt(page);
    if (at) at.cache.setPageTurns(at.placement, turns);
    this.scroller.setPageTurns(page, turns);
    this.destinationGeometry++;
    this.opts.onPageGeometryChanged?.(page);
    // Earlier sheets can have changed height underneath the old scroll offset.
    this.applyFit(false, anchor);

    this.scrollTop = Math.max(
      0,
      Math.min(
        this.scroller.pageTopOf(anchor) + through * this.scroller.pagePitchOf(anchor),
        this.scroller.maxScroll,
      ),
    );
    this.wake();
  }

  /** Quarter-turns an edit has applied to a page, 0 to 3. For the checks. */
  pageExtraTurns(page: number): number {
    return this.scroller.pageExtraTurns(page);
  }

  /**
   * The working document's pages, in slot order. For the check harness.
   *
   * A copy, so that a caller building the next order out of this one --- which is
   * what a check does --- cannot edit the map in place and leave the viewer
   * believing it has already applied it.
   */
  get pageOrder(): PageView[] {
    return [...this.pages.pages];
  }

  /**
   * Takes the working document's pages, whatever changed about them.
   *
   * The single entry point for an edit reaching the viewer: `App.svelte` calls
   * the backend and hands the whole answer here, exactly as {@link setPageTurns}
   * is handed a turn rather than a delta. Nothing here computes what the next
   * order should be.
   *
   * **Two paths, and the branch is the order rather than the turns.** A document
   * whose pages are the same pages in the same slots has at most had some of them
   * turned, and a turn is a change the layout absorbs in place while keeping the
   * reader where they were --- that is {@link setPageTurns}, which is left to do
   * it. A document whose *order* moved has invalidated everything keyed by a
   * slot: the tiles, the placeholders, the links, the hits, the selection. That
   * is the second path, and it is deliberately blunt.
   *
   * Returns whether the *order* moved, which is what tells the caller that
   * everything else it holds about pages --- the links, the comments, the
   * outline, the page strip --- has to be translated again. Answered here rather
   * than compared again by the caller, so there is one definition of "the pages
   * moved" and not two: a comparison of page *counts* is the same answer today
   * and stops being one the moment a page can be reordered.
   */
  setPages(views: readonly PageView[]): boolean {
    const before = this.pages;
    const after = new PageMap(views);
    this.pages = after;
    // A selected graphic is held by slot, and a slot is not a name for a page.
    this.endGraphic();
    // The marks have not changed and every one of them may have moved: the
    // index is by slot, and a deletion renumbers every slot after the gap.
    this.markIndex = null;

    if (before.sameOrder(after)) {
      // The crops, which a crop changes without moving a page; the scroller
      // renders under them.
      this.scroller.adoptViews(views);
      void this.adoptCrops(after);
      // Every slot, not the ones that differ: `setPageTurns` returns early for a
      // page whose turn has not moved, so the comparison it would take to avoid
      // the call is the comparison it already does.
      for (let slot = 0; slot < after.length; slot++) {
        this.setPageTurns(slot, after.turnsOf(slot));
      }
      return false;
    }

    // Where the reader is, by identity rather than by slot --- the whole point
    // of this path is that slots have moved. A reader standing on the page that
    // was just deleted has nowhere to be put back to, so they stay at the slot
    // number they were on, which now holds the page that followed it. That is
    // what a reader who deletes the page they are looking at expects to see.
    const wasAt = this.currentPage();

    this.opts.pageCount = after.length;
    this.scroller.setPages([...views]);
    for (const [slot, view] of views.entries()) {
      const at = this.textAt(slot);
      at?.cache.setPageTurns(at.placement, view.turns);
    }
    void this.adoptCrops(after);
    this.a11y.setPages(after.length);
    this.searcher.setPages(after.length);

    // Keyed by a slot, and every slot after the change holds a different page.
    // A selection left alone would highlight a run of characters on a page
    // nobody selected; the ring and the open note would point at pages that have
    // moved out from under them.
    this.clearSelection();
    this.clearLinkFocus();
    this.closeComment();
    this.turnedLinks = null;
    // A drag under way is measured against a slot too, and its release would
    // commit on whatever page now holds that slot: a page deleted under a
    // redaction drag would have the region marked on the page after it. The
    // gesture is cancelled, never committed, by the same door `pointercancel`
    // uses, so what each tool does with a cancelled drag is decided in one
    // place. The selection's own drag ends with the selection, above.
    this.cropDrag.cancel();
    this.drawDrag.cancel();
    this.measureDrag.cancel();
    this.moveDrag.cancel();
    // Saved jumps name slots in the previous page order.
    this.history.clear();
    this.opts.onNavigate?.();
    // A search confined to a selection is confined to slots too, and the
    // selection it was a snapshot of has just gone. Dropped rather than
    // followed: `Search.setPages` has the reason, and the two copies go
    // together so that the button and the next scan cannot disagree.
    this.searchScope = null;

    // Two things a reader has made and not yet handed over are kept under a
    // slot as well, and they are followed rather than dropped: the strokes are
    // still on the page they were drawn on, and the picked marks are still
    // picked. Only when that page is the one that went is there nothing left to
    // follow. {@link finishDrawing} reads the slot to name the page by id, and
    // a press with Shift compares it, so an old number in either is another
    // page's.
    const drawing = this.inking;
    if (drawing) {
      const slot = after.slotFrom(before, drawing.slot);
      if (slot === undefined) this.inking = null;
      else drawing.slot = slot;
    }
    const picked = this.arranging.count;
    this.arranging.repage((slot) => after.slotFrom(before, slot));
    if (this.arranging.count !== picked)
      this.opts.onPicked?.(this.arranging.count, this.morePickable());

    // The slot the page the reader was on has moved to, or --- if that is the
    // page they just deleted --- the slot number they were on, which now holds
    // whatever followed it.
    const landing = after.slotFrom(before, wasAt) ?? Math.min(wasAt, Math.max(0, after.length - 1));
    this.applyFit(false, landing);
    this.scrollTop = Math.max(
      0,
      Math.min(this.scroller.pageTopOf(landing), this.scroller.maxScroll),
    );
    this.wake();
    return true;
  }

  /** What the zoom is following, if anything. */
  get fitMode(): FitMode {
    return this.fit;
  }

  /**
   * Puts the view back where a previous session left it.
   *
   * Order is the whole of it. A rotation changes a page's proportions and a
   * zoom changes how long the document is, so both have to land before the
   * scroll offset is computed --- the same offset means a different place after
   * either. `rotateBy` solves the opposite problem, preserving a reader's place
   * *across* a turn; here there is no place to preserve yet.
   *
   * The offset is applied only to an upright view, for the reason `position`
   * records: a rotated view reports no offset because the axis it would be
   * measured down is not the one being scrolled, so there is nothing to restore
   * and landing on the page is the honest interpretation.
   *
   * The sideways pan goes last, after the fit has settled the zoom it is
   * scaled by. It is in points so a window that refits to another zoom keeps
   * the same part of the page in view. The scroller keeps it unclamped, so a
   * pan given while the page widths are still estimates applies once they
   * are known instead of being cut to the estimate's bound.
   */
  restore(place: {
    page: number;
    top_pt: number;
    zoom: number;
    fit: FitMode;
    turns: number;
    spread?: Spread;
    left_pt?: number;
  }): void {
    const page = Math.max(0, Math.min(place.page, this.opts.pageCount - 1));
    this.applyTurns(quarterTurns(place.turns));
    this.scroller.setSpread(place.spread ?? SINGLE);

    this.fit = place.fit;
    const offset = this.scroller.effectiveTurns(page) === 0 ? Math.max(0, place.top_pt) : 0;
    // First locate the remembered viewport. The anchor at its top can belong
    // to the previous page; fitting that page would choose the wrong sheet.
    // Then recompute the fit for this window and replay the absolute point.
    this.setZoom(place.zoom);
    this.scrollTo(this.scroller.pageTopOf(page) + this.restoredOffset(page, offset));
    this.applyFit();
    this.scrollTo(this.scroller.pageTopOf(page) + this.restoredOffset(page, offset));
    this.scroller.setPan(Math.max(0, place.left_pt ?? 0) * this.zoom);
    this.rememberRestoredPoint(page, offset);
    if (this.restoredPoint) {
      for (const member of this.scroller.rowOf(page)) this.requestText(member);
    }
    this.wake();
  }

  private knowsRow(page: number): boolean {
    return this.scroller.rowOf(page).every((member) => this.scroller.knowsPageSize(member));
  }

  private restoredOffset(page: number, top: number): number {
    const offset = top * this.zoom;
    if (!this.knowsRow(page)) return offset;
    return Math.min(offset, Math.max(0, this.scroller.pagePitchOf(page) - 1));
  }

  private rememberRestoredPoint(page: number, top: number): void {
    this.restoredPoint = this.knowsRow(page)
      ? null
      : {
          page,
          top,
          scroll: this.scrollTop,
          zoom: this.zoom,
          fit: this.fit,
          turns: this.scroller.effectiveTurns(page),
          pages: this.pages,
        };
  }

  /**
   * Where the top of the viewport is: a page, and points down it.
   *
   * The *top* edge rather than the middle, which is what `currentPage` uses.
   * They answer different questions: "which page am I on" is about what fills
   * the screen, and "which section am I in" is about the heading above me,
   * which sits at the top.
   *
   * History and session entries store an upright offset. For a page rotated
   * by the user or the view they record the page alone. The sidebar receives
   * the live displayed offset and projects its destinations into that frame.
   */
  get position(): { page: number; top: number } {
    const page = this.scroller.pageAt(this.scrollTop);
    if (this.scroller.effectiveTurns(page) !== 0) return { page, top: 0 };
    const top = (this.scrollTop - this.scroller.pageTopOf(page)) / this.zoom;
    return { page, top: Math.max(0, top) };
  }

  /** Link and mark walks keep their rectangles in the original file coordinates. */
  private get walkPosition(): { page: number; top: number } {
    const { page, top } = this.position;
    return {
      page,
      top: this.scroller.effectiveTurns(page) === 0 ? top + this.cropAt(page).top : top,
    };
  }

  /** Project a destination from the file's displayed page into the live crop and turn. */
  fileDestinationTop(page: number, top: number | null, edges?: DestinationEdges): number | null {
    const id = this.pages.idOf(page);
    const pendingCrop = id === undefined ? undefined : this.crops.get(id);
    const turns = this.scroller.effectiveTurns(page);
    if (!pendingCrop && !edges && turns === 0) return top;
    const crop = pendingCrop ?? (edges ? uncropped(edges.width, edges.height) : this.cropAt(page));
    const left = edges?.left ?? null,
      right = edges?.right ?? null;
    const bottom = edges ? edges.bottom : top;
    let offset: number | null;
    switch (turns) {
      case 1:
        offset = left === null ? null : left - crop.left;
        break;
      case 2:
        offset = bottom === null ? null : crop.height_pt - (bottom - crop.top);
        break;
      case 3:
        offset = right === null ? null : crop.width_pt - (right - crop.left);
        break;
      default:
        offset = top === null ? null : top - crop.top;
    }
    if (offset === null) return null;
    return Math.max(0, Math.min(offset, turns % 2 ? crop.width_pt : crop.height_pt));
  }

  goToFileDestination(page: number, top: number | null, edges?: DestinationEdges): void {
    this.scrollToDestination(page, this.fileDestinationTop(page, top, edges));
  }

  /** Jump to a page and an optional upright offset. */
  goToDestination(page: number, top: number | null): void {
    const clamped = Math.max(0, Math.min(page, this.opts.pageCount - 1));
    const offset = this.scroller.effectiveTurns(clamped) === 0 ? top : null;
    this.scrollToDestination(clamped, offset);
  }

  /** Jump to a displayed offset and remember the previous position for Back. */
  private scrollToDestination(page: number, top: number | null): void {
    if (!this.replaying) {
      this.history.push(this.position);
      // **Announced here for the reason the push itself is here.** Back has
      // somewhere to go now that it did not a moment ago, and a caller telling
      // the window about that is a rule somebody has to keep following --- the
      // fifth caller is the one that forgets, which is the argument the
      // paragraph above already makes about recording the jump at all. Until
      // 2026-08-23 only `followLink` announced it, so a jump from the outline,
      // a search result or a comment left Back greyed in the menu bar with
      // somewhere to go.
      this.opts.onNavigate?.();
    }
    const clamped = Math.max(0, Math.min(page, this.opts.pageCount - 1));
    const base = this.scroller.pageTopOf(clamped);
    const offset = top ?? 0;
    // A little air above, for the same reason `goToMatch` leaves a third of a
    // screen: a heading flush against the top edge reads as cut off.
    //
    // **Never past the page's own top**, which is not a rounding nicety. The
    // margin is meant to reveal what sits above the heading; when the heading
    // *is* the top of the page there is nothing above it, and 6 pt of the
    // *previous* page is what gets revealed instead. `position` then reports
    // that previous page, and `currentId` drops any entry whose page is past
    // the reader before {@link REACHED_TOLERANCE_PT} is ever consulted --- so
    // clicking an entry highlights a different entry, which is the bug that
    // tolerance was added to fix and could only fix within a page.
    //
    // Found by `viewer_check.py` on `links.pdf`, whose outline is deliberately
    // not in page order: jumping to "Chapter two" (`/Fit`, page 5) highlighted
    // "Named, flat" on page 4. Every `/Fit` and `/FitB` destination has this
    // shape, and so does every destination on a rotated view, where the offset
    // is zero by construction.
    const air = Math.max(0, offset - DESTINATION_MARGIN_PT);
    this.scrollTo(base + air * this.zoom);
  }

  /** Scrolls so page `page` (zero-based) starts at the top of the viewport. */
  goToPage(page: number): void {
    const clamped = Math.max(0, Math.min(page, this.opts.pageCount - 1));
    this.scrollTo(this.scroller.pageTopOf(clamped));
  }

  /**
   * Logical page progress at the top of the view. A paired row spans two pages
   * of progress, with the second starting halfway down the row. A cover or an
   * unpaired last page spans one.
   *
   * {@link position} answers in points down the page, which is what a place in
   * a file is remembered by. This is what a second viewer beside this one is
   * kept in step by (`syncscroll.ts`): a share of a page means the same thing
   * at another zoom and on a page of another size, and points do not.
   */
  get reading(): { page: number; fraction: number } {
    const page = this.scroller.pageAt(this.scrollTop);
    const pitch = this.scroller.pagePitchOf(page);
    if (pitch <= 0) return { page, fraction: 0 };
    const down = (this.scrollTop - this.scroller.pageTopOf(page)) / pitch;
    const rowFraction = Math.min(1, Math.max(0, down));
    if (this.scroller.spread.columns === 1) return { page, fraction: rowFraction };
    const progress = rowFraction * this.scroller.rowOf(page).length;
    const whole = Math.floor(progress);
    return { page: page + whole, fraction: progress - whole };
  }

  /**
   * Moves to a {@link reading} and draws it before returning.
   *
   * For a viewer led by another one. Three things differ from every other
   * way of moving. Nothing is recorded for Back, since the reader did not go
   * anywhere in this document. No margin is left above the place. And the
   * frame is drawn here, not at the next animation frame: this is called from
   * inside the leading viewer's own frame, and a follower that drew one frame
   * later would trail it by that frame for as long as the reader scrolled.
   *
   * A page past the last one is the end of the document.
   */
  followTo(page: number, fraction: number): void {
    if (this.life.ended) return;
    const at = Math.max(0, Math.floor(page));
    const pitch = this.scroller.pagePitchOf(at);
    let through = Math.min(1, Math.max(0, fraction));
    if (this.scroller.spread.columns === 2 && this.scroller.knowsPage(at)) {
      const row = this.scroller.rowOf(at);
      through = ((at === row[1] ? 1 : 0) + through) / row.length;
    }
    const top = this.scroller.knowsPage(at)
      ? this.scroller.pageTopOf(at) + through * pitch
      : this.scroller.maxScroll;
    const before = this.scrollTop;
    this.scrollTo(top);
    if (this.scrollTop === before) return;
    cancelAnimationFrame(this.frameHandle);
    this.running = true;
    this.tick();
  }

  /** Scrolls to the very top of the document. */
  goToStart(): void {
    this.scrollTo(0);
  }

  /**
   * Scrolls to the very bottom.
   *
   * The end of the document, not the top of the last page: on a document whose
   * last page is taller than the window those are different places, and End is
   * expected to reach the end.
   */
  goToEnd(): void {
    this.scrollTo(this.scroller.maxScroll);
  }

  /** Scrolls to the top of the next page. */
  nextPage(): void {
    // By row: under facing pages the next page is often beside this one, at
    // the same height, and going to it would not move the view.
    const row = this.scroller.rowOf(this.currentPage());
    this.goToPage((row[row.length - 1] ?? 0) + 1);
  }

  /**
   * Scrolls to the top of the previous page, or the previous row of two: the
   * current page is the first of its row, so the page before it is in the row
   * above, and any page of a row scrolls to that row's top.
   */
  previousPage(): void {
    this.goToPage(this.currentPage() - 1);
  }

  private onResize(): void {
    // Identify the row while both the viewport and its row slots still have
    // their old geometry. A larger midpoint can already lie on the next row.
    const row = this.currentPage();
    if (this.scroller.spread.continuous) {
      // A monitor change can deliver width and height in different frames.
      // Anchor before either changes, even when only the height changes.
      if (this.scrollTop === 0) {
        this.resizeSurface(row);
        this.scrollTo(0);
      } else {
        this.keepCentre(() => this.resizeSurface(row));
      }
      return;
    }
    const down = (this.scrollTop - this.scroller.pageTopOf(row)) / this.zoom;
    this.resizeSurface(row);
    const top = this.scroller.pageTopOf(row);
    this.scrollTo(Math.min(top + down * this.zoom, this.scroller.rowSpan(top).bottom));
  }

  private resizeSurface(row: number): void {
    // The one place the element is measured on purpose: this is the event that
    // says the answer has changed, and everything else reads what is left here.
    this.viewport = this.measureViewport();
    const viewport = this.viewport;
    // Under one row at a time each row's slot is the window's height, so a
    // resize moves every row; the reader stays on theirs.
    this.scroller.resize(viewport);
    this.sizeOverlay();
    // A window drag delivers one of these per frame, so the fit it recomputes is
    // the same stream of zooms a pinch is --- see {@link setZoom}.
    this.applyFit(true, row);
    this.wake();
  }

  private readonly onWheel = (event: WheelEvent): void => {
    // The webview would otherwise rubber-band the whole page around a surface
    // that does its own scrolling.
    event.preventDefault();

    // A trackpad pinch arrives as a wheel event with `ctrlKey` set --- there is
    // no separate gesture event here --- and Cmd-wheel is the mouse equivalent.
    if (event.ctrlKey || event.metaKey) {
      this.chooseZoom(this.zoom * Math.exp(-event.deltaY / 300), true);
      return;
    }

    const unit = (page: number): number =>
      event.deltaMode === 1 ? LINE_HEIGHT : event.deltaMode === 2 ? page : 1;
    const { width, height } = this.viewportSize();
    // Sideways: a trackpad swipe and a tilt wheel arrive as `deltaX`, and so
    // does Shift with an ordinary wheel wherever the platform turns it round
    // (macOS, and Chromium on Windows). Where it does not, Shift arrives with a
    // `deltaY` alone and is turned round here, which is what a reader holding
    // Shift is asking for. Until 2026-10-15 `deltaX` was dropped, so past
    // fit-width only the middle button reached the right-hand side of a page.
    const turned = event.shiftKey && event.deltaX === 0;
    const across = turned ? event.deltaY : event.deltaX;
    if (across !== 0) this.panBy(across * unit(width));
    if (turned || !event.deltaY) return;
    if (!this.scroller.spread.wheelPages) {
      this.scrollBy(event.deltaY * unit(height));
      return;
    }
    if (event.shiftKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
    // Line/page deltas are discrete. Pixel events also carry trackpad momentum,
    // so only the start of a burst (or a reversal) turns the page.
    const now = performance.now();
    const direction = Math.sign(event.deltaY);
    const turn =
      event.deltaMode !== 0 ||
      direction !== this.lastWheelDirection ||
      now - this.lastWheelTime >= WHEEL_GESTURE_GAP_MS;
    this.lastWheelDirection = direction;
    this.lastWheelTime = now;
    if (turn) {
      if (direction > 0) this.nextPage();
      else this.previousPage();
    }
  };

  /**
   * How far the view is moved right over the pages, in points: the sideways
   * half of a place, which {@link restore} takes back as `left_pt`.
   */
  get panPt(): number {
    return this.zoom > 0 ? this.scroller.pan / this.zoom : 0;
  }

  /** Moves the view sideways over the pages; nothing happens at fit width. */
  private panBy(delta: number): void {
    if (this.scroller.setPan(this.scroller.pan + delta)) this.wake();
  }

  /**
   * The surface's key handling.
   *
   * Advertised bindings are matched through `keys.ts`, which is the same table
   * the palette renders its labels from --- so a label can no longer teach a
   * chord this handler does not accept. It also tests the modifiers in *both*
   * directions, which the hand-written chain did not: `event.key === "p"` had no
   * accelerator test and sat after the ⌘-guarded arms, so ⌘P printed the
   * document and turned the page back at the same time.
   *
   * The scrolling keys below stay literal. They are not commands, the palette
   * does not list them, and there is no label for them to disagree with.
   */
  private readonly onKeyDown = (event: KeyboardEvent): void => {
    // Nothing below is meant for a reader who is typing, and since 2026-08-18
    // there is a text field inside this root: the note on a mark. Before this
    // guard, typing "n" into a note turned the page under the box, "p" turned it
    // back, Home jumped to the start and the space bar scrolled --- and ⌘R
    // rotated the view while ⌘C overwrote what the reader had just copied out of
    // the field. All of it measured, none of it visible in `git status`, because
    // this handler predates the only text field it can ever see.
    //
    // *Everything* rather than the literal keys alone. `appcommands.ts` guards
    // ⌘Z and ⌘⇧Z only, and its reasoning is right for the window: the chords it
    // holds are ones no text field claims, so taking them from the find bar is
    // what a reader wants. This handler holds the opposite half --- `n`, `p`,
    // Space, Home, End, the arrows --- plus ⌘A and ⌘C, which mean *this field*
    // when a field has the keyboard.
    if (inTextField(event) || nativeCopy(event)) return;
    // Let the browser turn native button activation into a click.
    if (
      (event.key === "Enter" || event.key === " ") &&
      (event.target as Element | null)?.closest?.("button")
    )
      return;

    const screen = this.viewportSize().height * PAGE_OVERLAP;

    if (matches("view.zoomIn", event)) {
      this.zoomStep(1);
    } else if (matches("view.zoomOut", event)) {
      this.zoomStep(-1);
    } else if (matches("view.fitWidth", event)) {
      this.chooseZoom("width");
    } else if (matches("view.fitPage", event)) {
      this.chooseZoom("page");
    } else if (matches("view.actualSize", event)) {
      this.chooseZoom(1);
    } else if (matches("view.rotateClockwise", event)) {
      // Preview's bindings. Acrobat puts these on Shift-Cmd-+/-, which on this
      // keyboard is the same `key` as Cmd-+ and would collide with zoom.
      this.rotateBy(1);
    } else if (matches("view.rotateCounterClockwise", event)) {
      this.rotateBy(-1);
    } else if (matches("edit.copy", event)) {
      this.copy();
    } else if (matches("edit.selectAll", event)) {
      this.selectPage();
    } else if (matches("find.previous", event)) {
      this.prevMatch();
    } else if (matches("find.next", event)) {
      this.nextMatch();
    } else if (event.key === "Enter" && this.drawArmed === "note") {
      // **The comment tool's keyboard route, and it is not a convenience.** The
      // tool is armed by a command a reader can reach from the palette and the
      // menu bar with no pointer at all, and its gesture is a press on the page
      // --- so without this, choosing *Add comment* from the keyboard arms a
      // mode the keyboard cannot finish. Enter places it where {@link commentAt}
      // puts a comment nobody pointed at: the top-left of what is on screen.
      //
      // Above the ink arm rather than below it, and the two cannot both be
      // live: `armDraw` is what arms a drawing kind, and it is `inking`'s own
      // finisher that puts the tool away. The order is stated for the reason the Escape
      // ladder below states its own --- it costs a comparison and stays right if
      // that ever changes.
      this.placeComment();
    } else if (event.key === "Enter" && this.inking) {
      // **First on the Enter ladder, and unlike the Escape one this ordering is
      // load-bearing.** A drawing in progress cannot co-exist with an open note
      // --- `armDraw` closes one and a press with a tool armed cannot open one
      // --- but it very much can co-exist with a *focused link*, which the
      // keyboard walk leaves behind and which `armDraw` does not clear. Below
      // that arm, Enter on a document with a link focused would follow the link
      // and strand the drawing.
      this.finishDrawing();
    } else if (event.key === "Enter" && this.markNote.openId !== null) {
      // Before the link arm, on the ladder Escape already uses here: the
      // innermost thing wins, and a note the walk just opened is inside a link
      // that was focused before it. This is how a reader who walked to a mark
      // starts typing --- the walk deliberately left the keyboard on the page so
      // that the next press would step again.
      event.preventDefault();
      this.markNote.focusField();
    } else if (event.key === "Enter" && this.focusedLink) {
      // Only with a link focused, so Enter is not swallowed on every other
      // document --- an unhandled key falls through to the window, and taking
      // it here unconditionally would be a viewer that eats a keystroke it does
      // nothing with.
      this.followFocusedLink();
    } else if (matches("nav.nextLink", event)) {
      this.stepLink(1);
    } else if (matches("nav.previousLink", event)) {
      this.stepLink(-1);
    } else if (matches("nav.nextMark", event)) {
      this.stepMark(1);
    } else if (matches("nav.previousMark", event)) {
      this.stepMark(-1);
    } else if (matches("edit.clearSelection", event)) {
      // Escape, and the innermost thing it can dismiss goes first. A reader
      // with a note open, a link focused and a selection presses it three
      // times, which is the order every application uses --- dismissing them
      // together would lose two things they were not asking about.
      //
      // **An armed tool goes first, and that ordering is defensive rather than
      // load-bearing --- which is worth saying, because the comment here first
      // claimed the opposite.** It said a note open alongside an armed tool
      // would otherwise take the first Escape. That state cannot arise:
      // `armDraw` closes both boxes, and a press with a tool armed is
      // intercepted before anything can open one. A mutation written to swap
      // these two survived, and it survived because there is no reachable input
      // that tells them apart.
      //
      // Kept in this order anyway. It costs a comparison, it is the order that
      // stays correct if a later change *does* make the two co-exist, and the
      // alternative is a reader stuck in a mode --- which is the one failure the
      // one-shot design exists to rule out.
      // The eraser is covered here too. It stays armed between sweeps, so it is
      // a mode a reader can be in with nothing on screen but the cursor --- the
      // exact state Escape exists for, and the one a guard listing only the
      // pen's fields left them stuck in. It is covered by construction now
      // rather than by being remembered: every tool is one field.
      if (this.moving) {
        // **First, and this one *is* load-bearing where the ordering below is
        // defensive.** A move is live only while the pointer is down and a note
        // box is open on the mark being dragged, so Escape during a move can
        // genuinely reach two things --- and the mark springing back to where it
        // was is what the reader pressed it for.
        this.moveDrag.cancel();
        // **The first term below is not a list of tools any more.** This was one
        // arm per field --- the pen, the crop, the redaction, the eraser --- and
        // every tool added had to be remembered here, with the reader left stuck
        // in the one that was forgotten. `kind` covers all of them because they
        // are one field.
        //
        // The four gestures are asked about separately because a drag outlives
        // its arming: a tool armed mid-drag by a command from the palette
        // replaces the one the hand is using, and the strokes, the sweep or the
        // half-dragged rectangle are still on screen with a *different* tool
        // named in `kind`. Escape has to reach those too.
        //
        // Written flat, with no comment between the operands: a comment inside a
        // condition makes any pair of its terms a search string no mutation can
        // aim at.
      } else if (
        this.tool.kind !== "none" ||
        this.drawing ||
        this.inking ||
        this.doomed ||
        this.cropDrawing
      ) {
        this.cancelDraw();
      } else if (this.notes.openId !== null) this.closeFrontComment();
      else if (this.markNote.openId !== null) this.closeMark();
      else if (this.focusedLink) this.clearLinkFocus();
      else if (this.selection) this.clearSelection();
      else if (this.graphic) this.clearGraphic();
      else if (this.sourceBoxes) this.clearSourceBoxes();
      // With nothing to dismiss the key is the window's, which leaves full
      // screen and presentation with it.
      else return;
    } else if (matches("nav.nextPage", event)) {
      this.nextPage();
    } else if (matches("nav.previousPage", event)) {
      this.previousPage();
    } else if (matches("nav.firstPage", event)) {
      this.goToStart();
    } else if (matches("nav.lastPage", event)) {
      this.goToEnd();
    } else if (this.arranging.count > 0 && (event.key === "Delete" || event.key === "Backspace")) {
      // With rectangles picked and no note open to type in, the two keys
      // that delete take them off the page.
      this.removeMarks();
    } else if (
      this.arranging.count > 0 &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey &&
      event.key in NUDGES
    ) {
      // With rectangles picked the arrows move them: a point at a time, or
      // ten with Shift. Taken even at the page's edge, where nothing moves,
      // so the page does not scroll out from under a reader lining things up.
      const [x, y] = NUDGES[event.key as keyof typeof NUDGES];
      const step = event.shiftKey ? NUDGE_FAR : 1;
      this.nudgePicked(x * step, y * step);
    } else if (event.key === "ArrowDown" || bareLetter(event, "j")) {
      // `j` and `k` are SumatraPDF's and vi's line keys, by position as well
      // as by character, for the two keyboards `Binding.code` names.
      this.scrollBy(ARROW_STEP, "now");
    } else if (event.key === "ArrowUp" || bareLetter(event, "k")) {
      this.scrollBy(-ARROW_STEP, "now");
    } else if (event.key === "ArrowRight") {
      this.panBy(ARROW_STEP);
    } else if (event.key === "ArrowLeft") {
      this.panBy(-ARROW_STEP);
    } else if (event.key === "PageDown" || event.key === " ") {
      this.scrollBy(event.shiftKey ? -screen : screen, "now");
    } else if (event.key === "PageUp") {
      this.scrollBy(-screen, "now");
    } else {
      return;
    }
    event.preventDefault();
  };

  // --- Text selection ------------------------------------------------------

  private sizeOverlay(): void {
    const { width, height } = this.viewportSize();
    const dpr = window.devicePixelRatio || 1;
    this.overlay.width = Math.round(width * dpr);
    this.overlay.height = Math.round(height * dpr);
    this.overlay.style.width = `${width}px`;
    this.overlay.style.height = `${height}px`;
  }

  /** Characters selected, or 0. Cheap enough to compute every frame. */
  private selectedCount(): number {
    if (!this.selection) return 0;
    let total = 0;
    for (const page of this.selection.pages()) {
      const range = this.selection.rangeOn(page);
      const text = range && this.textOn(page);
      if (!range || !text) continue;
      total += Math.min(range.to, text.codes.length) - range.from;
    }
    return Math.max(0, total);
  }

  /**
   * Where a point in a page lands in the window, in CSS pixels from its corner.
   *
   * The inverse of what {@link caretFrom} does with a pointer event, and it
   * exists for the check harness: a check that wants to drag across a *specific*
   * part of a page has to know where that part is on screen, and picking a fixed
   * screen row instead makes the check a statement about the fixture's margins.
   */
  screenPoint(page: number, x: number, y: number): { x: number; y: number } {
    const origin = this.scroller.pageOrigin(page);
    return {
      x: origin.left + x * this.zoom,
      y: origin.top + y * this.zoom - this.scrollTop,
    };
  }

  // --- Comments ------------------------------------------------------------

  /**
   * Replaces the comments the page knows about.
   *
   * The marks themselves are painted by PDFium inside the tiles, so this adds
   * no drawing at all --- what it adds is the ability to press one, and the note
   * that opens when a reader does.
   */
  setComments(items: readonly Comment[]): void {
    this.commentItems = items;
    for (const note of [...this.notes.open]) {
      const id = note.openId;
      if (id === null) continue;
      const open = items.find((item) => item.id === id);
      if (open) {
        if (!note.editing) note.show(open, this.repliesTo(id), this.anchorFor(open), false);
        continue;
      }
      // The open note is not in the new list --- a different document, or a
      // reload. Closing it is the only honest option: leaving it up would
      // attribute somebody's words to a page that does not have them.
      //
      // **Without committing**, which is `markpopup.ts`'s rule for a mark that
      // has gone: the comment this popup was editing is not in the document any
      // more, so sending its text would name an object the reader is no longer
      // looking at. The reader loses what they typed, and that is the smaller
      // harm --- the alternative writes it somewhere they did not mean.
      this.notes.close(note, false);
    }
  }

  /**
   * Replaces the links the page knows about.
   *
   * Like {@link setComments} this adds no drawing: a link's underline or box is
   * whatever the producer put in the page, and PDFium already paints it. What
   * this adds is the ability to follow one, and the pointer that says you can.
   */
  setLinks(items: readonly Link[]): void {
    this.sourceLinks = items;
    this.refreshLinks();
  }

  /** Rebuild pointer, keyboard and accessible regions after a scan or crop. */
  private refreshLinks(cropChanged = false): void {
    const items: Link[] = [];
    for (const link of this.sourceLinks) {
      const id = this.pages.idOf(link.page);
      const crop = id === undefined ? undefined : this.crops.get(id);
      const visible = crop
        ? clippedLink(link, [
            crop.left,
            crop.top,
            crop.left + crop.width_pt,
            crop.top + crop.height_pt,
          ])
        : link.quads?.length
          ? clippedLink(link, link.rect)
          : link;
      if (visible) items.push(visible);
    }
    this.linkItems = items;
    this.linkWalk = orderedLinks(items);
    this.turnedLinks = null;
    const focused = this.focusedLink;
    if (focused) {
      const current = items.find(
        (link) =>
          link.id === focused.id &&
          link.page === focused.page &&
          (cropChanged || link.rect.every((v, i) => v === focused.rect[i])) &&
          JSON.stringify(link.target) === JSON.stringify(focused.target),
      );
      if (current) {
        this.focusedLink = current;
        this.placeRing();
      } else this.clearLinkFocus();
    }
    // The accessibility tree too, and this is the half a sighted reader never
    // sees: without it a table of contents is announced as ordinary prose, with
    // nothing for a screen reader to tell one from the other.
    this.a11y.setLinks(items);
    // The outline can supply printed labels after the last frame. Refresh the
    // current announcement alongside the page names rebuilt above.
    this.a11y.announce(this.currentPage());
  }

  /**
   * The cursor the surface is currently showing. For the check harness.
   *
   * Read back off the element rather than off {@link overLink}, which is this
   * class's own belief: a check that asked the viewer what it thinks it did
   * could not see the style write failing.
   */
  get cursorName(): string {
    return this.surfaceHost.style.cursor || "default";
  }

  /** A slot's laid-out size in points, as displayed. For the check harness. */
  pageSizeOf(slot: number): { width_pt: number; height_pt: number } {
    return this.scroller.pageSize(slot);
  }

  /** How many links the page knows about. For the check harness. */
  get linkCount(): number {
    return this.linkItems.length;
  }

  /**
   * Every link, in the order a reader meets them. For the check harness.
   *
   * The links as the viewer *holds* them, which is the point: they have been
   * through `allLinksIn`, so each one's page is a slot and each one's target
   * has been translated against the page order --- and a link on a page
   * inserted from another file carries the handle its web token was numbered
   * by. A check that asked the backend instead would be reading the scan, and
   * the translation is what it means to test.
   */
  get linkRows(): readonly Link[] {
    return this.linkWalk;
  }

  /** Whether Back and Forward would do anything. For the check harness. */
  get historyDepths(): { back: number; forward: number } {
    return this.history.depths;
  }

  /**
   * Forgets where the reader has been. For the check harness.
   *
   * `setLinks` already does this, and using it for the purpose would mean
   * clearing the links to clear the history --- a side effect standing in for an
   * intention, which reads as a trick to whoever meets it next. The harness
   * needs it because Back and Forward are guarded on the history rather than on
   * a document being open, so "which commands does an open document offer" has
   * no fixed answer until the history is at a known point: a corpus whose text
   * the search phase could jump into arrives at the command phase with somewhere
   * to go back to, and one with no text does not.
   *
   * Announced, for the reason every other history change is: Back has nowhere to
   * go now, and a menu that was told about the jump has to be told about this.
   */
  clearHistory(): void {
    this.history.clear();
    this.opts.onNavigate?.();
  }

  /** The link the keyboard is on, or -1. For the check harness. */
  get linkFocus(): number {
    return this.focusedLink?.id ?? -1;
  }

  /**
   * Whether the focus ring is drawn. For the check harness.
   *
   * Read off the element rather than off {@link focusedLink}, which is this
   * class's own belief: a check that asked the viewer what it thinks it drew
   * could not see the ring failing to appear.
   */
  get linkRingShown(): boolean {
    return this.ring.style.display === "block";
  }

  /**
   * Moves the keyboard to the next link, or the previous one.
   *
   * The only way to reach a link without a pointer, and until this existed a
   * reader on the keyboard could move by page, heading and search hit and could
   * not follow a cross-reference at all --- on a document whose table of
   * contents is its navigation, that is most of the document.
   *
   * It scrolls the link into view rather than assuming it is on screen, and it
   * reports running out rather than wrapping: arriving back at page 1 of a
   * 775-page document is a surprise, and silence reads as a broken key.
   */
  stepLink(direction: 1 | -1): boolean {
    if (this.linkWalk.length === 0) {
      this.opts.onError?.(TEXT().noLinks);
      return false;
    }
    const next = stepAlong(this.linkWalk, this.focusedLink, this.walkPosition, direction);
    if (!next) {
      this.opts.onError?.(direction === 1 ? TEXT().noFurtherLinks : TEXT().noEarlierLinks);
      return false;
    }

    this.focusedLink = next;
    // Scrolled to only when it is not already on screen, so walking a page of
    // links does not jerk the view on every press. Same test `showComment`
    // makes, and for the same reason: a page being visible is not the link
    // being visible.
    const where = this.linkAnchor(next);
    const height = this.viewportSize().height;
    if (where.bottom < 0 || where.top > height) {
      this.scrollToDestination(next.page, Math.max(0, this.linkTopPt(next)));
    }
    this.placeRing();
    this.wake();
    return true;
  }

  /** Follows the focused link, if there is one. */
  followFocusedLink(): boolean {
    if (!this.focusedLink) return false;
    this.followLink(this.focusedLink.id);
    return true;
  }

  /** Takes the keyboard off any link. */
  clearLinkFocus(): void {
    if (!this.focusedLink) return;
    this.focusedLink = null;
    this.ring.style.display = "none";
  }

  /**
   * Scrolls to a rectangle on a page and rings it.
   *
   * For a list whose rows name a place and nothing on the page marks it: the
   * text a page does not show. `rect` is `[left, top, right, bottom]` in points
   * from the corner of the page as the file displays it, which is what a
   * link's and a comment's rectangle are, and it is placed as they are ---
   * under the reader's crop and every turn in force.
   *
   * The ring stays until {@link clearRegion} or the next call. `false` when
   * the slot holds no page, and then nothing moves.
   */
  showRegion(slot: number, rect: readonly [number, number, number, number]): boolean {
    const page = this.pages.idOf(slot);
    if (page === undefined) return false;
    this.shownRegion = { page, rect: [rect[0], rect[1], rect[2], rect[3]] };
    const clipped = this.visibleRegion(slot, rect);
    if (clipped) this.scrollToFileRect(slot, clipped);
    else this.goToPage(slot);
    this.placeRegion();
    this.wake();
    return true;
  }

  /** Takes the ring {@link showRegion} drew away. */
  clearRegion(): void {
    this.shownRegion = null;
    this.regionRing.style.display = "none";
  }

  /**
   * Where the ring over a shown region is drawn, in the root's coordinates,
   * or null when none is. For the tests and the check harness.
   *
   * Read off the element, for {@link linkRingShown}'s reason.
   */
  get regionRingBox(): { left: number; top: number; width: number; height: number } | null {
    if (this.regionRing.style.display !== "block") return null;
    const px = (value: string) => Number.parseFloat(value);
    const style = this.regionRing.style;
    return {
      left: px(style.left),
      top: px(style.top),
      width: px(style.width),
      height: px(style.height),
    };
  }

  private visibleRegion(
    slot: number,
    rect: readonly [number, number, number, number],
  ): [number, number, number, number] | null {
    const crop = this.cropAt(slot);
    const left = Math.max(rect[0], crop.left),
      top = Math.max(rect[1], crop.top);
    const right = Math.min(rect[2], crop.left + crop.width_pt),
      bottom = Math.min(rect[3], crop.top + crop.height_pt);
    return right > left && bottom > top ? [left, top, right, bottom] : null;
  }

  /** Puts the ring over the shown region, or hides it when its page has gone. */
  private placeRegion(): void {
    if (!this.shownRegion) return;
    const slot = this.pages.slotOfId(this.shownRegion.page);
    const clipped = slot === undefined ? null : this.visibleRegion(slot, this.shownRegion.rect);
    if (slot === undefined || !clipped) {
      this.regionRing.style.display = "none";
      return;
    }
    const where = this.anchorOn(slot, clipped);
    this.regionRing.style.display = "block";
    this.regionRing.style.left = `${Math.round(where.left)}px`;
    this.regionRing.style.top = `${Math.round(where.top)}px`;
    this.regionRing.style.width = `${Math.max(1, Math.round(where.right - where.left))}px`;
    this.regionRing.style.height = `${Math.max(1, Math.round(where.bottom - where.top))}px`;
  }

  /** Points from the displayed page's top to the focused link's top edge. */
  private linkTopPt(link: Link): number {
    return this.viewRectOn(link.page, link.rect).top;
  }

  /** Where a link's rectangle is on screen, in the root's coordinates. */
  private linkAnchor(link: Link): Anchor {
    return this.anchorOn(link.page, link.rect);
  }

  /**
   * Puts the ring over the focused link.
   *
   * Called every frame while one is focused, like the popup's `place`, so it
   * follows a scroll, a zoom and a rotation. A ring left where it was drawn
   * would, one flick later, be outlining a different paragraph --- which is
   * worse than no ring, because it says the keyboard is somewhere it is not.
   */
  private placeRing(): void {
    if (!this.focusedLink) return;
    const where = this.linkAnchor(this.focusedLink);
    this.ring.style.display = "block";
    this.ring.style.left = `${Math.round(where.left)}px`;
    this.ring.style.top = `${Math.round(where.top)}px`;
    this.ring.style.width = `${Math.max(1, Math.round(where.right - where.left))}px`;
    this.ring.style.height = `${Math.max(1, Math.round(where.bottom - where.top))}px`;
  }

  /**
   * Follows a link: records where the reader was, then jumps.
   *
   * A refusal is reported through `onError` rather than ignored, because a
   * rectangle that swallows a click without a word is indistinguishable from a
   * broken viewer --- the same reasoning `outline.ts` gives for saying why a
   * heading does nothing.
   */
  followLink(id: number): void {
    const link = this.linkItems.find((item) => item.id === id);
    if (!link) return;

    // A web link is an intent to leave the document, so it is reported rather
    // than followed --- see `onWebLink`. Before the refusal branch, because a
    // web target is not navigable either and would otherwise fall into it and
    // be reported as a link that goes nowhere.
    if (link.target.kind === "web") {
      this.opts.onWebLink?.(link.target);
      return;
    }

    if (link.target.kind !== "page") {
      const said = refusalFor(link.target);
      if (said) this.opts.onError?.(said);
      return;
    }

    // Recorded by `goToDestination`, not here: one mechanism, so a link and an
    // outline row cannot come to disagree about what Back means. The same now
    // goes for *announcing* it --- this line used to call `onNavigate` itself,
    // which is why the link was the one route that told the window and the
    // other three were not.
    this.goToFileDestination(link.target.page, link.target.top_pt, link.target.other_edges);
  }

  /**
   * Whether Back has anywhere to go, so a menu item can grey when it has not.
   *
   * `History`'s own answer rather than a second one derived here, which is the
   * rule this file keeps: a copy of a distinction is what lets one of them
   * drift. It exists because {@link ViewerOptions.onNavigate} did --- that
   * callback was declared so a Back affordance could be re-enabled after a
   * jump, and until 2026-08-23 nothing consumed it, because both commands were
   * guarded on "a document is open" alone and neither ever greyed. The wiring
   * gate carried it as its one exemption, saying that wiring the callback was
   * the same piece of work as making them grey. This is that work.
   */
  get canGoBack(): boolean {
    return this.history.canGoBack;
  }

  /** Whether Forward has anywhere to go. {@link canGoBack}'s twin. */
  get canGoForward(): boolean {
    return this.history.canGoForward;
  }

  /** Goes back to where the reader was before the last jump. */
  goBack(): boolean {
    const to = this.history.back(this.position);
    if (!to) return false;
    this.jumpTo(to);
    return true;
  }

  /** Goes forward again, after a {@link goBack}. */
  goForward(): boolean {
    const to = this.history.forward(this.position);
    if (!to) return false;
    this.jumpTo(to);
    return true;
  }

  /**
   * Scrolls to a recorded place, without recording anything itself.
   *
   * The flag is what stops {@link goToDestination} pushing the place being left
   * onto the stack it was just popped from --- which would make Back a toggle
   * between two positions and Forward unreachable.
   */
  private jumpTo(place: Place): void {
    this.replaying = true;
    try {
      // **Not `goToDestination`, and that is the fix rather than a shortcut.**
      // That method subtracts `DESTINATION_MARGIN_PT` so a heading is not flush
      // against the top edge, which is right for a *destination* the document
      // named and wrong for a position the reader was actually at: Back then
      // lands slightly above where they were, `position` reports the page above,
      // and a Back/Forward round trip drifts a page each time.
      //
      // Found by `viewer_check.py` on a 775-page document: going to the last
      // page and back reported 773 rather than 774, and Forward returned 772.
      // The margin compounds, so the further a reader travels the further off
      // they land --- which is the shape that reads as "Back is unreliable"
      // rather than as an off-by-one.
      const page = Math.max(0, Math.min(place.page, this.opts.pageCount - 1));
      const offset = this.scroller.effectiveTurns(page) === 0 ? Math.max(0, place.top) : 0;
      this.scrollTo(this.scroller.pageTopOf(page) + offset * this.zoom);
      this.wake();
    } finally {
      this.replaying = false;
    }
    this.opts.onNavigate?.();
  }

  /** The comment whose note is in front, or -1. For the check harness. */
  get commentOpen(): number {
    return this.notes.openId ?? -1;
  }

  /** Every comment with a note open, the one in front last. For the check harness. */
  get commentsOpen(): number[] {
    return this.notes.open.map((note) => note.openId ?? -1);
  }

  /** What the note in front says, or "" with none open. For the check harness. */
  get commentText(): string {
    return this.notes.front?.text ?? "";
  }

  /** The note in front, so the check harness can look at it. */
  get commentPopup(): HTMLElement | null {
    return this.notes.front?.node ?? null;
  }

  /** The line from the note in front to its mark. For the check harness. */
  get commentLead(): HTMLElement | null {
    return this.notes.front?.leadNode ?? null;
  }

  /**
   * Scrolls to a comment and opens its note.
   *
   * `focus` moves the keyboard into the note, which is what a reader arriving
   * from the sidebar wants and what a reader clicking the mark does not --- see
   * `CommentPopup.show`.
   */
  showComment(id: number, focus = true): void {
    const comment = this.commentItems.find((item) => item.id === id);
    if (!comment) return;

    if (this.markNote.openId !== null) {
      this.markNote.hide(true, () => this.showComment(id, focus));
      return;
    }

    // Whether the *mark* is on screen, not whether its page is: a page is
    // "visible" when any part of it is, so a note near the foot of the page a
    // reader is at the top of would otherwise open with its anchor below the
    // window --- the popup clamps itself into view and points at nothing.
    const where = this.anchorFor(comment);
    const height = this.viewportSize().height;
    if (where.bottom < 0 || where.top > height) {
      // Placed by its own top edge rather than at the top of the page: a note
      // on page 300 of a manual is somewhere *on* that page, and scrolling to
      // the page alone can leave the mark below the fold.
      this.scrollToDestination(comment.page, this.topPtOf(comment));
    }
    // Re-read after the scroll above, which moves it.
    this.notes.show(comment, this.repliesTo(id), this.anchorFor(comment), focus);
    this.wake();
  }

  /**
   * Whether the comment on show can be rewritten.
   *
   * What `edit.editForeignMark` asks before offering itself, and it is the
   * popup's answer rather than a second reading of the same facts here --- the
   * popup is what knows whether one is open and what it is.
   */
  get commentEditable(): boolean {
    return this.notes.front?.editable ?? false;
  }

  /** Turns the open comment's body into an editor. Does nothing if it cannot. */
  editComment(): void {
    this.notes.front?.edit();
  }

  /**
   * Whether the comment on show can be answered.
   *
   * {@link Viewer.commentEditable}'s twin, and the popup's answer for that
   * accessor's reason. Two accessors rather than one, because the two commands
   * ask different questions and only happen to agree today.
   */
  get commentReplyable(): boolean {
    return this.notes.front?.replyable ?? false;
  }

  /** Opens an empty editor for a reply. Does nothing if it cannot. */
  replyToComment(): void {
    this.notes.front?.reply();
  }

  /**
   * Whether the comment on show can be deleted.
   *
   * {@link Viewer.commentEditable}'s third twin, and a third accessor for that
   * entry's reason: the three commands ask three questions and only happen to
   * agree today.
   */
  get commentDeletable(): boolean {
    return this.notes.front?.deletable ?? false;
  }

  /** Deletes the comment on show. Does nothing if it cannot. */
  deleteComment(): void {
    this.notes.front?.remove();
  }

  /** Closes every open note. */
  closeComment(restoreFocus = true): void {
    if (this.notes.openId === null) return;
    this.notes.closeAll(true, () => {
      // A hidden editor must give the scrolling keys back to the page.
      if (restoreFocus) this.root.focus();
    });
  }

  /** Closes the note in front, which is what Escape on the page does. */
  private closeFrontComment(): void {
    const front = this.notes.front;
    if (front) this.notes.close(front, true, () => this.root.focus());
  }

  /** The replies to one comment, in document order. */
  private repliesTo(id: number): Comment[] {
    return this.commentItems.filter((item) => item.reply_to === id);
  }

  /**
   * Everything that turns a page's rectangles, and the size to turn them in.
   *
   * A rectangle the backend sends --- a comment's, a link's, a mark's --- is in
   * the page's **display** space: after the file's own `/Rotate` and before any
   * turn the reader or an edit added. Placing one therefore needs both of those
   * turns, and `scroller.effectiveTurns` is the one place they are added.
   *
   * Here rather than at each call site because six of them wrote `this.turns`
   * instead --- the view's rotation alone --- and were wrong by exactly the page
   * turn. The measurement is in `docs/PLAN.md`: on a page turned by an edit, a
   * comment was painted in one place and found in another, while a *mark* with
   * the identical rectangle was found where it was painted. The size is the
   * document's, before either turn, because that is what `turnQuad` turns in.
   */
  private turnsOn(page: number): { turns: number; width_pt: number; height_pt: number } {
    const size = this.scroller.pageSize(page);
    return {
      turns: this.scroller.effectiveTurns(page),
      width_pt: size.width_pt,
      height_pt: size.height_pt,
    };
  }

  /**
   * Where a slot's crop sits inside the page the file describes, and its size.
   *
   * `uncropped` for a page nobody has cropped and for one whose geometry has not
   * arrived yet --- the second is a real state, since the geometry is an IPC
   * round trip, and the honest answer during it is the page as the file has it.
   * A rectangle placed under the wrong one is out by the crop's offset for a
   * frame, which is what the page's own tile epoch corrects.
   */
  private cropAt(page: number): CropGeometry {
    const id = this.pages.idOf(page);
    const known = id === undefined ? undefined : this.crops.get(id);
    if (known) return known;
    const size = this.scroller.pageSize(page);
    return uncropped(size.width_pt, size.height_pt);
  }

  /** Capture the page coordinates used for a mark at the instant it is copied. */
  clipboardFrame(id: PageId) {
    const slot = this.pages.slotOfId(id);
    return slot === undefined ? null : { ...this.turnsOn(slot), crop: this.cropAt(slot) };
  }

  /**
   * A rectangle from the file, placed under the crop and every turn in force.
   *
   * The crop first and the turn second, and the order is the whole of it: a
   * rectangle arrives measured from the **file's** displayed corner, `intoCrop`
   * moves it to the cropped page's corner, and only then is it turned --- by the
   * *cropped* page's size, which is what `turnsOn` reports. Turning first would
   * turn it in a box it is not in.
   *
   * Text is the one thing that does **not** come through here, and that is not
   * an omission: `page_text` is answered by a worker that already applied the
   * crop, so a character box is in the cropped page's space when it arrives.
   * The asymmetry is real and is why the two are placed by different routes.
   */
  private viewRectOn(page: number, rect: readonly [number, number, number, number]): Quad {
    const { turns, width_pt, height_pt } = this.turnsOn(page);
    return viewRect(intoCrop(rect, this.cropAt(page)), turns, width_pt, height_pt);
  }

  /**
   * The size a slot is laid out at: its crop, under both turns.
   *
   * What a reader sees and what a rectangle they draw has to be clamped into.
   * `scroller.pageSize` is the cropped page *before* the turn, which is the
   * convention `viewRect` wants and the wrong one for anything measured on
   * screen --- a quarter turn swaps the sides, so clamping against it puts a
   * mark dropped near the bottom of a landscape page somewhere in the middle.
   */
  private laidSize(slot: number): { width: number; height: number } {
    const size = displayedSize(this.scroller.pageSize(slot), this.scroller.effectiveTurns(slot));
    return { width: size.width_pt, height: size.height_pt };
  }

  /**
   * A rectangle in a slot's laid-out space, back in the file's display space.
   *
   * **The inverse of {@link viewRectOn}, and the only thing that travels this
   * way.** Everything else in the application goes from the file, through the
   * crop, through the turn, onto the screen; a reader who *drops* a comment or
   * *drags* a box starts at the far end and the two steps have to be undone in
   * the opposite order. The model holds one space and it is the file's --- see
   * `crop.ts` --- so a mark stored in the laid-out space would move the moment
   * the reader turned the page or changed the crop.
   *
   * It is one function for the reason `viewRectOn` is: the failure is a
   * plausible rectangle somewhere else on the page, it only appears on a page
   * that is cropped or turned, and no unrotated corpus can see it.
   */
  private fileRectOn(slot: number, quad: Quad): [number, number, number, number] {
    const { turns } = this.turnsOn(slot);
    const laid = this.laidSize(slot);
    const back = unturnQuad(quad, turns, laid.width, laid.height);
    const moved = outOfCrop([back.left, back.top, back.right, back.bottom], this.cropAt(slot));
    return [moved[0] ?? 0, moved[1] ?? 0, moved[2] ?? 0, moved[3] ?? 0];
  }

  /**
   * Where a rectangle on a page is on screen, in the root's coordinates.
   *
   * One implementation for a comment's note and a link's focus ring, which had
   * a copy each and differed only in the type of the thing being placed.
   */
  private anchorOn(page: number, rect: readonly [number, number, number, number]): Anchor {
    const quad = this.viewRectOn(page, rect);
    const origin = this.scroller.pageOrigin(page);
    return {
      left: origin.left + quad.left * this.zoom,
      top: origin.top + quad.top * this.zoom - this.scrollTop,
      right: origin.left + quad.right * this.zoom,
      bottom: origin.top + quad.bottom * this.zoom - this.scrollTop,
    };
  }

  /**
   * A comment's distance from the top of its page, in points, as displayed.
   *
   * `goToDestination` takes the destination convention --- points from the
   * page's top --- and the rectangle is already in that space, so the only work
   * is the turns {@link turnsOn} collects.
   */
  private topPtOf(comment: Comment): number {
    return Math.max(0, this.viewRectOn(comment.page, comment.rect).top);
  }

  /** Where a comment's rectangle is on screen, in the root's coordinates. */
  private anchorFor(comment: Comment): Anchor {
    return this.anchorOn(comment.page, comment.rect);
  }

  /**
   * The comment under a pointer event, or `null`.
   *
   * Works from the page and point {@link pointFrom} produces --- except that it
   * must answer on a page whose *text* has not arrived, which `pointFrom`
   * refuses to do. A comment is not text and does not wait for any: a note on a
   * scanned page has to be clickable, and a page with no text layer at all would
   * otherwise never answer.
   */
  private commentUnder(event: PointerEvent): Comment | null {
    if (this.commentItems.length === 0) return null;
    const { page, x, y } = this.pageAndPoint(event);

    const [fileX, fileY] = this.fileRectOn(page, { left: x, right: x, top: y, bottom: y });
    return hitTest(this.commentItems, page, fileX, fileY);
  }

  /**
   * The link under a pointer event, or `null`.
   *
   * Same coordinate work as {@link commentUnder}, and separate from it on
   * purpose: a comment wins a shared point, because a note somebody wrote is a
   * stronger claim on a click than a rectangle a producer generated, and the
   * two do overlap --- a highlight over a cross-reference is ordinary.
   */
  private linkUnder(event: PointerEvent): Link | null {
    if (this.linkItems.length === 0) return null;
    const { page, x, y } = this.pageAndPoint(event);
    return linkAt(this.linksOn(page), page, x, y);
  }

  /**
   * Which page a pointer event is over, and where on it, in that page's points.
   *
   * The three hit tests --- comments, the reader's own marks, links --- all need
   * exactly this and had two copies of it between them before the third arrived.
   * Deliberately *not* {@link pointFrom}, which answers the same question and
   * additionally refuses a page whose text has not been extracted: a mark is not
   * text and must be clickable on a scanned page, which has none.
   */
  private pageAndPoint(event: ScreenPoint): { page: number; x: number; y: number } {
    const bounds = this.root.getBoundingClientRect();
    const docY = event.clientY - bounds.top + this.scrollTop;
    const page = this.scroller.pageAtPoint(event.clientX - bounds.left, docY);
    const origin = this.scroller.pageOrigin(page);
    return {
      page,
      x: (event.clientX - bounds.left - origin.left) / this.zoom,
      y: (docY - origin.top) / this.zoom,
    };
  }

  /**
   * Where a point is on one named page, whatever page it is over.
   *
   * {@link pageAndPoint}'s twin, and the difference is the whole reason it
   * exists: that one asks which page the pointer is on and answers in that
   * page's space, which is right for starting a gesture and wrong for
   * continuing one. A mark belongs to one page, so a drag that wanders below it
   * has to keep being measured against the page the mark is on --- otherwise the
   * offset jumps by a page height the moment the pointer crosses the gap.
   */
  private pointOn(slot: number, at: ScreenPoint): Point {
    const bounds = this.root.getBoundingClientRect();
    const origin = this.scroller.pageOrigin(slot);
    return {
      x: (at.clientX - bounds.left - origin.left) / this.zoom,
      y: (at.clientY - bounds.top + this.scrollTop - origin.top) / this.zoom,
    };
  }

  /**
   * An offset in the laid-out space, as the model's display space sees it.
   *
   * **Two points through {@link fileRectOn} rather than one rectangle**, which
   * is the same move {@link viewStrokesOf} makes and for the same reason: that
   * conversion unturns and then un-crops, and a *vector* is not a rectangle --- a
   * quarter turn swaps its components and negates one, and the crop does nothing
   * to it at all. Mapping both ends and subtracting gets both of those right
   * without a second copy of the rule, and a copy of that rule is what
   * `docs/TRAPS.md` records drifting across eleven call sites once already.
   */
  private fileDelta(slot: number, dx: number, dy: number): { dx: number; dy: number } {
    const at = this.fileRectOn(slot, { left: 0, top: 0, right: 0, bottom: 0 });
    const to = this.fileRectOn(slot, { left: dx, top: dy, right: dx, bottom: dy });
    return { dx: (to[0] ?? 0) - (at[0] ?? 0), dy: (to[1] ?? 0) - (at[1] ?? 0) };
  }

  /** Whether the page of the picked marks has another mark to pick with them. */
  private morePickable(): boolean {
    const picked = this.marks.find((mark) => this.arranging.has(mark.id));
    return (
      picked !== undefined &&
      this.marks.some(
        (other) =>
          !this.arranging.has(other.id) && other.page === picked.page && isResizable(other.kind),
      )
    );
  }

  /** Tells the host and repaints after the picked marks changed. */
  private pickedChanged(): void {
    this.opts.onPicked?.(this.arranging.count, this.morePickable());
    this.wake();
  }

  /** How many placed rectangles are picked for arranging. */
  get pickedCount(): number {
    return this.arranging.count;
  }

  /** The picked marks' ids, the first picked first. For the window check. */
  pickedMarks(): readonly number[] {
    return this.arranging.list();
  }

  /**
   * Picks these marks, in this order, as presses with Shift would. For the
   * window check and for a host that selects from a list; a mark that is not
   * a placed rectangle on a page in view is left out.
   */
  pick(ids: readonly number[]): void {
    this.arranging.clear();
    for (const id of ids) {
      const mark = this.markById(id);
      const slot = mark && isResizable(mark.kind) ? this.pages.slotOfId(mark.page) : undefined;
      if (slot !== undefined) this.arranging.toggle(id, slot);
    }
    this.pickedChanged();
  }

  /** The picked marks that are single rectangles on one page, as they are laid out. */
  private pickedPlaced(
    ids: readonly number[] = this.arranging.list(),
  ): { slot: number; placed: { id: number; quad: Quad }[] } | null {
    const placed: { id: number; slot: number; quad: Quad }[] = [];
    for (const id of ids) {
      const mark = this.markById(id);
      const view = mark ? this.viewQuadsOf(mark) : null;
      const quad = view?.quads[0];
      if (view && quad && view.quads.length === 1) placed.push({ id, slot: view.slot, quad });
    }
    const slot = placed[0]?.slot;
    if (slot === undefined || placed.some((one) => one.slot !== slot)) return null;
    return { slot, placed };
  }

  /**
   * Moves these marks by one offset, as far as the page lets all of them go,
   * and reports the move as one gesture. `false` when nothing moved.
   */
  private movePicked(ids: readonly number[], slot: number, dx: number, dy: number): boolean {
    const found = this.pickedPlaced(ids);
    if (!found || found.slot !== slot) return false;
    const by = together(
      found.placed.map((one) => one.quad),
      { dx, dy },
      this.laidSize(slot),
    );
    if (by.dx === 0 && by.dy === 0) return false;
    const moves = found.placed.map((one) => ({
      mark: one.id,
      rect: this.fileRectOn(slot, {
        left: one.quad.left + by.dx,
        top: one.quad.top + by.dy,
        right: one.quad.right + by.dx,
        bottom: one.quad.bottom + by.dy,
      }),
    }));
    this.opts.onMarksArranged?.(moves, this.gesture());
    return true;
  }

  /**
   * Moves the picked marks by an offset in points, as the arrow keys do.
   * `false` with none picked or when the page's edge leaves no room.
   */
  nudgePicked(dx: number, dy: number): boolean {
    const found = this.pickedPlaced();
    return found
      ? this.movePicked(
          found.placed.map((one) => one.id),
          found.slot,
          dx,
          dy,
        )
      : false;
  }

  /** A name for one gesture that changes several things, so that one undo takes all of it back. */
  gesture(): number {
    return this.opts.nextGesture?.() ?? ++this.lastGesture;
  }

  /**
   * Where a copy of each picked mark goes: a step down and to the right of
   * the mark it copies, all by the same step, as far as the page lets them.
   * With the name of the gesture the copies are made under, so that one undo
   * takes all of them back. `null` with none picked.
   */
  copiesOfPicked(): {
    rects: { mark: number; rect: [number, number, number, number] }[];
    sweep: number;
  } | null {
    const found = this.pickedPlaced();
    if (!found) return null;
    const by = together(
      found.placed.map((one) => one.quad),
      { dx: COPY_STEP, dy: COPY_STEP },
      this.laidSize(found.slot),
    );
    return {
      sweep: this.gesture(),
      rects: found.placed.map((one) => ({
        mark: one.id,
        rect: this.fileRectOn(found.slot, {
          left: one.quad.left + by.dx,
          top: one.quad.top + by.dy,
          right: one.quad.right + by.dx,
          bottom: one.quad.bottom + by.dy,
        }),
      })),
    };
  }

  /**
   * Where pasted marks land: on the page in front, at the place they had on
   * their own page, moved a step down and to the right when `step` is set, and
   * kept inside the page all together, as {@link copiesOfPicked} keeps a
   * duplicate. Input rectangles and points are in displayed coordinates and
   * come back in the destination file's space. `null` with no page in front.
   */
  placePasted(
    shapes: readonly { quads: readonly number[]; strokes: readonly (readonly number[])[] }[],
    step: boolean,
  ): { page: PageId; sweep: number; placed: { quads: number[]; strokes: number[][] }[] } | null {
    const slot = this.currentPage();
    const page = this.pages.idOf(slot);
    if (page === undefined) return null;
    const rects = (flat: readonly number[]) => {
      const out: [number, number, number, number][] = [];
      for (let at = 0; at + 3 < flat.length; at += 4) {
        out.push([flat[at] ?? 0, flat[at + 1] ?? 0, flat[at + 2] ?? 0, flat[at + 3] ?? 0]);
      }
      return out;
    };
    const laid = shapes.map((shape) =>
      rects(shape.quads).map(([left, top, right, bottom]) => ({ left, top, right, bottom })),
    );
    const pageSize = this.laidSize(slot);
    const quads = laid.flat();
    const by = together(
      quads,
      step ? { dx: COPY_STEP, dy: COPY_STEP } : { dx: 0, dy: 0 },
      pageSize,
    );
    if (
      quads.some(
        (q) =>
          q.left + by.dx < -1e-6 ||
          q.top + by.dy < -1e-6 ||
          q.right + by.dx > pageSize.width + 1e-6 ||
          q.bottom + by.dy > pageSize.height + 1e-6,
      )
    ) {
      this.opts.onError?.(TEXT().pasteTooLarge);
      return null;
    }
    const moved = (quad: Quad) =>
      this.fileRectOn(slot, {
        left: quad.left + by.dx,
        top: quad.top + by.dy,
        right: quad.right + by.dx,
        bottom: quad.bottom + by.dy,
      });
    const placed = shapes.map((shape, at) => ({
      quads: (laid[at] ?? []).flatMap(moved),
      strokes: shape.strokes.map((stroke) => {
        const points: number[] = [];
        for (let one = 0; one + 1 < stroke.length; one += 2) {
          const x = stroke[one] ?? 0;
          const y = stroke[one + 1] ?? 0;
          const back = moved({ left: x, top: y, right: x, bottom: y });
          points.push(back[0], back[1]);
        }
        return points;
      }),
    }));
    return { page, sweep: shapes.length > 1 ? this.gesture() : 0, placed };
  }

  /**
   * Arranges the picked marks and reports where each one that moved now is.
   *
   * Worked out in the page's laid-out space, which is where a reader's left
   * and top are on a turned view, and handed on in the file's. `false` when
   * there are too few marks for this arrangement or none of them moved, so a
   * host can say so and nothing is journalled for an arrangement that is
   * already in place.
   */
  arrangePicked(how: Arrangement): boolean {
    const found = this.pickedPlaced();
    if (!found) return false;
    const { slot, placed } = found;
    const now = arrange(
      placed.map((one) => one.quad),
      how,
      this.laidSize(slot),
    );
    const moves = placed.flatMap((one, at) => {
      const to = now[at];
      return to && differs(one.quad, to) ? [{ mark: one.id, rect: this.fileRectOn(slot, to) }] : [];
    });
    if (moves.length === 0) return false;
    this.opts.onMarksArranged?.(moves, this.gesture());
    return true;
  }

  /**
   * An offset cut down so the mark it moves stays on its page.
   *
   * In the laid-out space, which is where the page has an edge a reader can see:
   * the model holds a mark in the file's display space and does not know how big
   * a page is at all, so a clamp there would have nothing to clamp against ---
   * see `Doc::displace`.
   *
   * The bounding box of every quad, not each quad separately. A multi-quad mark
   * moves as one thing, and clamping the rectangles one at a time would slide
   * them relative to each other and take the mark apart.
   *
   * A mark larger than its page pins to the top-left rather than being refused,
   * which is {@link iconQuad}'s answer to the same question and is not a case
   * worth a branch.
   */
  private clampMove(
    id: number,
    slot: number,
    want: { dx: number; dy: number },
  ): { dx: number; dy: number } {
    const mark = this.markById(id);
    const placed = mark ? this.viewQuadsOf(mark) : null;
    if (!placed || placed.quads.length === 0) return want;
    let left = Infinity;
    let top = Infinity;
    let right = -Infinity;
    let bottom = -Infinity;
    for (const quad of placed.quads) {
      left = Math.min(left, quad.left);
      top = Math.min(top, quad.top);
      right = Math.max(right, quad.right);
      bottom = Math.max(bottom, quad.bottom);
    }
    const laid = this.laidSize(slot);
    return {
      dx: Math.min(Math.max(want.dx, -left), laid.width - right),
      dy: Math.min(Math.max(want.dy, -top), laid.height - bottom),
    };
  }

  /**
   * {@link clampMove}'s twin for a corner drag: how far the lower right corner
   * may go. The arithmetic is `grown` in `markband.ts`; this supplies the page
   * and the least side, which for a form field is `formfields.rs`'s.
   */
  private clampGrow(
    id: number,
    slot: number,
    base: Quad,
    want: { dx: number; dy: number },
  ): { dx: number; dy: number } {
    const mark = this.markById(id);
    const least =
      mark?.kind === "field"
        ? leastSide(mark.field?.kind) / (mark.fieldUnit ?? mark.field?.page_unit ?? 1)
        : 4;
    const next = grown(base, want.dx, want.dy, this.laidSize(slot), least);
    return { dx: next.right - base.right, dy: next.bottom - base.bottom };
  }

  private croppedLinks(page: number, links: Link[]): Link[] {
    const crop = this.cropAt(page);
    return crop.left || crop.top
      ? links.map((link) => offsetLink(link, crop.left, crop.top))
      : links;
  }

  /** One page's links in the view's space, memoised across pointer moves. */
  private linksOn(page: number): Link[] {
    const { turns, width_pt, height_pt } = this.turnsOn(page);
    // Keyed on the *effective* turns, not the view's: a page an edit turned
    // while this page was the cached one would otherwise be served rectangles
    // placed under the rotation it had before the turn.
    const cached = this.turnedLinks;
    if (cached && cached.page === page && cached.turns === turns) {
      return cached.items;
    }
    const items = linksTurnedFor(
      this.croppedLinks(page, linksOnPage(this.linkItems, page)),
      turns,
      width_pt,
      height_pt,
    );
    this.turnedLinks = { page, turns, items };
    return items;
  }

  /**
   * Shows a pointer over a link, and puts it back afterwards.
   *
   * The only thing that tells a reader a run of text is clickable --- a PDF's
   * link rectangles are usually invisible, and every producer draws them
   * differently or not at all. Guarded on a change rather than written every
   * move: assigning `style.cursor` on each pointer event is a style write per
   * event on a surface that is trying to hold 60 frames.
   */
  private readonly onHover = (event: PointerEvent): void => {
    // **Before the link guard, which returns for a document with no links.**
    // Putting it after would leave the comment tool's ghost bubble working on
    // documents that happen to be linked and invisible on documents that are
    // not, which is the shape of defect that gets reported as "it works on my
    // other PDF".
    this.trackArmed(event);
    const onWords = this.tool.kind === "redact" && this.pressOnText(event);
    if (onWords !== this.overRedactText) {
      this.overRedactText = onWords;
      this.showCursor();
    }
    if (this.linkItems.length === 0) return;
    const link = this.linkUnder(event);
    // The tooltip says where the link goes; SumatraPDF shows the same.
    // Written only when the link under the pointer changes, for the cursor's
    // reason below.
    const title = link ? linkTitle(link.target) : "";
    if (title !== this.linkTitleShown) {
      this.linkTitleShown = title;
      // Empty is no tooltip.
      this.root.title = title;
    }
    const over = link !== null;
    if (over === this.overLink) return;
    this.overLink = over;
    this.showCursor();
  };

  /**
   * Follows the pointer while a tool is armed, so the ghost can be painted.
   *
   * A frame is only asked for when the answer *moves*, which matters because
   * this runs on every pointer event: repainting the overlay per event on a
   * surface trying to hold 60 frames is the cost {@link onHover}'s own comment
   * argues about for a single style write.
   */
  private trackArmed(event: { clientX: number; clientY: number }): void {
    if (this.tool.kind !== "draw") {
      if (this.armedAt === null) return;
      this.armedAt = null;
      this.wake();
      return;
    }
    const { page, x, y } = this.pageAndPoint(event);
    const was = this.armedAt;
    if (was && was.slot === page && was.x === x && was.y === y) return;
    this.armedAt = { slot: page, x, y };
    this.wake();
  }

  /**
   * Keeps an open note against the mark it belongs to.
   *
   * Runs every frame while one is open, which is what makes it follow a scroll,
   * a zoom and a rotation. A note whose page has scrolled out of sight is
   * closed rather than pinned to the edge: at that point it is a floating box of
   * text with nothing to attribute it to.
   */
  private syncComment(visible: readonly number[]): void {
    for (const note of [...this.notes.open]) {
      const id = note.openId;
      if (id === null) continue;
      const comment = this.commentItems.find((item) => item.id === id);
      if (!comment || !visible.includes(comment.page)) {
        if (note.canCloseOnScroll) this.notes.close(note);
        continue;
      }
      note.place(this.anchorFor(comment));
    }
  }

  /**
   * The mark index, built if it is not there. See {@link markIndex}.
   *
   * A mark whose page is in no slot --- one frame of an undone page deletion ---
   * is in `byId` and in no slot's list, which is the same "not drawn, not
   * clickable" the placement check gave before there was an index.
   */
  private marksIndexed(): {
    bySlot: Map<number, MarkView[]>;
    byId: Map<number, MarkView>;
  } {
    const held = this.markIndex;
    if (held) return held;
    const bySlot = new Map<number, MarkView[]>();
    const byId = new Map<number, MarkView>();
    for (const mark of this.marks) {
      byId.set(mark.id, mark);
      const slot = this.pages.slotOfId(mark.page);
      if (slot === undefined) continue;
      const on = bySlot.get(slot);
      if (on) on.push(mark);
      else bySlot.set(slot, [mark]);
    }
    const built = { bySlot, byId };
    this.markIndex = built;
    return built;
  }

  /** One of the reader's marks by id, or `undefined`. */
  private markById(id: number): MarkView | undefined {
    return this.marksIndexed().byId.get(id);
  }

  /** The marks on one slot, in the order the model lists them. */
  private marksOn(slot: number): readonly MarkView[] {
    return this.marksIndexed().bySlot.get(slot) ?? [];
  }

  /** Every mark on any of these slots, each with the slot it sits on. */
  private marksAcross(slots: readonly number[]): { slot: number; mark: MarkView }[] {
    const found: { slot: number; mark: MarkView }[] = [];
    for (const slot of slots) {
      for (const mark of this.marksOn(slot)) found.push({ slot, mark });
    }
    return found;
  }

  /**
   * One mark's rectangles as the view draws them, and the slot they are on.
   *
   * The three things that need a mark's geometry --- painting it, hit-testing
   * it, and anchoring its note to it --- go through here, so what a reader can
   * click is by construction what they can see. Two of them wrote this loop out
   * before the third arrived, which is the shape this repository records as *two
   * copies of a distinction drift*.
   *
   * `null` when the mark's page is not in the current order, which is what an
   * undo of a page deletion looks like for one frame.
   */
  private viewQuadsOf(mark: MarkView): { slot: number; quads: Quad[] } | null {
    const slot = this.pages.slotOfId(mark.page);
    if (slot === undefined) return null;
    return { slot, quads: this.viewQuadsOn(slot, mark) };
  }

  /**
   * {@link viewQuadsOf} for a caller that already knows the slot.
   *
   * The paint path takes the visible slots and the marks on each of them out of
   * the index, so looking the slot up again per mark would be the scan the
   * index exists to remove --- and a second placement rule written beside this
   * one is what `docs/TRAPS.md` records as two copies of a distinction drifting,
   * so both go through the same body.
   */
  private viewQuadsOn(slot: number, mark: MarkView, lineBand = false): Quad[] {
    // Through {@link turnsOn}, which comments and links also place their
    // rectangles with. This held its own copy of the same two lines until
    // 2026-08-18, and a copy of a distinction is what lets one of them drift ---
    // which is exactly what had happened on the other side, where six call
    // sites turned by the view's rotation alone. One implementation also means
    // the window checks on a mark reach the primitive all three use.
    // Through `viewRectOn`, which is where the crop is applied before the turn.
    // A mark is stored in the file's display space --- see `crop.ts` on why --- so
    // it needs exactly the same two steps a comment and a link need, and doing
    // the turn here with `turnQuad` alone is how the mark subsystem drifted
    // from the other two once already.
    const quads: Quad[] = [];
    for (let at = 0; at + 3 < mark.quads.length; at += 4) {
      const quad = {
        left: mark.quads[at] ?? 0,
        top: mark.quads[at + 1] ?? 0,
        right: mark.quads[at + 2] ?? 0,
        bottom: mark.quads[at + 3] ?? 0,
      };
      const rect = lineBand ? markBand(mark.kind, quad) : quad;
      quads.push(this.viewRectOn(slot, [rect.left, rect.top, rect.right, rect.bottom]));
    }
    return quads;
  }

  /**
   * A mark's strokes in view space, or `null` when its page is not laid out.
   *
   * **Built on {@link viewRectOn} by handing it the point as a rectangle of no
   * size**, which is the same move `user_strokes` makes in `save.rs` with
   * `from_device` and for the same reason: the crop and the two turns are one
   * rule, and a second copy written for points is a second thing to get wrong at
   * every `/Rotate`. It is also the rule that has already drifted here once,
   * which {@link viewQuadsOf}'s own comment records.
   *
   * Empty for every kind but ink, because nothing else carries strokes.
   */
  private viewStrokesOf(
    mark: MarkView,
  ): { slot: number; strokes: { x: number; y: number }[][] } | null {
    const slot = this.pages.slotOfId(mark.page);
    if (slot === undefined) return null;
    const strokes = mark.strokes.map((flat) => {
      const points: { x: number; y: number }[] = [];
      for (let at = 0; at + 1 < flat.length; at += 2) {
        const x = flat[at] ?? 0;
        const y = flat[at + 1] ?? 0;
        const placed = this.viewRectOn(slot, [x, y, x, y]);
        points.push({ x: placed.left, y: placed.top });
      }
      return points;
    });
    return { slot, strokes };
  }

  /**
   * The reader's own mark under a pointer event, or `null`.
   *
   * Hit-tested per *rectangle* rather than over the mark's bounding box: a
   * highlight running across three lines has a box that covers the margins
   * beside the short last line, and a note that opened from a press on white
   * paper reads as a misplaced mark.
   *
   * {@link hitTest} rather than an inequality written here, so the slack around
   * a small rectangle and the "smallest wins" rule for overlapping ones are the
   * ones comments and links already use.
   */
  private markUnder(event: ScreenPoint): MarkView | null {
    if (this.marks.length === 0) return null;
    const { page, x, y } = this.pageAndPoint(event);
    const here: { page: number; rect: [number, number, number, number]; mark: MarkView }[] = [];
    // Only the marks on the page under the pointer. `hitTest` compares the page
    // itself and would reject the rest, so this changes what is *offered* to it
    // and not what it answers --- and it takes the whole-document placement off
    // a path that runs on every hover.
    for (const mark of this.marksOn(page)) {
      const quads = this.viewQuadsOn(page, mark);
      for (const quad of quads) {
        // The slot is the mark's own and the pointer's at once, which is why
        // there is one number here rather than two: the index answered by
        // slot, so a mark reaching this loop is on the page under the pointer
        // by construction. `hitTest` still compares it, and that comparison is
        // now what says the two agree rather than a second chance to disagree.
        here.push({
          page,
          rect: [quad.left, quad.top, quad.right, quad.bottom],
          mark,
        });
      }
    }
    return hitTest(here, page, x, y)?.mark ?? null;
  }

  /** Where a mark's note hangs: the union of its rectangles, in the host's space. */
  private anchorForMark(mark: MarkView): Anchor | null {
    const placed = this.viewQuadsOf(mark);
    const first = placed?.quads[0];
    if (!placed || !first) return null;
    const box = placed.quads.reduce(
      (into, quad) => ({
        left: Math.min(into.left, quad.left),
        top: Math.min(into.top, quad.top),
        right: Math.max(into.right, quad.right),
        bottom: Math.max(into.bottom, quad.bottom),
      }),
      { ...first },
    );
    const origin = this.scroller.pageOrigin(placed.slot);
    // The drag's offset, for {@link paintMarks}' reason and one of its own: the
    // note box is open on the mark being dragged --- opening it is what the press
    // did --- so an anchor that ignored the offset would leave the box pointing
    // at the place the mark has left.
    // A corner drag leaves the mark where it is, so the box stays put too.
    // A mark dragged along with the one under the hand moves as that one does,
    // which is what keeps the arrange bar clear of all of them.
    const live = this.moving;
    const shift =
      live && !live.grow && (live.id === mark.id || live.others.includes(mark.id)) ? live : null;
    const ox = shift ? shift.dx * this.zoom : 0;
    const oy = shift ? shift.dy * this.zoom : 0;
    return {
      left: origin.left + box.left * this.zoom + ox,
      top: origin.top + box.top * this.zoom - this.scrollTop + oy,
      right: origin.left + box.right * this.zoom + ox,
      bottom: origin.top + box.bottom * this.zoom - this.scrollTop + oy,
    };
  }

  /**
   * The id of the reader's own mark at a point on screen, or `null`.
   *
   * The public half of {@link markUnder}, which the press path has used since
   * marks existed. It is here because a right-click on a highlight offered a
   * menu about the *selection* --- copy, mark, find --- and nothing about the
   * mark under the pointer, so there was no way to take a mark off without
   * first left-pressing it to open its note. Reported from use.
   *
   * Both this and {@link pageAndPoint} beneath it take a structural point
   * rather than a `PointerEvent`, because a `contextmenu` event is a
   * `MouseEvent` and neither ever read anything but the two client
   * coordinates. Widening the parameter accepts strictly more than before, so
   * no existing caller changes behaviour.
   */
  markAt(point: ScreenPoint): number | null {
    return this.markUnder(point)?.id ?? null;
  }

  /**
   * The id of the pending redaction at a point on screen, or `null`.
   *
   * {@link markAt}'s twin, and a separate method rather than one hit test over
   * both lists, for the reason {@link setRedactions} is separate from
   * {@link setMarks}: a mark is written into the saved file and a region never
   * is, and one answer covering both would be the first place that distinction
   * could be lost.
   *
   * It exists because a right-click on a region a reader had just dragged
   * offered the *selection* menu --- copy, mark, find --- so the only route off
   * that region was the review panel's remove control, which the reader had to
   * know to open, or undo, which is chronological and cannot reach the second
   * of six. Reported from use, and the same finding {@link markAt} records one
   * increment earlier.
   *
   * Placed through {@link viewRectOn} and answered by {@link hitTest}, which
   * are what `paintRedactions` draws with and what marks, comments and links
   * are already hit-tested with --- a second copy of the crop-and-turn rule is
   * a second thing to get wrong at every `/Rotate`, which the mark subsystem
   * has done here once already.
   */
  redactionAt(point: ScreenPoint): number | null {
    if (this.redactions.length === 0) return null;
    const { page, x, y } = this.pageAndPoint(point);
    const here: { page: number; rect: [number, number, number, number]; id: number }[] = [];
    for (const region of this.redactions) {
      // `page` here is a **slot**, which is what `pageAndPoint` answers and what
      // `hitTest` compares; `region.page` is an id. Comparing the two directly
      // is the confusion `RedactionView.page`'s own note exists to prevent, and
      // it agrees for every document until the first page deletion.
      if (this.pages.slotOfId(region.page) !== page) continue;
      const quad = this.viewRectOn(page, region.area);
      here.push({
        page,
        rect: [quad.left, quad.top, quad.right, quad.bottom],
        id: region.id,
      });
    }
    return hitTest(here, page, x, y)?.id ?? null;
  }

  /**
   * Names the region a command that takes one acts on, or clears it.
   *
   * The redaction equivalent of a mark's open note, and it exists for exactly
   * the reason that one does: `edit.removeRedaction` has no second way to be
   * told which region it means. `contextmenu.ts` argues that rule at length for
   * `edit.removeMark`, and a redaction has no note box to open, so the pick is
   * what stands in for one --- it is drawn heavier, so the region the menu is
   * about is the region under the reader's eyes.
   */
  pickRedaction(id: number | null): void {
    this.picked = id;
    // `wake` rather than a repaint, for {@link setMarks}' reason.
    this.wake();
  }

  /** The picked region's id, or -1. {@link markOpen}'s twin. */
  get redactionPicked(): number {
    return this.picked ?? -1;
  }

  /**
   * Where a new comment would go, as the page and the one quad it needs.
   *
   * **One rule with two entry points, rather than two rules.** A right-click
   * names a point and the palette does not, and the temptation is to answer
   * those separately --- which would be two statements of where a comment is
   * allowed to land, drifting the first time one of them is adjusted. So the
   * point is optional and its absence has an answer: the top-left of whatever
   * of the current page is actually on screen, inset by the icon's own size.
   *
   * The inset is what makes the answer usable rather than merely defined. A
   * comment placed hard against the corner of the visible area sits under the
   * page's own margin, and one placed at the page's top-left when the reader
   * has scrolled halfway down lands somewhere they cannot see --- which reads
   * as a command that did nothing.
   *
   * **Built in the laid-out space and converted at the end.** `pageAndPoint`
   * answers where a pointer is on the page *as it is displayed*, and the model
   * holds the file's space; this took the first for the second, so on a page
   * that is turned or cropped the comment landed somewhere else entirely. It
   * clamped against the un-turned size as well, which is the same mistake a
   * second time. The clamp belongs in the laid-out space --- that is the
   * rectangle the reader can see --- and {@link fileRectOn} is the one step
   * back, shared with the box.
   */
  commentAt(point: ScreenPoint | null): { page: PageId; quads: number[] } | null {
    const slot = point ? this.pageAndPoint(point).page : this.currentPage();
    // **The id, not the slot.** What comes back is handed to the model, and the
    // model names pages by id --- see `Edits.mark`, whose parameter used to be a
    // slot and which a drawn shape fed an id into for a fortnight. `undefined`
    // is a slot that is not in the current order, which a caller must treat as
    // "nowhere to put it" rather than as page zero.
    const id = this.pages.idOf(slot);
    if (id === undefined) return null;
    let x: number;
    let y: number;
    if (point) {
      const at = this.pageAndPoint(point);
      x = at.x;
      y = at.y;
    } else {
      const origin = this.scroller.pageOrigin(slot);
      x = ICON_SIZE;
      y = Math.max(0, (this.scrollTop - origin.top) / this.zoom) + ICON_SIZE;
    }
    const quad = iconQuad(x, y, this.laidSize(slot));
    return { page: id, quads: this.fileRectOn(slot, quad) };
  }

  /** Prepare a signature for one aspect-preserving placement drag. */
  armSignature(image: SignatureImage): void {
    if (!validSignature(image)) return;
    this.armDraw("signature");
    this.tool = { kind: "draw", mark: "signature", stamp: null, image };
    this.signaturePreview = signatureCanvas(image);
  }

  /** A newer import, paste or tool selection supersedes this pending placement. */
  async requestPicture(
    load: () => Promise<PicturePixels | null>,
    currentView: () => boolean,
  ): Promise<void> {
    const revision = ++this.toolRevision;
    const current = () => !this.life.ended && this.toolRevision === revision && currentView();
    try {
      const pixels = await load();
      if (pixels && current()) this.armPicture(pixels);
    } catch (error) {
      if (current()) this.opts.onError?.(String(error));
    }
  }

  /**
   * Prepare a picture for one placement drag, as a signature is prepared: the
   * drag says where and how wide, and the picture keeps its proportions.
   */
  armPicture(pixels: PicturePixels): void {
    if (!visible(pixels)) return;
    const preview = pictureCanvas(pixels);
    this.armDraw("picture");
    this.tool = { kind: "draw", mark: "picture", stamp: null, picture: pixels };
    this.signaturePreview = preview;
  }

  /**
   * Arms the box tool: the next drag on a page draws one.
   *
   * Takes the kind rather than being `armBox()`, because the next tool that
   * needs a drag --- an ellipse, a text box --- differs from this one in the
   * subtype it writes and in nothing else, and a second method would be a
   * second copy of the whole gesture.
   *
   * Arming closes an open note. A reader who is typing in one and then chooses
   * a drawing tool has finished with the note, and leaving it open would put a
   * box over the paper *and* commit whatever was in the field on the next press
   * anywhere.
   */
  armDraw(kind: MarkKind, stamp: StampName | null = null, field?: ArmedField): void {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    // A drawing in progress belongs to the kind it was started with. Another
    // kind drops it, as every other arming does and as Escape does: kept, two
    // ink strokes would become a polygon's first corners, because the corner
    // branch adds to whatever `inking` it finds. Arming the same kind again is
    // not a change of tool, and keeps the strokes Enter has yet to finish.
    if (this.drawArmed !== kind) this.inking = null;
    // Two tools, one hand. One assignment puts the eraser, the crop and the
    // redaction away, because they are the same field --- no two can be set and
    // no gesture has to ask which meant it.
    //
    // The stamp is held in the variant rather than in the caller, so that what a
    // drag commits comes from one place. A second copy in `App.svelte` would be
    // a piece of state that can disagree with the kind about which tool is
    // armed.
    this.tool = { kind: "draw", mark: kind, stamp, ...(field && { field }) };
    this.showCursor();
    this.wake();
  }

  private preparePageUnit(slot: number, id: PageId): Promise<boolean> | null {
    const source = this.pages.addressOf(slot, this.opts.doc);
    const view = this.pages.at(slot);
    if (!source && !(view && "blank" in view.source)) return null;
    return this.measures
      .prepareUnit(id, () =>
        source ? physicalPageUnit(source.doc, source.page) : Promise.resolve(1),
      )
      .then(
        () => {
          if (!this.life.ended) this.wake();
          return true;
        },
        (error) => {
          if (!this.life.ended) this.opts.onError?.(String(error));
          return false;
        },
      );
  }

  private previewNib(slot: number): number | undefined {
    const id = this.pages.idOf(slot);
    const unit = id === undefined ? undefined : this.measures.pageUnit(id);
    return unit === undefined ? undefined : this.nib / unit;
  }

  /**
   * Sets how thick the next drawing will be, in points.
   *
   * **Not an arming, which is why it is not a parameter of {@link armDraw}.** A
   * reader picks a nib and then draws with it repeatedly; folding the two
   * together would mean the choice was spent by the first drag, and a caller
   * re-arming to keep it would be holding the nib itself --- which is the copy
   * {@link nib} exists to avoid.
   *
   * Takes points rather than a `Nib`, because this file has no business knowing
   * what the nibs are called: `marknibs.ts` owns the list and `App.svelte`
   * resolves an id to a width. What crosses is the number the preview draws with
   * and {@link Drawn.width} carries out.
   *
   * A width outside what the backend accepts is not refused here. The door in
   * `edits.rs` clamps it, in one place, for every sender --- and a second rule
   * here would be a second copy of a range that lives in `docmodel.rs`.
   */
  setNib(pt: number): void {
    this.nib = pt;
    // The preview is painted from it, so a reader changing nibs mid-drawing
    // sees the strokes already made redrawn at the new weight --- which is what
    // will be saved, because one width applies to the whole mark.
    this.wake();
  }

  /**
   * Arms the placement of a visible digital signature: the next drag on a
   * page is where it goes, and the promise answers that rectangle.
   *
   * **The crop's gesture, reused rather than copied**: the same drag, the same
   * clamp to the page it started on, the same `boxQuad` separating a click from
   * a drag, and the same display-space rectangle {@link onCropped} is handed.
   * What differs is only what the rectangle is for, which is the argument
   * {@link ArmedTool} makes for a variant of its own.
   *
   * One-shot. Answers `null` when anything else takes the tool --- Escape,
   * another tool, the viewer going away --- so a caller always hears back.
   * Arming again answers the earlier waiter `null` first.
   */
  armPlacement(): Promise<Placed | null> {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    this.inking = null;
    this.tool = NO_TOOL;
    return new Promise((resolve) => {
      this.tool = { kind: "place" };
      this.placing = resolve;
      this.showCursor();
      this.wake();
    });
  }

  /**
   * Arms a region to copy or save as a picture: the next drag on a page is the
   * region, and the promise answers it, with what its tile is rendered from.
   *
   * The crop's gesture and preview, the outside of the rectangle shaded: what
   * stays in the picture is what is lit. One-shot, and answers `null` when
   * anything else takes the tool, as {@link armPlacement} does; `null` too for
   * a page tpdf made, which no worker renders.
   */
  armRegion(): Promise<Region | null> {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    this.inking = null;
    this.tool = NO_TOOL;
    return new Promise((resolve) => {
      this.tool = { kind: "region" };
      this.regioning = resolve;
      this.showCursor();
      this.wake();
    });
  }

  /** Whether a region to copy or save is armed. For the harness. */
  get regionArmed(): boolean {
    return this.tool.kind === "region";
  }

  /**
   * Arms the measure tool: each drag on a page is a line whose length is shown.
   * Stays armed until Escape or another tool, and what it drew stays after that.
   */
  armMeasure(): void {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    this.inking = null;
    this.tool = { kind: "measure" };
    this.showCursor();
    this.wake();
  }

  /** Whether the measure tool is armed. For the harness. */
  get measureArmed(): boolean {
    return this.tool.kind === "measure";
  }

  /** How many measurements there are, on pages deleted since included. */
  get measureCount(): number {
    return this.measures.count;
  }

  /**
   * Every measurement on a page still in the document, in laid-out points, as it
   * is painted. A getter because the painter cannot be reached where no canvas is.
   */
  get measureLines(): {
    id: number;
    slot: number;
    from: MeasurePoint;
    to: MeasurePoint;
    label: string;
  }[] {
    return this.measures.all.flatMap((line) => {
      const slot = this.pages.slotOfId(line.page);
      if (slot === undefined) return [];
      return [
        {
          id: line.id,
          slot,
          from: this.laidPointOn(slot, line.from),
          to: this.laidPointOn(slot, line.to),
          label: this.measures.label(line, undefined, this.pageNumber),
        },
      ];
    });
  }

  /**
   * Where the newest measurement is, for the question a scale is an answer to:
   * its page's number, or `null` with no line to name.
   */
  get measuredPage(): number | null {
    const line = this.measures.latest((page) => this.pages.slotOfId(page) !== undefined);
    const slot = line ? this.pages.slotOfId(line.page) : undefined;
    return slot === undefined ? null : slot + 1;
  }

  /** Says the newest measurement is really `known` long, for every line on its page. */
  setMeasureScale(known: KnownLength): boolean {
    const line = this.measures.latest((page) => this.pages.slotOfId(page) !== undefined);
    if (!line || !this.measures.setScale(line, known)) return false;
    this.wake();
    return true;
  }

  /** A page's number as the window shows it, or `undefined` once it is deleted. */
  private readonly pageNumber = (page: PageId): number | undefined => {
    const slot = this.pages.slotOfId(page);
    return slot === undefined ? undefined : slot + 1;
  };

  /** How many pages in the document have a scale, their own or another page's. */
  get scaledPages(): number {
    if (!this.measures.anyScale) return 0;
    let count = 0;
    for (let slot = 0; slot < this.pages.length; slot++) {
      const id = this.pages.idOf(slot);
      if (id !== undefined && this.measures.scaled(id)) count++;
    }
    return count;
  }

  /**
   * Whether *Use this page's scale on all pages* has anything to do: a scale on
   * some page, and another page to use it. Not whether the page in view has one,
   * which the command says itself: a greyed entry could not say why.
   */
  get canShareScale(): boolean {
    return this.pages.length > 1 && this.scaledPages > 0;
  }

  /** Gives the scale of the page in view to every other page without its own. */
  async shareMeasureScale(): Promise<void> {
    const slot = this.currentPage();
    const id = this.pages.idOf(slot);
    if (id === undefined) return;
    const measures = this.measures;
    // The other pages convert from the size of this page's units. It was read when
    // the line was drawn, and is read again only if that has not ended or failed.
    const source = measures.scaleSource(id);
    if (source !== undefined && measures.pageUnit(source) === undefined) {
      if (!(await this.preparePageUnit(slot, source))) return;
      if (this.life.ended || this.measures !== measures) return;
    }
    const number = this.pageNumber(id);
    if (number === undefined) return;
    const pages: PageId[] = [];
    for (let at = 0; at < this.pages.length; at++) {
      const page = this.pages.idOf(at);
      if (page !== undefined) pages.push(page);
    }
    const shared = measures.shareScale(id, pages);
    this.wake();
    this.opts.onScaleShared?.(sharedNotice(number, shared));
  }

  get hasDrawingDraft(): boolean {
    return this.inking !== null;
  }

  /** Keep the page order only for a view with a drawing or navigation history. */
  get interaction(): RetainedInteraction | null {
    if (!this.inking && !this.history.canGoBack && !this.history.canGoForward) return null;
    const page = this.inking && this.pages.idOf(this.inking.slot);
    const kind = this.drawArmed;
    const drawing =
      this.inking && page != null && kind ? { page, kind, strokes: this.inking.strokes } : null;
    return { pages: this.pages, history: this.history, drawing };
  }

  restoreInteraction(kept: RetainedInteraction | null): void {
    if (!kept) return;
    if (this.pages.sameOrder(kept.pages)) this.history = kept.history;
    const drawing = kept.drawing;
    if (drawing) {
      const slot = this.pages.slotOfId(drawing.page);
      if (slot !== undefined) {
        this.armDraw(drawing.kind);
        this.inking = { slot, strokes: drawing.strokes };
        this.wake();
      }
    }
    this.opts.onNavigate?.();
  }

  /** The measurements themselves, which the tab keeps while this viewer is gone. */
  get measurements(): Measurements {
    return this.measures;
  }

  /** Takes up the measurements of the tab this viewer is showing. */
  restoreMeasures(measures: Measurements): void {
    this.measures = measures;
    this.wake();
  }

  /** Removes every measurement and scale. Leaves the tool as it is. */
  clearMeasures(): void {
    this.measures.clear();
    this.wake();
  }

  /** One point of a slot's laid-out space, in the file's display space. */
  private filePointOn(slot: number, at: MeasurePoint): MeasurePoint {
    const [x, y] = this.fileRectOn(slot, { left: at.x, top: at.y, right: at.x, bottom: at.y });
    return { x, y };
  }

  /** One point of the file's display space, in a slot's laid-out space. */
  private laidPointOn(slot: number, at: MeasurePoint): MeasurePoint {
    const placed = this.viewRectOn(slot, [at.x, at.y, at.x, at.y]);
    return { x: placed.left, y: placed.top };
  }

  /** Whether a signature placement is armed. For the status line and the harness. */
  get placeArmed(): boolean {
    return this.tool.kind === "place";
  }

  /**
   * Arms the crop tool: the next drag on a page keeps what is inside it.
   *
   * **One-shot, like every drawing tool and unlike the eraser.** A crop replaces
   * whatever crop the page had, so a second drag would undo the first rather
   * than add to it --- there is nothing to accumulate, and a reader who has
   * cropped their page is not still cropping.
   *
   * It arms rather than acting, which is the whole difference from *Crop page to
   * content*: that one measures the ink and needs no gesture, and this one is
   * for the case only the reader can decide --- a figure out of a plate, one
   * column of two, a scan with a hand in the corner.
   *
   * Arming closes an open note, for {@link armDraw}'s reason.
   */
  armCrop(): void {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    this.inking = null;
    this.tool = { kind: "crop" };
    this.showCursor();
    this.wake();
  }

  /**
   * Arms the redaction tool: the next drag marks a region for removal.
   *
   * **The same gesture as {@link armCrop} and the opposite meaning, which is
   * why it is a tool of its own rather than a mode of that one.** A crop hides
   * everything outside the rectangle and can be reset; a redaction is a step
   * towards destroying everything inside it and cannot. Two commands that share
   * a drag but not an outcome must not share a name, an entry in the palette or
   * a preview --- see `paintCropPreview`, where the scrim is inverted so that
   * what is about to go is what is shaded.
   *
   * **It stays armed until Escape, like the eraser and unlike the crop.** It
   * was one-shot until 2026-10-07, on the argument that a tool left armed lets
   * a slipped drag add a region nobody meant. Reported from use: an invoice
   * has a dozen things to take out, and arming the tool again for each was
   * the tedious part of the whole job. The slipped drag costs less than that
   * argument assumed, because marking destroys nothing: the region is a row in
   * the review list, a separate undo, and one right-click from being removed.
   * A page has one crop, so the crop is still spent by its drag.
   *
   * Marking destroys nothing. `docs/PLAN.md` §6 splits marking from applying
   * precisely so that a reader looks at the list before anything is removed.
   *
   * Arming closes an open note, for {@link armDraw}'s reason.
   */
  armRedact(): void {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    this.inking = null;
    this.tool = { kind: "redact" };
    this.showCursor();
    this.wake();
  }

  /**
   * Arms the eraser: the next drag takes what its nib crosses.
   *
   * **It stays armed, and there is no finishing key.** Ink needed Enter because
   * its strokes pile into one mark and something has to say the drawing is
   * done; a sweep is complete when the reader lifts the pointer, so each one
   * commits on its own and the next one can start immediately. Escape puts it
   * away, which is the same key that abandons a drawing and means the same
   * thing.
   *
   * **From a drawing it takes whole strokes, not parts of them.** Sweeping
   * across the middle of a line removes that line, rather than splitting it in
   * two and leaving a gap --- which is what a pen-and-paper eraser does and is
   * not what this is. Splitting would mean rewriting `/InkList` into more
   * strokes than the reader drew and re-deriving the appearance around a hole;
   * it is a real feature and it is not this one.
   *
   * ⚠ **And it takes every other kind whole, which this comment used to argue
   * against.** It read: *"Only drawings are erasable. A sweep over a highlight
   * does nothing, because a highlight has no strokes to take and making the
   * eraser remove whole marks of any kind would be a second, much more
   * destructive command wearing the same cursor --- Remove mark already exists
   * and says what it does."* Every clause of that is still true except the
   * conclusion. *Remove mark* does exist and is kept: it takes the mark whose
   * note is **open**, which is the mark a reader has already named, and it is
   * chosen from a menu with the pointer somewhere else entirely. What it cannot
   * be is *aimed* --- and reaching a highlight through it means opening a form
   * first, on a target as small as a 24-point icon. The nib is the aimed route,
   * and "much more destructive" is answered by the sweep being one press of
   * undo away and by the preview showing what is about to go while the pointer
   * is still down.
   *
   * That paragraph had also been **orphaned** since the crop tool landed: a
   * second doc comment was inserted between it and this method, so it
   * documented nothing and TypeScript said nothing about it. See the trap.
   *
   * Arming closes an open note, for {@link armDraw}'s reason.
   */
  armErase(): void {
    if (this.markNote.openId !== null) this.closeMark();
    if (this.notes.openId !== null) this.closeComment();
    this.inking = null;
    this.tool = { kind: "erase" };
    this.showCursor();
    this.wake();
  }

  /**
   * Adds everything within the nib of `(x, y)` to the sweep.
   *
   * A drawing loses the strokes the nib touched and keeps the rest; every other
   * kind is taken whole, because it has no parts. Which of the two a mark gets
   * is {@link isPath}, the same predicate the painter asks --- so what the
   * eraser treats as strokes is by construction what the reader sees drawn as
   * strokes.
   *
   * Reads both geometries through {@link viewStrokesOf} and {@link viewQuadsOf},
   * so the comparison happens in the space the reader is pointing at rather than
   * the page's own --- which is what lets {@link ERASER_RADIUS} be a fixed number
   * of screen pixels at every zoom.
   *
   * **It can only reach the reader's own marks.** `this.marks` is the edit
   * model's, and a comment annotation the file arrived with is not in it, so a
   * sweep across somebody else's sticky note does nothing to the document. That
   * is a property of what this loop is over rather than a check, and it is the
   * behaviour to keep: the eraser is a tool for taking back your own marks.
   */
  private sweep(x: number, y: number): void {
    const swept = this.doomed;
    if (!swept) return;
    // **From where the nib was to where it is**, not the point it is at. A
    // pointer reports at the display's rate and a hand crosses several strokes
    // between two reports; testing the samples alone let a quick sweep down a
    // column of three strokes take the outer two and leave the middle one.
    const from = swept.last;
    const to = { x, y };
    swept.last = to;
    const nib = ERASER_RADIUS / this.zoom;
    for (const mark of this.marks) {
      if (!isPath(mark.kind)) {
        const placed = this.viewQuadsOf(mark);
        if (!placed || placed.slot !== swept.slot) continue;
        if (placed.quads.some((quad) => quadSwept(quad, from, to, nib))) {
          swept.whole.add(mark.id);
        }
        continue;
      }
      const inked = this.viewStrokesOf(mark);
      if (!inked || inked.slot !== swept.slot) continue;
      for (const [index, stroke] of inked.strokes.entries()) {
        if (!strokeSwept(stroke, from, to, nib)) continue;
        let taken = swept.marks.get(mark.id);
        if (!taken) {
          taken = new Set();
          swept.marks.set(mark.id, taken);
        }
        taken.add(index);
      }
    }
  }

  /** Whether the eraser is armed. For the menu's enablement and the harness. */
  get eraseArmed(): boolean {
    return this.tool.kind === "erase";
  }

  /**
   * What the sweep in progress has taken, or `null` when the eraser is not
   * armed.
   *
   * `ViewerStatus.erasing` is this, for the reason {@link drawnStrokes} gives:
   * a second expression computing the same thing is a copy that a mutation can
   * break in one place and not the other.
   *
   * Two zeroes is armed-and-nothing-swept, which is a mode the window says out
   * loud.
   */
  get swept(): { strokes: number; marks: number } | null {
    if (this.tool.kind !== "erase") return null;
    let strokes = 0;
    for (const taken of this.doomed?.marks.values() ?? []) strokes += taken.size;
    return { strokes, marks: this.doomed?.whole.size ?? 0 };
  }

  /**
   * Drops the armed tool and any drag in progress.
   *
   * Safe with nothing armed, which is what lets Escape call it without asking
   * first. {@link PointerDrag.cancel} reports the drag as not committed, so a
   * box half-drawn when Escape is pressed is not written.
   */
  cancelDraw(): void {
    this.drawDrag.cancel();
    // The crop's drag goes with it. This method is "drop whatever tool is
    // armed" --- which is what Escape means and what every caller wants --- so a
    // third named method would only leave Escape asking which of three was live.
    this.cropDrag.cancel();
    this.measureDrag.cancel();
    // Whichever of the tools was armed, in one assignment: the crop, the
    // redaction, the eraser and every drawing kind are one field, so there is
    // nothing here to forget. The eraser is in that list deliberately --- it
    // stays armed between sweeps, so it is the one a reader can be left in.
    this.tool = NO_TOOL;
    this.cropDrawing = null;
    this.drawing = null;
    // Everything drawn goes with it. Escape means "abandon this" and it has
    // meant that here since the box, so a drawing of six strokes is discarded
    // by it exactly as a half-dragged rectangle is --- which is why the finish
    // gesture had to be a *different* key rather than a second Escape.
    this.inking = null;
    this.doomed = null;
    this.showCursor();
    this.wake();
  }

  /**
   * Drops the armed comment where a reader with no pointer would want it.
   *
   * {@link commentAt}'s no-point answer --- the top-left of the part of the
   * current page that is actually on screen, inset by the icon's own size ---
   * routed through the same {@link ViewerOptions.onDrawn} a press produces, so
   * the mark is made by one path however the reader asked for it. Two paths
   * would be two answers to "what does placing a comment do", and the note box
   * opening afterwards is the half that would drift first.
   *
   * Spends the tool, like a press does. A reader who has placed their comment is
   * not still in placing mode, and Escape is not the way out of a thing that
   * already happened.
   */
  private placeComment(): void {
    const where = this.commentAt(null);
    if (this.tool.kind === "draw") this.tool = NO_TOOL;
    this.showCursor();
    this.wake();
    if (!where) return;
    // Never a stamp: a comment is placed by a click and a stamp by a drag, so
    // this path cannot be reached with a stamp armed.
    this.opts.onDrawn?.(
      "note",
      where.page,
      { quads: where.quads, strokes: [], width: this.nib },
      null,
    );
  }

  /**
   * Ends the drawing in progress and sends it as one mark.
   *
   * **Enter, and it had to be its own key.** Escape already means abandon, and
   * a mode a reader can only leave by throwing away what they made is not a
   * mode they will use twice. The two are the pair every application uses for
   * "done" and "cancel", which is what makes an unlabelled mode learnable ---
   * and the status line names both while a drawing is live, because a mode
   * nobody can see is the one thing the box's one-shot design existed to rule
   * out.
   *
   * Does nothing with no drawing in progress, so the key falls through to
   * whatever else claims it. The caller does not have to ask first.
   */
  finishDrawing(): void {
    const made = this.inking;
    if (!made || made.strokes.length === 0) return;
    // A polygon or a polyline is its corners, and one with too few is not yet
    // a shape: Enter does nothing until there are enough.
    const kind = this.drawArmed ?? "ink";
    if (placesCorners(kind) && (made.strokes[0]?.length ?? 0) < leastCorners(kind)) return;
    const id = this.pages.idOf(made.slot);
    this.inking = null;
    if (this.tool.kind === "draw") this.tool = NO_TOOL;
    this.showCursor();
    this.wake();
    // A page that went while the drawing was being made --- deleted from under
    // it, or the document replaced. The strokes are dropped rather than sent to
    // whatever moved into that slot, which is the same reasoning `Annotate`
    // carries a page *id* for. {@link setPages} is what keeps the slot read
    // above on the page that was drawn on, and drops the drawing with its page;
    // this is what is left for a slot that is in no document at all.
    if (id === undefined) return;
    this.opts.onDrawn?.(
      kind,
      id,
      {
        quads: [],
        strokes: made.strokes.map((stroke) => stroke.flatMap(({ x, y }) => [x, y])),
        width: this.nib,
      },
      // Never a stamp: ink and corners are finished with Enter, a stamp with a drag.
      null,
    );
  }

  /**
   * Strokes in the drawing being made, or `null` when none is being made.
   *
   * **`ViewerStatus.drawing` is this, not a second reading of the same state.**
   * Written as its own expression in the status it was a copy of a distinction,
   * and a mutation that stopped filling the status field survived every test ---
   * because the tests asked the viewer and the window reads the status, and the
   * two were one line apart. One accessor, used by both, has nothing to drift.
   *
   * Zero is armed-with-nothing-drawn and is not `null`: the next press draws,
   * which is a mode, and the window says so.
   */
  get drawnStrokes(): number | null {
    if (this.drawArmed !== "ink") return null;
    return this.inking?.strokes.length ?? 0;
  }

  /** Corners placed so far; {@link ViewerStatus.corners}. */
  get placedCorners(): number | null {
    if (!placesCorners(this.drawArmed)) return null;
    return this.inking?.strokes[0]?.length ?? 0;
  }

  /** The armed tool, or `null`. For the menu's enablement and the harness. */
  get drawArmed(): MarkKind | null {
    return this.tool.kind === "draw" ? this.tool.mark : null;
  }

  /** Whether the crop tool is armed. For the status line and the harness. */
  get cropArmed(): boolean {
    return this.tool.kind === "crop";
  }

  /**
   * Whether the redaction tool is armed. For the status line and the harness.
   *
   * Separate from {@link cropArmed} for {@link cropPreview}'s reason: an
   * accessor answering from whichever of the two is set would be a check unable
   * to tell a crop from a redaction, and those are the two this application can
   * most plausibly confuse.
   */
  get redactArmed(): boolean {
    return this.tool.kind === "redact";
  }

  /**
   * The crop being dragged, in the page's laid-out space. For the harness.
   *
   * Separate from {@link drawPreview} because the two states are separate, and
   * a single accessor answering from whichever is set would be a check unable
   * to tell a crop from a box --- which is exactly the confusion this gesture
   * could plausibly ship with.
   */
  get cropPreview(): { slot: number; from: Point; to: Point } | null {
    return this.cropDrawing;
  }

  /** The rectangle being dragged, in the page's laid-out space. For the harness. */
  get drawPreview(): { slot: number; from: Point; to: Point } | null {
    const live = this.drawing;
    if (!live?.fileSpace) return live;
    return {
      slot: live.slot,
      from: this.laidPointOn(live.slot, live.from),
      to: this.laidPointOn(live.slot, live.to),
    };
  }

  /**
   * Puts the right pointer over the surface.
   *
   * One place, because there are now two things that change it and they are not
   * ordered: a crosshair while a tool is armed, a hand over a link, the
   * platform's own otherwise. Written as a single assignment rather than two
   * handlers each clearing the other, which is how a cursor gets stuck.
   */
  private showCursor(): void {
    // **The ghost is dropped here, and here is the only place that can be
    // trusted to do it.** Five sites disarm the tool --- arming, cancelling,
    // finishing a drawing, spending a one-shot tool, and a `pointercancel` ---
    // and every one of them calls this, because every one of them changes what
    // the pointer means. Clearing at each instead would be five copies of one
    // rule, and the sixth site is the one that forgets.
    //
    // Only when nothing is armed, and the condition is load-bearing rather than
    // an optimisation: {@link onHover} calls this whenever the pointer crosses a
    // link's edge, *after* recording the position, so an unconditional clear
    // would blank the ghost for a frame every time the reader passed over a
    // link. A stale position cannot survive a disarm, since a disarm is what
    // this branch runs on.
    if (this.tool.kind !== "draw") this.armedAt = null;
    this.surfaceHost.style.cursor = this.panFrom
      ? // **First, and it outranks an armed tool deliberately.** A middle-drag
        // is happening *now* and the tool is a statement about what the next
        // primary press will do, so showing the crosshair through a pan would
        // describe a gesture the reader is not making. It is also the only one
        // of the four that ends by itself, on the button coming up.
        "grabbing"
      : this.tool.kind === "redact" && this.overRedactText
        ? "text"
        : this.tool.kind === "draw" ||
            this.tool.kind === "crop" ||
            this.tool.kind === "redact" ||
            this.tool.kind === "place" ||
            this.tool.kind === "region" ||
            this.tool.kind === "measure"
          ? "crosshair"
          : this.overLink
            ? "pointer"
            : "";
  }

  private textEdits: readonly TextChange[] = [];

  /**
   * Adopts the pending replacements, repainting and re-extracting the pages
   * whose words changed.
   *
   * **Resolved through the slot, not through the opened document's cache.** A
   * replacement's page number is a page number of whichever document its page
   * is drawn from, so the cache it belongs in is {@link textAt}'s answer for
   * that slot --- the one place in this class that decides which document a
   * slot's words come from, so that nothing here can disagree with the tile
   * and search paths about it. Before inserted pages existed the two were the
   * same cache and the same number; they are not any more, and asking the
   * opened file's cache would drop its page `n` and leave the inserted page
   * showing the words it had.
   *
   * A change whose page is no longer in the document invalidates nothing:
   * there is no slot to repaint, and its entry comes back through here the
   * moment an undo puts the page back, because the journal reports the
   * replacement again with it.
   */
  setTextEdits(
    changes: readonly TextChange[],
    onChange?: (pages: readonly TextPage[]) => void,
  ): boolean {
    const changed = changedTextPages(this.textEdits, changes);
    this.textEdits = changes;
    // Even replacing a word with itself consumes this one update.
    const adjusted = this.adjustedScope;
    this.adjustedScope = null;
    if (!changed.length) return false;
    const scoped = new Set(this.searchScope?.map((range) => range.page));
    const affectedSources = new Set<string>();
    let repeated = false;
    const sourcePages = new Map<number | undefined, Set<number>>();
    for (const at of changed) {
      const pages = sourcePages.get(at.source) ?? new Set<number>();
      pages.add(at.page);
      sourcePages.set(at.source, pages);
    }
    for (const [slot, view] of this.pages.pages.entries()) {
      const source = view.source;
      const affected =
        "baseline" in source
          ? sourcePages.get(undefined)?.has(source.baseline)
          : "imported" in source &&
            sourcePages.get(source.imported.source)?.has(source.imported.page);
      if (!affected) continue;
      if (scoped.has(slot)) {
        // A hit names one slot, but the edit follows its source into every copy.
        const at = this.pages.addressOf(slot, this.opts.doc);
        const key = at ? `${at.doc}/${at.page}` : `slot/${slot}`;
        if (affectedSources.has(key)) repeated = true;
        affectedSources.add(key);
      }
      this.a11y.invalidatePage(slot);
      const text = this.textAt(slot);
      if (text) text.cache.invalidatePage(text.placement);
      this.scroller.invalidatePage(slot);
    }
    // Undo, edits from another view and partial replacements give no mapping
    // of old offsets to new ones. Never widen such a search to the whole file.
    if (affectedSources.size && (repeated || this.searchScope !== adjusted)) this.clearSearch();
    onChange?.(changed);
    this.clearSelection();
    if (this.searcher.query) this.search(this.searcher.query);
    this.wake();
    return true;
  }

  private fieldEdits: readonly FieldEdited[] = [];

  /**
   * Adopts the pending changes to the file's fields, repainting the pages
   * whose fields changed: the page picture is drawn with a field where a
   * reader moved it, so a picture drawn before the move is out of date.
   *
   * By the page of the file and not by the first slot showing it, because a
   * copied page is drawn from the same page of the file and shows the same
   * field. `widgets` is empty until the form has been read, and then the
   * changes are only remembered: nothing has been drawn without them.
   */
  setFieldEdits(
    widgets: readonly Pick<import("./forms").FormWidget, "widget" | "object" | "page">[],
    fields: readonly FieldEdited[],
  ): boolean {
    const pages = redrawn(widgets, this.fieldEdits, fields);
    this.fieldEdits = fields;
    if (!pages.length) return false;
    for (let slot = 0; slot < this.pages.length; slot++) {
      const source = this.pages.sourceOf(slot);
      if (source !== undefined && pages.includes(source)) this.scroller.invalidatePage(slot);
    }
    this.wake();
    return true;
  }

  /** Scroll to a rectangle from the opened file after applying the current crop and rotation. */
  scrollToFileRect(slot: number, rect: readonly [number, number, number, number]): void {
    this.scrollToDestination(slot, Math.max(0, this.viewRectOn(slot, rect).top));
  }

  showForm(widget: Pick<import("./forms").FormWidget, "page" | "display_rect">): void {
    const slot = this.pages.slotOf(widget.page);
    if (slot !== undefined) {
      this.scrollToFileRect(slot, widget.display_rect);
    }
  }

  /**
   * Places a text run of the page with this **identity** under current crop
   * and rotation.
   *
   * **By id rather than by page number**, which {@link formAnchor} cannot be:
   * a field carries the number of the page of the opened file it is on, and a
   * text run carries the number of a page of whichever document it is drawn
   * from. Those two numbering systems collide the moment a reader inserts
   * pages, and an id belongs to exactly one page --- so the editor holds the
   * id it opened on and every hit target is placed from it.
   */
  textAnchor(
    page: PageId,
    rect: readonly [number, number, number, number],
  ): (Anchor & { clip: string; scale: number }) | null {
    const slot = this.pages.slotOfId(page);
    if (slot === undefined) return null;
    return this.anchorIn(slot, rect);
  }

  /** Places a field under current crop and rotation. */
  formAnchor(
    widget: Pick<import("./forms").FormWidget, "page" | "display_rect">,
  ): (Anchor & { clip: string; scale: number }) | null {
    const slot = this.pages.slotOf(widget.page);
    if (slot === undefined) return null;
    return this.anchorIn(slot, widget.display_rect);
  }

  /** One rectangle of a slot's page, on screen. Both anchors' whole body. */
  private anchorIn(
    slot: number,
    rect: readonly [number, number, number, number],
  ): (Anchor & { clip: string; scale: number }) | null {
    const box = this.viewRectOn(slot, rect);
    const origin = this.scroller.pageOrigin(slot);
    const size = this.laidSize(slot);
    if (box.right <= 0 || box.bottom <= 0 || box.left >= size.width || box.top >= size.height)
      return null;
    const clip = [
      Math.max(0, -box.top),
      Math.max(0, box.right - size.width),
      Math.max(0, box.bottom - size.height),
      Math.max(0, -box.left),
    ]
      .map((value) => `${value * this.zoom}px`)
      .join(" ");
    return {
      scale: this.zoom,
      clip: `inset(${clip})`,
      left: origin.left + box.left * this.zoom,
      top: origin.top + box.top * this.zoom - this.scrollTop,
      right: origin.left + box.right * this.zoom,
      bottom: origin.top + box.bottom * this.zoom - this.scrollTop,
    };
  }

  /**
   * Where one of the reader's own marks is on screen, or `null`.
   *
   * The viewer's own placement, not a second computation: it is what the note
   * box hangs off, so it already carries the crop and both rotations. A window
   * check sampling {@link overlaySurface} needs exactly this rectangle and
   * deriving it independently would be a second implementation of the same
   * turn, which is the drift this repository has a trap about.
   */
  markAnchor(id: number): Anchor | null {
    const mark = this.markById(id);
    return mark ? this.anchorForMark(mark) : null;
  }

  /** The mark whose note is open, or -1. For the check harness and the menu. */
  get markOpen(): number {
    return this.markNote.openId ?? -1;
  }

  /** What the open note's box holds. For the check harness. */
  get markNoteText(): string {
    return this.markNote.text;
  }

  get openMarkDraft() {
    const id = this.markNote.openId;
    return id === null ? null : { id, ...this.markNote.body };
  }

  /** The note editor's text field, so a harness can ask what has the keyboard. */
  get markNoteField(): CommentField {
    return this.markNote.field;
  }

  /** The note editor's element, so the check harness can look at it. */
  get markPopup(): HTMLElement {
    return this.markNote.node;
  }

  /**
   * Opens the note on one of the reader's own marks.
   *
   * **It scrolls to the mark when the mark is off screen**, exactly as
   * {@link showComment} does and for the same reason: a page being visible is
   * not the mark being visible, and a note anchored below the window clamps
   * itself into view and points at nothing. This did not, and said so --- "every
   * route in is a press on the mark itself, so it is on screen by construction.
   * The day a panel lists these, that stops being true and this needs the same
   * treatment." {@link stepMark} is that day. A press is unaffected: a mark you
   * can press is on screen, so the test below is false for it.
   *
   * `focus` moves the keyboard into the note field. True from a press, which is
   * a reader reaching for a mark in order to type on it; false from the walk,
   * where the reader is looking rather than writing --- and where taking the
   * keyboard would strand them, since the guard at the top of {@link onKeyDown}
   * means the next press of the walk key would go to the field and do nothing.
   */
  showMark(id: number, focus = true): void {
    if (this.notes.openId !== null) {
      this.notes.closeAll(true, () => this.showMark(id, focus));
      return;
    }
    const mark = this.markById(id);
    if (!mark) return;
    const where = this.anchorForMark(mark);
    if (!where) return;
    const height = this.viewportSize().height;
    if (where.bottom < 0 || where.top > height) {
      this.scrollToDestination(this.pages.slotOfId(mark.page) ?? 0, this.markTopPt(mark));
    }
    // Re-read after the scroll above, which moves it.
    const at = this.anchorForMark(mark);
    if (!at) return;
    this.markNote.show(mark, at, focus, this.pickableWith(mark));
    this.wake();
  }

  /**
   * Whether a press with Shift on another mark would arrange it with this one.
   *
   * Two things, and the box's line about Shift is shown only with both: this
   * is the one mark picked, since with none picked a press with Shift starts
   * with the other mark alone, and with several the bar is already there; and
   * its page has another placed rectangle to press. The mark's own kind is
   * not asked, because only a placed rectangle is ever picked.
   */
  private pickableWith(mark: MarkView): boolean {
    if (this.arranging.count !== 1 || !this.arranging.has(mark.id)) return false;
    return this.marks.some(
      (other) => other.id !== mark.id && other.page === mark.page && isResizable(other.kind),
    );
  }

  /** The line about Shift in the note box, so the check harness can look at it. */
  get markTogetherLine(): HTMLElement {
    return this.markNote.togetherLine;
  }

  /** The arrange bar's element, so the check harness can look at it. */
  get arrangeBarNode(): HTMLElement {
    return this.arrangeBar.node;
  }

  /** The arrange bar's buttons with the command each stands for. For the check harness. */
  get arrangeBarButtons(): readonly { id: string; button: HTMLButtonElement }[] {
    return this.arrangeBar.buttons;
  }

  /**
   * Keeps the arrange bar beside the picked marks, or takes it away.
   *
   * Every frame, as {@link syncMark} is. With the note box open the bar steps
   * aside: see `arrangebar.ts`'s `sync`.
   */
  private syncArrangeBar(): void {
    const at: Anchor[] = [];
    for (const id of this.arranging.list()) {
      const mark = this.markById(id);
      const anchor = mark ? this.anchorForMark(mark) : null;
      if (anchor) at.push(anchor);
    }
    this.arrangeBar.sync(at, this.markNote.openId !== null);
  }

  /**
   * Points from the displayed page's top to a mark's topmost edge.
   *
   * The page's top for a mark with no rectangles, which is the honest reading of
   * "somewhere on this page" --- and not `Math.min()` of nothing, which is
   * `Infinity` and would scroll to the end of the document. The walk cannot
   * produce such a mark, since `markWalk` drops it, and a press could not
   * either, having nothing to hit. A saved file reopened is the case neither of
   * those covers.
   */
  private markTopPt(mark: MarkView): number {
    const placed = this.viewQuadsOf(mark);
    if (!placed || placed.quads.length === 0) return 0;
    return Math.max(0, Math.min(...placed.quads.map((quad) => quad.top)));
  }

  /**
   * Moves the reader to the next mark of their own, or the previous one.
   *
   * The only way to reach a mark without a pointer. Until this existed the
   * pointer was it: a highlight's note could not be read, edited or taken off
   * from the keyboard at all, which `docs/PLAN.md` had recorded as outstanding
   * through two increments.
   *
   * It **opens the note** rather than drawing a focus ring the way the link walk
   * does, and the asymmetry is the point. A link is a thing you go *through*, so
   * focusing it and following it are two steps; a mark is a thing you go *to*,
   * and everything a reader can do with one --- read the note, change it, take
   * the mark off --- is in the box. A ring would be a step that only ever
   * precedes opening the box.
   *
   * The keyboard stays on the page, so repeated presses walk. Enter moves it
   * into the note; see {@link onKeyDown}.
   *
   * Same two starting points and the same refusal to wrap as
   * {@link stepAlong} --- it is the same function.
   */
  stepMark(direction: 1 | -1): boolean {
    const walk = markWalk(this.marks, this.pages);
    if (walk.length === 0) {
      this.opts.onError?.(TEXT().nothingMarked);
      return false;
    }
    const from = walk.find((item) => item.id === this.markNote.openId) ?? null;
    const next = stepAlong(walk, from, this.walkPosition, direction);
    if (!next) {
      this.opts.onError?.(direction === 1 ? TEXT().noFurtherMarks : TEXT().noEarlierMarks);
      return false;
    }
    this.showMark(next.id, false);
    return true;
  }

  /**
   * Takes the mark whose note is open off the page.
   *
   * The one implementation, reached from the popup's own button and from the
   * Edit menu --- which is why it reads the open note for its subject rather
   * than taking an id: both callers mean *this* mark, and an id parameter would
   * let them mean different ones.
   *
   * Closed **without committing**, because the note is going with the mark: a
   * commit here would journal a note onto a highlight that the next command
   * deletes, and the reader would have to undo twice.
   */
  removeOpenMark(): void {
    const id = this.markNote.openId;
    if (id === null) return;
    this.markNote.hide(false);
    this.opts.onMarkRemove?.(id, 0);
    this.root.focus();
  }

  /** Whether there is a mark to remove: one whose note is open, or one that is picked. */
  get canRemoveMark(): boolean {
    return this.markNote.openId !== null || this.arranging.count > 0;
  }

  /**
   * The marks a removal, a copy or a cut means: the one whose note is open,
   * or with none open the picked ones. {@link removeMarks}'s choice, so a cut
   * removes what it copied.
   */
  namedMarks(): readonly number[] {
    return this.markNote.openId !== null ? [this.markNote.openId] : this.arranging.list();
  }

  /**
   * Takes the mark whose note is open off the page, or with no note open the
   * picked rectangles, all under one gesture so that one undo brings them
   * back. `false` when there was nothing to remove.
   */
  removeMarks(): boolean {
    if (this.markNote.openId !== null) {
      this.removeOpenMark();
      return true;
    }
    const picked = [...this.arranging.list()];
    if (picked.length === 0) return false;
    const sweep = picked.length > 1 ? this.gesture() : 0;
    this.arranging.clear();
    this.pickedChanged();
    for (const id of picked) this.opts.onMarkRemove?.(id, sweep);
    return true;
  }

  /**
   * Draws the mark whose note is open in `color`.
   *
   * {@link removeOpenMark}'s shape and its argument: the open note is where a
   * reader says which mark they mean, so the `Colour:` commands --- chosen from
   * a palette with the pointer somewhere else entirely --- hand the question
   * back here rather than carrying an id.
   *
   * **Answers whether it did anything**, which the removal does not need to:
   * the caller sets the colour for new marks either way, and a `false` is how it
   * knows there was nothing open to recolour rather than having to ask twice.
   * Nothing is sent for a mark that is already that colour, which is the same
   * comparison the swatch row makes and is made here for the same reason ---
   * an undo step that changes nothing is worse than no command at all.
   *
   * **`null` is the mark's own kind's colour**, which is what the default swatch
   * means and is resolved here rather than by the caller: the kind is the mark's
   * and the mark is the one this method just found. A caller resolving it would
   * have to look up a mark it addressed by not naming.
   */
  recolorOpenMark(color: MarkColor | null): boolean {
    const id = this.markNote.openId;
    if (id === null) return false;
    const mark = this.markById(id);
    if (!mark) return false;
    if (!canRecolorMark(mark)) return false;
    const want = colorFor(mark.kind, color);
    if (sameColor(mark.color, want)) return false;
    this.opts.onMarkRecolor?.(id, want);
    return true;
  }

  private settlingNotes: Promise<void> | null = null;

  /** A save or a tab change waits until both popup editors have committed. */
  settleNotes(restoreFocus = true, beforeClose?: Promise<unknown>): Promise<void> {
    return (this.settlingNotes ??= Promise.all([
      this.markNote.settleDraft(restoreFocus, beforeClose),
      this.notes.settleDraft(restoreFocus),
    ])
      .then(() => {})
      .finally(() => {
        this.settlingNotes = null;
      }));
  }

  saveOpenMarkDraft(): Promise<void> {
    return this.markNote.saveDraft();
  }

  get hasNoteDraft(): boolean {
    return this.markNote.hasDraft || this.notes.hasDraft;
  }

  /** Closes the note editor, committing what was typed in it. */
  closeMark(restoreFocus = true): void {
    if (this.markNote.openId === null) return;
    this.markNote.hide(true, () => {
      if (restoreFocus) this.root.focus();
    });
  }

  /**
   * Keeps an open note against the mark it belongs to.
   *
   * The mark half of {@link syncComment}, with one difference that is not
   * cosmetic: a mark can be *removed* under the box --- by an undo, or by a page
   * deletion --- and the note is then closed **without committing**. Sending
   * what was typed would be refused by the model, and the reader would see an
   * error for a highlight they took off themselves.
   */
  private syncMark(visible: readonly number[]): void {
    const id = this.markNote.openId;
    if (id === null) return;
    // Through the index rather than a scan of the whole list: this runs every
    // frame a note is open, and the same lookup is what the note's own
    // callbacks make.
    const mark = this.markById(id);
    if (!mark) {
      this.markNote.hide(false);
      this.root.focus();
      return;
    }
    const at = this.anchorForMark(mark);
    if (!at || !visible.includes(this.pages.slotOfId(mark.page) ?? -1)) {
      if (this.markNote.canCloseOnScroll) this.closeMark();
      return;
    }
    this.markNote.place(at);
    this.markNote.offerTogether(this.pickableWith(mark));
  }

  private readonly recovery = new SearchRecovery();

  get hasRecognisedText(): boolean {
    return this.recovery.size > 0;
  }

  /** Recognise the file page currently shown. The caller holds document edits
   * while this runs; OCR boxes describe whole words, including partial hits. */
  async recognisePage(slot: number, language: string | null): Promise<number> {
    const pages = this.pages;
    const at = this.textAt(slot);
    if (!at) throw new Error(TEXT().nothingToRecognise);
    const text = await call("recognise_page", { doc: at.doc, page: at.page, language });
    if (this.life.ended || this.pages !== pages) throw new Error(TEXT().pageChanged);
    if (!text.codes.length) throw new Error(TEXT().noWordsRecognised);
    this.recovery.put(at.doc, at.page, text);
    for (const visible of this.a11y.present) {
      const source = pages.addressOf(visible, this.opts.doc);
      if (source?.doc === at.doc && source.page === at.page) this.a11y.invalidatePage(visible);
    }
    for (let slot = 0; slot < pages.length; slot++) {
      const placement = this.textAt(slot, pages);
      if (placement?.doc === at.doc && placement.page === at.page) {
        placement.cache.invalidatePage(placement.placement);
      }
    }
    this.clearSelection();
    if (this.searchScope && !this.restorableSearchScope) this.clearSearch();
    else if (this.searcher.query) this.search(this.searcher.query);
    this.wake();
    return text.codes.length;
  }

  /** Any document edit can change pixels or their coordinates. */
  clearRecognition(): void {
    if (!this.recovery.size) return;
    for (let slot = 0; slot < this.pages.length; slot++) {
      const at = this.textAt(slot);
      if (at && this.recovery.has(at.doc, at.page)) {
        at.cache.invalidatePage(at.placement);
        this.a11y.invalidatePage(slot);
      }
    }
    // Test the old offsets while recovery still knows which pages used OCR.
    if (this.searchScope && !this.restorableSearchScope) this.clearSearch();
    this.recovery.clear();
    this.clearSelection();
    if (this.searcher.query) this.search(this.searcher.query);
    this.wake();
  }

  /**
   * The cache that holds a slot's text, and the page of that cache's document.
   *
   * The opened document's own cache for one of its pages, the other file's for
   * a page inserted from it, and `undefined` for a page tpdf made --- which no
   * worker can extract text from, because there is no page of any file to ask
   * about. Every text question in this class goes through here, so the three
   * cannot disagree about which document a slot's words belong to.
   */
  private textAt(
    slot: number,
    pages: PageMap = this.pages,
  ): { cache: TextCache; doc: number; page: FilePage; placement: TextPlacement } | undefined {
    const at = pages.addressOf(slot, this.opts.doc);
    const id = pages.idOf(slot);
    return at && id !== undefined
      ? { cache: this.textOf(at.doc), doc: at.doc, page: at.page, placement: `placement:${id}` }
      : undefined;
  }

  /** The text cache of the document open under `doc`, made on first use. */
  private textOf(doc: number): TextCache {
    if (doc === this.opts.doc) return this.text;
    let cache = this.otherText.get(doc);
    if (!cache) {
      cache = new TextCache(doc, this.recovery.text);
      // Into the view the other caches are in, or its first answer would be
      // turned differently from the page beside it.
      cache.setTurns(this.turns);
      this.otherText.set(doc, cache);
    }
    return cache;
  }

  /** A page's text as the view shows it, or `null` if it has not arrived. */
  textOn(slot: number): PageText | null {
    const at = this.textAt(slot);
    return at ? at.cache.peek(at.placement) : null;
  }

  /** Each source document is checked once per comparison, including imported pages. */
  comparisonText(): (slot: number) => Promise<PageText | null> {
    const mappings = new Map<number, PageMapping[]>();
    return async (slot) => {
      const text = await this.loadText(slot);
      const at = this.pages.addressOf(slot, this.opts.doc);
      if (text && at && !this.recovery.has(at.doc, at.page)) {
        let mapping = mappings.get(at.doc);
        if (!mapping) {
          mapping = await call("document_mapping", { doc: at.doc });
          mappings.set(at.doc, mapping);
        }
        const verdict = mapping[at.page];
        if (!verdict || verdict.truncated) throw new Error(TEXT().comparisonUnknown(slot + 1));
        if (text.codes.length && verdict.guessing > 0)
          throw new Error(TEXT().comparisonGuessed(slot + 1));
      }
      return text;
    };
  }

  /**
   * A page's text as the view shows it, fetching it if it is not here.
   *
   * `null` without a round trip for a page tpdf made, which no worker can
   * extract text from because there is no page of the file to ask about.
   */
  private loadOn(slot: number): Promise<PageText | null> {
    const at = this.textAt(slot);
    return at ? at.cache.load(at.page, at.placement) : Promise.resolve(null);
  }

  /** {@link loadOn}, in the document's own space. */
  private loadUnturnedOn(slot: number): Promise<PageText | null> {
    const at = this.textAt(slot);
    return at ? at.cache.loadUnturned(at.page, at.placement) : Promise.resolve(null);
  }

  /** Where a pointer event falls, in one page's own point space. */
  private pointFrom(
    event: PointerEvent,
  ): { page: number; text: PageText; x: number; y: number } | null {
    const bounds = this.root.getBoundingClientRect();
    const docY = event.clientY - bounds.top + this.scrollTop;
    const page = this.scroller.pageAtPoint(event.clientX - bounds.left, docY);

    const text = this.textOn(page);
    if (!text) {
      this.requestText(page);
      return null;
    }

    const origin = this.scroller.pageOrigin(page);
    return {
      page,
      text,
      x: (event.clientX - bounds.left - origin.left) / this.zoom,
      y: (docY - origin.top) / this.zoom,
    };
  }

  /**
   * Turns a pointer event into a caret.
   *
   * Returns `null` while the page's text has not arrived --- and asks for it, so
   * the next attempt can succeed. A drag that begins before the text lands
   * therefore does nothing until it does, rather than anchoring at character
   * zero and selecting the whole page on the first move.
   */
  private caretFrom(event: PointerEvent): Caret | null {
    const point = this.pointFrom(event);
    if (!point) return null;
    return { page: point.page, index: caretAt(point.text, point.x, point.y) };
  }

  /**
   * The word or line under a pointer, for a granular drag.
   *
   * Asks for the character under the pointer rather than the caret beside it:
   * the caret after a word's last glyph names the space that follows, so a word
   * selection built on one selects the gap. See `nearestChar`.
   */
  private unitFrom(event: PointerEvent): { page: number; from: number; to: number } | null {
    const point = this.pointFrom(event);
    if (!point) return null;
    const index = nearestChar(point.text, point.x, point.y);
    if (index < 0) return null;
    const range =
      this.selectUnit === "line" ? lineAt(point.text, index) : wordAt(point.text, index);
    return { page: point.page, from: range.from, to: range.to };
  }

  private readonly onSelectStart = (event: PointerEvent): void => {
    // Only the primary button starts a selection; a right-click will open a
    // context menu once there is one, and should not clear what is selected.
    //
    // **And on macOS a Control+click *is* a right-click**, which the button
    // number does not say. WebKit reports `button: 0` with `ctrlKey` set,
    // because it is physically the primary button and the window server
    // synthesises the menu from it; only a two-finger tap and a real second
    // button arrive as `button === 2`. Testing the number alone therefore let
    // the commonest way a Mac reader opens a context menu through as an
    // ordinary press, which replaced their selection with an empty one at the
    // caret --- and `contextmenu` fires *after* `pointerdown`, so the menu then
    // opened on nothing. Reported from use, and it read as a defect in the menu
    // rather than in the press precisely because the two-finger tap worked
    // throughout.
    //
    // Asked of the platform rather than of `ctrlKey` alone, because Ctrl+click
    // is not a right-click on Windows: there it is an ordinary modified press
    // and must still start a selection. `isMac` is the same answer the chord
    // spelling reads, so there is one platform detector rather than two.
    if (event.button !== 0 || (isMac() && event.ctrlKey)) return;
    if (this.selectionPointer !== null && this.selectionPointer !== event.pointerId) return;
    if (
      this.moveDrag.active ||
      this.drawDrag.active ||
      this.measureDrag.active ||
      this.cropDrag.active
    )
      return;
    // The scrollbar is inside the root and has its own drag.
    if (this.track.contains(event.target as Node)) return;
    this.root.focus();
    // A press on the page ends a selection of interface text, as a press
    // anywhere else in a web view would. Done by hand because every path below
    // prevents the press's default, which is what would have collapsed it, and
    // a range left standing is what the copy chord reads first (`nativeCopy`).
    this.root.ownerDocument?.getSelection()?.removeAllRanges();

    // Presenting, a press is the next page, as in every presentation program:
    // there is nothing to select or edit on a slide being shown.
    if (this.presenting) {
      event.preventDefault();
      this.nextPage();
      return;
    }

    // **Before every hit test below**, and that ordering is the mode. A press
    // with a tool armed means "start here" whatever is under it --- a reader
    // drawing a box around a highlighted paragraph must not have the press
    // swallowed by the highlight's note, and one drawing around a
    // cross-reference must not be sent to another page.
    //
    // **One exception: the redaction tool pressed on text selects the text.**
    // A reader taking an account number out of a line wants those digits, and
    // a rectangle dragged over them is a guess at where they end. So with the
    // tool armed a press on the words starts a selection, which is marked when
    // the button comes up, and a press on blank paper starts the rectangle.
    // Reported from use: selecting, then choosing the command, once for every
    // passage, was the tedious part of redacting an invoice.
    if (this.tool.kind === "redact" && this.pressOnText(event)) {
      this.beginSelection(event);
      return;
    }
    if (this.cropDrag.start(event) || this.measureDrag.start(event) || this.drawDrag.start(event)) {
      event.preventDefault();
      return;
    }

    // A press on a mark opens its note and starts no selection. Before the
    // click counter, deliberately: a double-click on a note is two requests to
    // open the same note, not a request to select the word underneath it.
    const mark = this.commentUnder(event);
    // Then the reader's own marks. Below the file's comments, because a note
    // somebody wrote is the more specific claim on a point --- a sticky note is
    // 24 points square and a highlight covers whole lines, so putting marks
    // first would make an existing note under one unreachable, and there is no
    // other route to it. Above links, because a press is the *only* way to open
    // a mark's note or take it off, while a link inside a highlighted paragraph
    // is still reachable from the keyboard.
    //
    // Decided before anything acts on it, rather than in the branch that uses
    // it, because the rule below needs to know the winner: a comment that wins
    // a shared point means the mark under it did *not*.
    const own = mark ? null : this.markUnder(event);

    // **One note box at a time, and one line that says so.** Any press that is
    // not on the mark whose note is open closes it, committing what was typed
    // --- a comment, a link, a word, the paper. Written once here rather than in
    // each branch below, three of which return before reaching the next.
    if (this.markNote.openId !== null && this.markNote.openId !== own?.id) {
      this.closeMark();
    }

    // **Which marks are picked for arranging, decided here for every press.**
    // Shift on a placed rectangle adds it or takes it out, and does nothing
    // else: no note opens and nothing moves, because a reader building a
    // selection is not editing any one of its members. A plain press on one
    // picks it alone, and a press anywhere else picks nothing.
    if (own && isResizable(own.kind) && !mark) {
      const slot = this.pages.slotOfId(own.page);
      if (slot !== undefined) {
        if (event.shiftKey) {
          event.preventDefault();
          this.arranging.toggle(own.id, slot);
          this.pickedChanged();
          return;
        }
        // A press on one of several picked marks keeps them: it is how a
        // reader would start to drag the lot, and dropping the others on a
        // press would make a slip of the hand lose the selection.
        if (!(this.arranging.count > 1 && this.arranging.has(own.id))) {
          this.arranging.only(own.id, slot);
          this.pickedChanged();
        }
      }
    } else if (this.arranging.count > 0) {
      this.arranging.clear();
      this.pickedChanged();
    }

    if (mark) {
      event.preventDefault();
      this.showComment(mark.id, false);
      return;
    }
    if (own) {
      event.preventDefault();
      if (this.notes.openId !== null) this.closeComment();
      // **A placed rectangle is picked by one press and opened by two.** A
      // field, a box, an ellipse or a text box is mostly moved, sized and
      // lined up, and its box took the keyboard from the arrow keys and hid
      // which one was picked. A mark made of the words under it, a note or a
      // drawing still opens on one press: reading its note is what a press
      // on one is for.
      const now = event.timeStamp || Date.now();
      const twice = this.lastPress?.id === own.id && now - this.lastPress.at <= DOUBLE_PRESS_MS;
      this.lastPress = { id: own.id, at: now };
      // A press on the mark the box is already open on shows it again, and the
      // box keeps what is in it: `MarkPopup.syncMark` does not refill a box
      // that holds a draft. That rule is written once, there. Until 2026-12-06
      // this line also skipped the call for the open mark, which held the same
      // property a second time, so neither copy could be shown to matter.
      if (twice || !isResizable(own.kind)) this.showMark(own.id);
      // **And the press may also be the start of a move.** The note opens either
      // way, on the press rather than on the release: a reader who clicks a mark
      // wants its box now, and making them wait for the button to come up so
      // that a drag could be told apart would make every note feel slow. The box
      // follows the mark while it is dragged --- `syncMark` re-anchors it every
      // frame --- so nothing is lost by opening first.
      //
      // Only the kinds a reader placed. A highlight is made of the words under
      // it, and dragging one leaves a wash over a line it does not mark; see
      // `isMovable`, which is where that rule is stated once.
      if (isMovable(own.kind)) {
        const placed = this.viewQuadsOf(own);
        if (placed) {
          const from = this.pointOn(placed.slot, event);
          const whole = placed.quads[0];
          // The lower right corner resizes, the rest of the mark moves it.
          const corner =
            isResizable(own.kind) &&
            placed.quads.length === 1 &&
            whole !== undefined &&
            onResizeCorner(whole, from, RESIZE_REACH_PX / this.zoom);
          // One of several picked marks, pressed away from its corner, takes
          // the others with it.
          const several = !corner && this.arranging.count > 1 && this.arranging.has(own.id);
          this.moving = {
            id: own.id,
            slot: placed.slot,
            from,
            dx: 0,
            dy: 0,
            grow: corner && whole ? { ...whole } : null,
            others: several ? this.arranging.list().filter((id) => id !== own.id) : [],
          };
          // Refused only if a drag is somehow already live, in which case the
          // press is not ours to take --- and `moving` must not be left set, or
          // the overlay would offset a mark nothing is dragging.
          if (!this.moveDrag.start(event)) this.moving = null;
        }
      }
      return;
    }

    // Then a link, which loses a shared point to a comment above and wins it
    // against a selection here: a press on a cross-reference is a request to go
    // there, and starting a selection instead is what makes a link in a PDF
    // feel like it does not work.
    const target = this.linkUnder(event);
    if (target) {
      event.preventDefault();
      if (this.notes.openId !== null) this.closeComment();
      // The keyboard follows the pointer onto the link, so a reader who clicks
      // one and then presses "next link" continues from there rather than from
      // wherever the keyboard was left.
      this.focusedLink = this.linkItems.find((link) => link.id === target.id) ?? null;
      this.placeRing();
      this.followLink(target.id);
      return;
    }
    this.clearLinkFocus();

    // A press anywhere else closes every open note, which is what every popup
    // in every application does and is the only gesture a reader will try. A
    // press on another comment's mark, above, opens its note beside the others.
    if (this.notes.openId !== null) this.closeComment();

    this.beginSelection(event);
  };

  /** Whether a press falls on a page's text. `false` until the text arrived. */
  private pressOnText(event: PointerEvent): boolean {
    const point = this.pointFrom(event);
    return point !== null && onText(point.text, point.x, point.y);
  }

  /**
   * Starts a text selection at a press: one press a caret, two a word, three
   * a line.
   */
  private beginSelection(event: PointerEvent): void {
    this.selectionIntent++;
    // Document coordinates, not viewport ones: a scroll, zoom or page jump
    // between two clicks moves the text out from under a still pointer, and
    // keying the run on where the *document* was clicked ends it automatically.
    const bounds = this.root.getBoundingClientRect();
    const count = this.clicks.press(
      event.clientX - bounds.left,
      event.clientY - bounds.top + this.scrollTop,
      performance.now(),
    );
    this.selectUnit = count === 2 ? "word" : count === 3 ? "line" : "char";
    // A press anywhere ends the graphic selected before it; a click that
    // lands on one selects it again when the worker answers.
    this.clearGraphic();
    this.press = { x: event.clientX, y: event.clientY, text: this.pressOnText(event) };

    this.textClicks.begin(event, count, this.press.text && this.tool.kind === "none");
    if (this.selectUnit === "char") {
      const caret = this.caretFrom(event);
      this.selection = caret ? new Selection(caret) : null;
      this.anchorUnit = null;
    } else {
      // The unit is read with the granularity already set, so a triple-click
      // asks for a line rather than widening the word a double-click found.
      const unit = this.unitFrom(event);
      this.anchorUnit = unit;
      if (unit) {
        this.selection = new Selection({ page: unit.page, index: unit.from });
        this.selection.focus = { page: unit.page, index: unit.to };
      } else {
        this.selection = null;
      }
    }

    this.selectionPointer = event.pointerId;
    capture(this.root, event.pointerId);
    this.root.addEventListener("pointermove", this.onSelectMove);
    this.root.addEventListener("pointerup", this.onSelectEnd);
    this.root.addEventListener("pointercancel", this.onSelectCancel);
    event.preventDefault();
    this.wake();
  }

  private readonly onSelectMove = (event: PointerEvent): void => {
    if (event.pointerId !== this.selectionPointer || !this.selection) return;

    if (this.press) this.textClicks.move(this.press, event);
    const anchor = this.anchorUnit;
    if (this.selectUnit !== "char" && anchor) {
      const unit = this.unitFrom(event);
      if (!unit) return;
      // Which end of the *anchor's* unit is the fixed one flips with the
      // direction of travel, or dragging backwards would leave the word the
      // drag started in half-selected --- from its start to the pointer, rather
      // than from its end back to where the pointer now is.
      const before =
        unit.page < anchor.page || (unit.page === anchor.page && unit.to <= anchor.from);
      this.selection.anchor = {
        page: anchor.page,
        index: before ? anchor.to : anchor.from,
      };
      this.selection.focus = {
        page: unit.page,
        index: before ? unit.from : unit.to,
      };
      this.requestText(unit.page);
      this.wake();
      return;
    }

    const caret = this.caretFrom(event);
    if (!caret) return;
    this.selection.focus = caret;
    // Pages crossed mid-drag have to be fetched, or the highlight stops at the
    // page boundary and the copied text quietly omits them.
    this.requestText(caret.page);
    this.wake();
  };

  /** Lets go of the selection's pointer and every listener its press added. */
  private stopSelecting(pointerId: number): void {
    this.selectionPointer = null;
    release(this.root, pointerId);
    this.root.removeEventListener("pointermove", this.onSelectMove);
    this.root.removeEventListener("pointerup", this.onSelectEnd);
    this.root.removeEventListener("pointercancel", this.onSelectCancel);
    this.wake();
  }

  /**
   * The browser took the pointer away: a touch turned into a scroll, a system
   * gesture, the window losing it. The selection made so far stays, as it
   * would after a release; what does not happen is anything a *release*
   * means. Without this the drag kept following the pointer with no button
   * down, and the next release anywhere marked the selection for redaction.
   */
  private readonly onSelectCancel = (event: PointerEvent): void => {
    if (event.pointerId !== this.selectionPointer) return;
    this.press = null;
    this.stopSelecting(event.pointerId);
  };

  private readonly onSelectEnd = (event: PointerEvent): void => {
    if (event.pointerId !== this.selectionPointer) return;
    this.onSelectMove(event);
    this.stopSelecting(event.pointerId);
    // With the redaction tool armed the selection was made to be marked. A
    // press that selected nothing is a click, and marks nothing.
    if (this.tool.kind === "redact" && this.selectedCount() > 0) this.opts.onRedactSelection?.();
    const press = this.press;
    this.press = null;
    if (
      this.textClicks.end(this.selectUnit) &&
      press &&
      this.hasSelection &&
      this.tool.kind === "none" &&
      this.anchorUnit &&
      this.opts.onDoubleClickText
    ) {
      const slot = this.anchorUnit.page;
      const page = this.pages.idOf(slot);
      if (page !== undefined) {
        const bounds = this.root.getBoundingClientRect();
        const intent = this.selectionIntent,
          revision = this.toolRevision;
        const top = this.scrollTop,
          zoom = this.zoom,
          ticket = this.graphicTicket();
        this.opts.onDoubleClickText({
          page,
          x: press.x - bounds.left,
          y: press.y - bounds.top,
          current: () =>
            !this.life.ended &&
            this.selectionIntent === intent &&
            this.toolRevision === revision &&
            this.graphicTicket() === ticket &&
            this.scrollTop === top &&
            this.zoom === zoom &&
            this.pages.idOf(slot) === page,
        });
      }
    }
    if (press && isGraphicClick(press, event, this.tool.kind, this.selectUnit, this.hasSelection)) {
      const { page, x, y } = this.pageAndPoint(event);
      const source = this.scroller.tileSource(page);
      if (source) {
        this.opts.onPageClick?.({
          slot: page,
          pageNumber: page + 1,
          source,
          x,
          y,
          screenScale: this.zoom * (window.devicePixelRatio || 1),
        });
      }
    }
  };

  /**
   * What a click asking for the graphic under it keeps while the worker
   * answers, and hands back to {@link showGraphic} with the answer.
   *
   * It counts the ends of a selection: an edit, a change of pages, a turn of
   * the view. An answer asked for before one of them names an object by an
   * index the edit may have renumbered, or a box the turn has moved, so it is
   * not shown. The click counter the caller keeps cannot see these, because
   * none of them is a click.
   */
  graphicTicket(): number {
    return this.graphicEnds;
  }

  /**
   * Outlines the graphic a click found, `box` on the page in `slot`, and holds
   * what names it. Shows nothing, and answers false, when the selection was
   * ended after `ticket` was taken.
   */
  showGraphic(slot: number, box: GraphicBox, held: SelectedGraphic, ticket: number): boolean {
    if (ticket !== this.graphicEnds) return false;
    this.graphic = { slot, box, held };
    this.wake();
    return true;
  }

  /** What names the selected graphic, or `null` when none is selected. */
  selectedGraphic(): SelectedGraphic | null {
    return this.graphic?.held ?? null;
  }

  /** Ends the graphic selection, and any answer still on its way. */
  clearGraphic(): void {
    const shown = this.graphic !== null;
    this.endGraphic();
    if (shown) this.wake();
  }

  /** Ends the selection and makes every ticket taken before now stale. */
  private endGraphic(): void {
    this.graphicEnds += 1;
    this.graphic = null;
  }

  /**
   * The copy chord and *Copy*: the selected text, or with none and a graphic
   * selected, the graphic.
   */
  copy(): void {
    if (this.graphic && !this.hasSelection) this.opts.onCopyGraphic?.();
    else void this.copySelection();
  }

  /** Only the gesture that supplied the committed regions may clear its selection. */
  async redactSelected(
    write: (
      selected: readonly { page: PageId; quads: number[]; text: string }[],
    ) => Promise<boolean>,
    keepArmed = false,
  ): Promise<void> {
    const intent = this.selectionIntent;
    const revision = this.toolRevision;
    const selected = await this.selectionQuadsByPage();
    if (!selected?.length || !(await write(selected))) return;
    if (this.life.ended || this.selectionIntent !== intent || this.toolRevision !== revision)
      return;
    this.clearSelection();
    if (keepArmed) this.armRedact();
  }

  /** Clears the selection. */
  clearSelection(): void {
    this.selectionIntent++;
    if (!this.selection) return;
    this.selection = null;
    this.wake();
  }

  /**
   * Selects every character of the page currently being read.
   *
   * Retried when the text arrives, and only then. The retry used to be
   * unconditional --- `.then(() => this.selectPage())` --- which on a page whose
   * extraction fails is an unbounded loop of IPC calls: `TextCache.load`
   * resolves to `null` on error and caches nothing, so `peek` is still empty,
   * so the next attempt issues a *fresh* `page_text` and so does the one after
   * it. Nothing bounded that, and closing the document did not stop it either.
   * The load's own result is the answer: no text, no retry.
   */
  selectPage(): void {
    const page = this.currentPage();
    const intent = ++this.selectionIntent;
    const pages = this.pages;
    const select = (text: PageText | null) => {
      if (
        !text ||
        this.life.ended ||
        this.selectionIntent !== intent ||
        this.pages !== pages ||
        this.currentPage() !== page
      )
        return;
      this.selection = new Selection({ page, index: 0 });
      this.selection.focus = { page, index: text.codes.length };
      this.wake();
    };
    const cached = this.textOn(page);
    if (cached) select(cached);
    else void this.loadOn(page).then(select);
  }

  /**
   * Puts the selected text on the clipboard.
   *
   * Resolves to what was copied, or `null` if nothing was --- including when
   * something went wrong, which is reported through `onError` rather than by
   * rejecting: every caller of this is a `void`ed keystroke, so a rejection
   * would be an unhandled one.
   *
   * It waits for any page whose text has not arrived: a selection dragged
   * quickly across a page boundary can reach the clipboard before the
   * extraction does, and silently copying the part that happened to be loaded is
   * the kind of bug a user discovers in someone else's document.
   *
   * **Waiting is not the same as having it**, which is the half that was
   * missing. A load resolves whether or not the extraction succeeded ---
   * `TextCache.load` resolves to `null` on failure --- and `Selection.text`
   * skips a page it cannot read, by design and as its own docstring says. So
   * the text is taken from each reply as it lands, and a reply that carries
   * nothing is an error rather than a page quietly left out. See
   * {@link readSelection}.
   */
  async copySelection(): Promise<string | null> {
    const selection = this.selection;
    if (!selection) return null;

    const parts = await this.readSelection(
      selection,
      (slot) => this.loadOn(slot),
      (slot, text) => selection.textFrom(slot, text),
    );
    const text = parts?.join("\n") ?? null;
    if (text === null) {
      this.opts.onError?.(TEXT().notCopied);
      return null;
    }
    if (!text) return null;

    try {
      await navigator.clipboard.writeText(text);
    } catch (e) {
      // A refusal, not a silence: the reader pressed a key and is entitled to
      // know the clipboard does not hold what they asked for. The webview can
      // reject this --- permission, or a window that is not focused --- and
      // every caller here voids the promise, so nothing else would ever see it.
      this.opts.onError?.(clipboardError(e));
      return null;
    }
    return text;
  }

  /**
   * The whole of a selection's text, loading whatever has not arrived, or
   * `null` if any page of it could not be read.
   *
   * Chunked rather than one `Promise.all`, because a selection dragged to the
   * end of the 775-page corpus names 775 pages and asking for them at once puts
   * 775 extractions onto the single FIFO queue that also draws the page in
   * front of the reader. `prefetchText` and `TextCache` both go out of their
   * way to avoid exactly that ("asking for all of it up front would put a
   * minute of extraction in front of the first tile"); the copy path let it
   * back in through the other door. Chunked rather than *capped*, because a
   * copy has to be complete --- silently copying the part that fitted is the
   * bug this whole path exists to avoid.
   *
   * Each page's text is taken from its own reply, as it lands, and never read
   * back out of the cache afterwards. That is not tidiness: `TextCache` evicts
   * least-recently-used down to `TEXT_CACHE_CHARS`, and this loop touches each
   * page exactly once and in ascending order --- so the eviction order *is* the
   * order of the selection, and the front of it is dropped while the tail is
   * still arriving. A copy that re-read the cache could therefore never succeed
   * past the bound, and blamed the document for it. The cache is an
   * optimisation; correctness here may not rest on it holding anything.
   */
  private async readSelection<T>(
    selection: Selection,
    load: (slot: number) => Promise<PageText | null>,
    collect: (slot: number, text: PageText) => T | null,
  ): Promise<T[] | null> {
    const map = this.pages;
    const focus = selection.focus;
    const slots = selection.pages();
    const parts: T[] = [];
    for (let at = 0; at < slots.length; at += COPY_CHUNK) {
      const chunk = await Promise.all(
        slots.slice(at, at + COPY_CHUNK).map(async (slot) => ({ slot, text: await load(slot) })),
      );
      if (
        this.life.ended ||
        this.pages !== map ||
        this.selection !== selection ||
        selection.focus !== focus
      )
        return null;
      for (const { slot, text } of chunk) {
        if (!text) {
          if (map.addressOf(slot, this.opts.doc) === undefined) continue;
          return null;
        }
        const part = collect(slot, text);
        if (part !== null) parts.push(part);
      }
    }
    return parts;
  }

  /**
   * Every search match, as run quads per page, in the model's own space.
   *
   * {@link selectionQuadsByPage}'s twin for the other way of saying what to
   * remove, and it takes its geometry the same way --- `runsFor` over the
   * **unturned** text, out of the crop before it leaves --- so both routes into
   * `Edits.redact` produce a region in one space rather than two that agree
   * today.
   *
   * Matches and selections both load in bounded batches. A cached subset
   * cannot establish that all the requested regions are present.
   *
   * **`null` when any page could not be read**, rather than a shorter list.
   * Same rule as `copySelection`, and here it is the one that matters: a
   * partial answer becomes a partial mark, which a reader then applies and is
   * told is clean.
   *
   * A hit that runs over a page break is two halves painted by two pages, for
   * the reason the match painter gives --- there is no shared coordinate space
   * between two pages, so one rectangle cannot span them.
   */
  async matchQuadsByPage(
    matches: readonly Match[] = this.searcher.matches,
  ): Promise<TextRedactionGroup[] | null> {
    // Each query and page-order change replaces the array. The edit queue may
    // hold the command until after that replacement, even on the same document.
    if (this.life.ended || this.searcher.matches !== matches) throw new Error(TEXT().searchChanged);
    const halves = matches.flatMap((match, index) =>
      matchHalves([match]).map((half) => ({ ...half, index })),
    );
    const slots = [...new Set(halves.map((half) => half.slot))].sort((a, b) => a - b);
    // The order the matches were filed under. A match names a slot, and the
    // text of that slot is asked for before the wait and its page's id read
    // after it.
    const pages = this.pages;

    const out: TextRedactionGroup[] = [];
    for (let at = 0; at < slots.length; at += COPY_CHUNK) {
      const chunk = await Promise.all(
        slots.slice(at, at + COPY_CHUNK).map(async (slot) => ({
          slot,
          text: await this.loadUnturnedOn(slot),
        })),
      );
      // The pages were edited while this was in flight, so a slot is no longer
      // the page its text was read from: one deleted or moved above it puts
      // another page's id beside these rectangles. Reported rather than
      // translated, for the same reason an unreadable page is --- the matches
      // themselves are slots of the order that has gone. The order and not the
      // map, which {@link adoptCrops} compares: a turn or a crop replaces the
      // map and leaves every page in its slot, and refusing for one would say
      // a page could not be read when all of them were.
      if (!this.pages.sameOrder(pages)) return null;
      if (this.life.ended || this.searcher.matches !== matches)
        throw new Error(TEXT().searchChanged);
      for (const { slot, text } of chunk) {
        if (!text) return null;
        const id = pages.idOf(slot);
        if (id === undefined) return null;
        const crop = this.cropAt(slot);
        for (const half of halves) {
          if (half.slot !== slot) continue;
          const centres = [];
          for (let i = half.from; i < Math.min(half.to, text.codes.length); i++) {
            // Spacing and format controls need no ink. Mirrors CLI regions::uncovered.
            if (
              /^[\p{White_Space}\p{Cc}\u00ad\u200b-\u200d\u2060\ufeff]$/u.test(
                String.fromCodePoint(text.codes[i]!),
              )
            )
              continue;
            const centre = centreOfCharacter(text.boxes, i);
            if (!centre) throw incompleteMatch();
            centres.push({ x: centre.x + crop.left, y: centre.y + crop.top });
          }
          const quads: number[] = [];
          for (const quad of runsFor(text, half.from, half.to)) {
            quads.push(quad.left, quad.top, quad.right, quad.bottom);
          }
          out.push({
            page: id,
            quads: outOfCrop(quads, crop),
            hit: { index: half.index, centres },
          });
        }
      }
    }
    return out;
  }

  /** How many matches the last search found. For a command's guard. */
  get matchCount(): number {
    return this.searcher.matches.length;
  }

  /** The selected text, without touching the clipboard. For the check harness. */
  get selectedText(): string {
    return this.selection ? this.selection.text((page) => this.textOn(page)) : "";
  }

  /**
   * Whether {@link selectedText} would be anything, without building it.
   *
   * For a menu guard. `refreshMenu` runs from the frame loop, so asking through
   * `selectedText` concatenated the whole selection every frame to compare it
   * with the empty string --- on a select-all over a long document, that is the
   * document. Same answer, and `Selection.hasText` says why the odd case is the
   * odd case in both.
   */
  get hasSelection(): boolean {
    return this.selection ? this.selection.hasText((page) => this.textOn(page)) : false;
  }

  /**
   * The marks the model last reported, in page order.
   *
   * Held rather than derived: they arrive with an edit state, which is the one
   * answer the frontend caches. Keyed by the page's *id* --- see
   * {@link PageMap.slotOfId}.
   */
  private marks: readonly MarkView[] = [];
  /**
   * The marks grouped by the slot they sit on, and looked up by id.
   *
   * Built on demand and thrown away by {@link setMarks} and {@link setPages},
   * which are the only two things that can move a mark between slots.
   *
   * **Why it exists.** Every frame painted the overlay by walking the whole
   * list and asking {@link viewQuadsOf} where each mark was, which is a linear
   * scan of the page order per mark, and only *then* testing whether the page
   * was on screen. So a document with a few hundred marks paid for placing all
   * of them to draw the handful in front of the reader, sixty times a second.
   * The visible slots are what the frame path actually has, so this is the
   * index that answers from them.
   */
  private markIndex: {
    bySlot: Map<number, MarkView[]>;
    byId: Map<number, MarkView>;
  } | null = null;

  /**
   * Every region marked for removal, as the model reports them.
   *
   * Its own list beside {@link marks} rather than entries in it. See
   * {@link setRedactions}, and `docmodel.rs` for the property that arrangement
   * carries.
   */
  private redactions: readonly RedactionView[] = [];

  /**
   * The region a right-click named, by id, or `null`.
   *
   * By **id** and not by an index into {@link redactions}: the model rebuilds
   * that list on every edit, and `docs/TRAPS.md` records state keyed by a
   * position belonging to whatever moves into that position. See
   * {@link pickRedaction}.
   */
  private picked: number | null = null;

  /**
   * Each cropped page's geometry, by page **id**.
   *
   * By id and not by slot, because a page moves and its crop moves with it ---
   * `docs/TRAPS.md` records state keyed by a slot belonging to whatever moves
   * into that slot. Absent means the file's own box, which is what all but a
   * cropped page has.
   */
  private readonly crops = new Map<number, CropGeometry>();

  /**
   * The crop box each entry of {@link crops} was measured under, by page id,
   * so a state reply that leaves a page's box alone costs that page nothing.
   */
  private readonly cropBoxes = new Map<number, readonly [number, number, number, number]>();

  /**
   * Learns each page's crop, and drops what was measured under the old one.
   *
   * The model answers with the crop **box**; laying a cropped page out needs its
   * displayed size and where it sits inside the file's page, and neither can be
   * computed here --- see `crop.ts`. So a page whose box changed costs one IPC
   * round trip, and only a page whose box changed: a state reply arrives after
   * every command, and a rotate must not re-ask for every page in the document.
   *
   * Asynchronous, and the frame in between is honest rather than hidden: until
   * the geometry lands, `cropAt` answers with the file's own page and rectangles
   * are placed as they were. The page's tile epoch is bumped when it lands,
   * which is what redraws it.
   */
  private async adoptCrops(pages: PageMap): Promise<void> {
    const live = new Set<number>();
    for (let slot = 0; slot < pages.length; slot++) {
      const view = pages.at(slot);
      if (!view) continue;
      live.add(view.id);
      // Read here rather than beside the geometry call below, because the text
      // cache is keyed by page of the file as well: this loop is the only place
      // that translates, and doing it once means the two cannot disagree about
      // which page a crop belongs to. `undefined` is a page tpdf made, which
      // `Command::Crop` refuses a box on --- so `want` is always undefined for
      // one and the branch below has already taken it by the time the geometry
      // call would need a number. The check stays because the type carries the
      // constraint and this is the one place that would ask a worker about a
      // page no file supplies.
      //
      // A page inserted from another file is asked of *that* file: its crop box
      // is in its own page space and its `/Rotate` is that file's, and the
      // opened document's worker has neither.
      const source = this.textAt(slot, pages);
      const want = view.crop;
      const held = this.crops.get(view.id);
      if (source === undefined) continue;
      source.cache.setPageCrop(source.placement, want);
      if (want === undefined && !held) continue;
      // The box this page's geometry was measured under, and if it is the box
      // the model holds now, nothing about the page changed: no question, no
      // dropped tiles. The size the scroller learned is carried by identity
      // across a reorder (`Scroller.setPages`), so it needs no re-noting either.
      const asked = this.cropBoxes.get(view.id);
      if (want && held && asked && asked.every((value, index) => value === want[index])) continue;
      const at = await pageGeometry(source.doc, source.page, want ?? null).catch(() => null);
      // The reply is for the document as it was when the question went out, and
      // a slot belongs to whatever has moved into it since. `setPages` replaces
      // the map and starts a walk of its own over the new one, so the whole of
      // the rest of this run --- the size, the invalidation and the pruning
      // below --- is that walk's to do. Without this, a reorder while the
      // geometry was in flight recorded the cropped page's dimensions against
      // the page that had taken its slot, which lays an uncropped page out at
      // another page's size and looks like a rendering fault.
      if (this.pages !== pages || this.life.ended) return;
      if (!at) continue;
      this.destinationGeometry++;
      if (want) {
        this.crops.set(view.id, at);
        this.cropBoxes.set(view.id, [...want]);
      } else {
        this.crops.delete(view.id);
        this.cropBoxes.delete(view.id);
      }
      // Re-anchored and refitted as `learnGeometry` and `setPageTurns` are. On a
      // lazily opened document the pages not yet read are laid out at the mean
      // of the known sizes, so this one size moves all of them: cropping the
      // last page of a 200-page document left the offset 42,000 px past the
      // end, and the next drag mapped below the page and made nothing.
      const reading = this.currentPage();
      const pitch = this.scroller.pagePitchOf(reading);
      const through = pitch > 0 ? (this.scrollTop - this.scroller.pageTopOf(reading)) / pitch : 0;
      const size = { width_pt: at.width_pt, height_pt: at.height_pt };
      if (this.scroller.notePageSize(slot, size)) {
        this.applyFit(false, reading);
        this.scrollTop = Math.max(
          0,
          Math.min(
            this.scroller.pageTopOf(reading) + through * this.scroller.pagePitchOf(reading),
            this.scroller.maxScroll,
          ),
        );
      }
      if (this.sourceLinks.length) this.refreshLinks(true);
      this.a11y.invalidatePage(slot);
      this.scroller.invalidatePage(slot);
      this.opts.onPageGeometryChanged?.(slot);
    }
    // A page that has gone takes its geometry with it, or the map grows for the
    // life of the document and a reused id would find a stale answer.
    for (const id of [...this.crops.keys()]) {
      if (!live.has(id)) this.crops.delete(id);
    }
    for (const id of [...this.cropBoxes.keys()]) {
      if (!live.has(id)) this.cropBoxes.delete(id);
    }
    this.wake();
  }

  /**
   * Records the marks an edit state carried, and redraws.
   *
   * Called with every state, not only when the list changed: the comparison
   * that would avoid the redraw is the comparison the redraw already is, and a
   * mark that was undone has to leave the screen in the same frame the model
   * says it is gone.
   */
  setMarks(marks: readonly MarkView[]): void {
    this.marks = marks;
    this.markIndex = null;
    const live = new Set(marks.map((mark) => mark.id));
    for (const id of this.signatureImages.keys())
      if (!live.has(id)) this.signatureImages.delete(id);
    this.pictures.keep(live);
    const open = marks.find((mark) => mark.id === this.markNote.openId);
    if (open) this.markNote.syncMark(open);
    // A text box resized under its open box has a draft wrapped for the old width.
    if (open) this.drafts.refit(open);
    // A picked mark that was removed or undone is no longer picked.
    const before = this.arranging.count;
    this.arranging.keep((id) => live.has(id));
    if (this.arranging.count !== before)
      this.opts.onPicked?.(this.arranging.count, this.morePickable());
    // `wake` rather than a repaint: the overlay is drawn from the frame loop,
    // which may be idle when a mark is made from the menu bar with nothing
    // scrolling. Painting here as well would draw the same rectangles twice.
    this.wake();
  }

  /**
   * The pending redactions, as the model reports them.
   *
   * {@link setMarks}' twin, and a separate call for the reason the two lists are
   * separate everywhere else: a mark is written into the saved file and a
   * redaction is never. One setter taking both would be the first place the
   * distinction could be lost.
   */
  setRedactions(regions: readonly RedactionView[]): void {
    this.redactions = regions;
    // A pick whose region the model no longer lists is dropped --- the region
    // was removed, or an undo took it back. Dropped here rather than on every
    // state, because this runs after every edit and clearing unconditionally
    // would take the pick off a region a reader had just named whenever some
    // *other* edit landed.
    if (this.picked !== null && !regions.some((region) => region.id === this.picked)) {
      this.picked = null;
    }
    // `wake` rather than a repaint, for {@link setMarks}' reason.
    this.wake();
  }

  /**
   * The selected text's rectangles on each page, in the page's own space.
   *
   * **Not the view's space**, which is what {@link TextCache.peek} answers and
   * what the selection paints with. A mark outlives the view: stored against
   * the reader's rotation it would move the next time they turned the window,
   * or the next time an edit turned the page. `peekUnturned` is the page as the
   * document displays it, and the character indices are identical in both --- a
   * rotation renumbers nothing --- so the same range yields the same characters.
   *
   * Empty when nothing is selected, and empty for a page whose text has not
   * arrived. Not requested here: the copy path already loads what it needs, and
   * asking from a command would queue an extraction the reader is waiting on.
   *
   * **The words come out beside the rectangles**, because this is the one
   * moment they are both known and free. A highlight is the reader marking a
   * phrase, and the phrase is what they would recognise it by in a list --- but
   * a saved file records no such thing, so anything reading it back off the
   * page would be a second answer to "which characters does this rectangle
   * cover", drifting from the one that made the rectangle. `marklist.ts` says
   * what is done with it.
   *
   * `textFrom` rather than `textOf` over the same range: it reads in the order
   * the page reads rather than the order the file was written in, which is what
   * a copy of the same selection produces. Two spellings of the selected text
   * would differ on exactly the documents where the difference matters ---
   * columns.
   */
  async selectionQuadsByPage(): Promise<{ page: PageId; quads: number[]; text: string }[] | null> {
    const selection = this.selection;
    if (!selection) return [];
    const result = await this.readSelection(
      selection,
      (slot) => this.loadUnturnedOn(slot),
      (page, text) => {
        const id = this.pages.idOf(page);
        const range = selection.rangeOn(page);
        if (id === undefined || !range) return null;
        const said = selection.textFrom(page, text) ?? "";
        const quads = runsFor(text, range.from, range.to).flatMap((quad) => [
          quad.left,
          quad.top,
          quad.right,
          quad.bottom,
        ]);
        // Out of the crop before it leaves, because the model holds one space and
        // it is the file's. A mark made on a cropped page and stored in the
        // cropped space would be written where the crop was rather than where the
        // words are, the moment the reader changed the crop or took it off.
        return quads.length
          ? { page: id, quads: outOfCrop(quads, this.cropAt(page)), text: said }
          : null;
      },
    );
    if (result === null) this.opts.onError?.(TEXT().notMarked);
    return result;
  }

  /** Original file-space word boxes for a stored comment or redaction in this slot. */
  async unturnedText(slot: number): Promise<PageText | null> {
    const at = this.textAt(slot);
    if (!at) return null;
    return at.cache.loadFileText(at.page, at.placement);
  }

  /** Confines file-space overlays to their owning page, including stroke edges. */
  private clipPage(ctx: CanvasRenderingContext2D, slot: number, dpr: number): void {
    const origin = this.scroller.pageOrigin(slot);
    const size = this.laidSize(slot);
    ctx.beginPath();
    ctx.rect(
      origin.left * dpr,
      (origin.top - this.scrollTop) * dpr,
      size.width * this.zoom * dpr,
      size.height * this.zoom * dpr,
    );
    ctx.clip();
  }

  /** Draws the marks, the search highlights and the selection. */
  private paintOverlay(visible: readonly number[]): void {
    const ctx = this.overlayCtx;
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    ctx.clearRect(0, 0, this.overlay.width, this.overlay.height);

    // Multiply between the marks themselves, so two washes that overlap
    // darken each other. It does nothing for the glyphs: they are on another
    // canvas, and what keeps them legible is the overlay's own
    // `mix-blend-mode` --- see `overlayBlend`.
    ctx.globalCompositeOperation = "multiply";
    // Marks first, and **the order no longer fails to matter**. It used to:
    // under `multiply` each layer contributes a factor independent of what is
    // underneath, even with alpha, so painting A then B and B then A both leave
    // `dst * ((1-a) + a*A) * ((1-b) + b*B)` --- a reading order rather than a
    // z-order. The comment here ended "the day one of the three stops
    // multiplying, that stops being true", and that day arrived: an underline
    // and a strikeout are opaque lines drawn `source-over`, because a
    // translucent line reads as a smudge --- `is_wash` in `save.rs` decides the
    // same thing the same way for the file. So this is a z-order now for line
    // kinds, and marks go first deliberately: a search hit and a selection are
    // washes, and a reader dragging across a struck-out line has to see the
    // selection over it rather than under it.
    if (this.marks.length) {
      for (const slot of visible) {
        ctx.save();
        this.clipPage(ctx, slot, dpr);
        this.paintMarks(ctx, dpr, [slot]);
        ctx.restore();
      }
    }
    this.paintDifferences(ctx, dpr, visible);
    this.paintMatches(ctx, dpr, visible);
    this.paintSourceBoxes(ctx, dpr, visible);
    this.paintSelection(ctx, dpr, visible);
    // Over the marks, the hits and the selection, and under the live gesture.
    // A pending redaction is the most consequential thing on the page --- it
    // names content that is about to stop existing --- so nothing the reader is
    // merely looking through may sit on top of it. The hand still wins, because
    // what the hand is doing is the only thing more current.
    this.paintRedactions(ctx, dpr, visible);
    this.paintMeasures(ctx, dpr, visible);
    // Last, and over everything: it is the thing the reader's hand is on.
    this.paintDrawing(ctx, dpr);
    ctx.globalCompositeOperation = "source-over";
  }

  /**
   * Draws every pending redaction on a visible page.
   *
   * Placed through {@link viewRectOn}, which is the same primitive
   * {@link viewQuadsOf} uses for a mark and `comments.ts` and `links.ts` use for
   * theirs: the crop and the two turns are one rule, and a second copy written
   * for regions is a second thing to get wrong at every `/Rotate`. The mark
   * subsystem drifted from the other two once already by holding its own copy.
   *
   * Drawn `source-over` rather than `multiply`, unlike a wash. A redaction is
   * not a highlight over words --- it is a statement that the words are going,
   * and it has to keep a definite edge over paper as well as over text so an
   * over-selection is visible against the margin.
   */
  private paintRedactions(
    ctx: CanvasRenderingContext2D,
    dpr: number,
    onScreen: readonly number[],
  ): void {
    if (this.redactions.length === 0) return;

    const visible = new Set(onScreen);
    ctx.save();
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = REDACT_FILL;
    ctx.strokeStyle = REDACT_EDGE;
    for (const region of this.redactions) {
      const slot = this.pages.slotOfId(region.page);
      if (slot === undefined || !visible.has(slot)) continue;
      // **Set per region, not once for the loop.** The picked one is drawn with
      // a heavier edge, which is the whole of what tells a reader which region
      // the menu they just opened is about --- a redaction has no note box to
      // open, so this stands in for the one `edit.removeMark` relies on. See
      // {@link pickRedaction}. Hoisting this out of the loop is how every mark
      // came to be drawn as a highlight once; the same mistake here would draw
      // every region as picked.
      ctx.lineWidth = Math.max(
        1,
        (region.id === this.picked ? PICKED_EDGE_SCALE : 1) * OUTLINE_WIDTH * this.zoom * dpr,
      );
      ctx.save();
      this.clipPage(ctx, slot, dpr);
      const quad = this.viewRectOn(slot, region.area);
      const origin = this.scroller.pageOrigin(slot);
      const x = (origin.left + quad.left * this.zoom) * dpr;
      const y = (origin.top + quad.top * this.zoom - this.scrollTop) * dpr;
      const w = (quad.right - quad.left) * this.zoom * dpr;
      const h = (quad.bottom - quad.top) * this.zoom * dpr;
      ctx.fillRect(x, y, w, h);
      // Solid, where the drag's preview is dashed. That is the one difference
      // between the two states and it carries the whole distinction: dashed is
      // a rectangle still being decided, solid is one that is in the list.
      ctx.strokeRect(x, y, w, h);
      ctx.restore();
    }
    ctx.restore();
  }

  /**
   * Draws every measurement on a visible page, and the one being dragged, each
   * with its length beside it.
   *
   * The label is black on an opaque pale box because the overlay is multiplied
   * onto the page (`overlayBlend`): on paper the box tints what is under it and
   * the digits stay black, and on an inverted page, where nothing is multiplied,
   * the same box is what keeps them readable.
   */
  private paintMeasures(
    ctx: CanvasRenderingContext2D,
    dpr: number,
    onScreen: readonly number[],
  ): void {
    const live = this.measuring;
    const liveId = live ? this.pages.idOf(live.slot) : undefined;
    const lines = [
      ...this.measureLines,
      ...(live && liveId !== undefined
        ? [
            {
              id: 0,
              slot: live.slot,
              from: live.from,
              to: live.to,
              label: this.measures.lengthLabel(
                liveId,
                distance(live.from, live.to),
                undefined,
                this.pageNumber,
              ),
            },
          ]
        : []),
    ];
    if (lines.length === 0) return;
    const visible = new Set(onScreen);
    ctx.save();
    ctx.globalCompositeOperation = "source-over";
    ctx.lineWidth = MEASURE_WIDTH_PX * dpr;
    ctx.font = `${MEASURE_LABEL_PX * dpr}px sans-serif`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    for (const line of lines) {
      if (!visible.has(line.slot)) continue;
      ctx.save();
      this.clipPage(ctx, line.slot, dpr);
      const origin = this.scroller.pageOrigin(line.slot);
      const onCanvas = (at: MeasurePoint): MeasurePoint => ({
        x: (origin.left + at.x * this.zoom) * dpr,
        y: (origin.top + at.y * this.zoom - this.scrollTop) * dpr,
      });
      const from = onCanvas(line.from);
      const to = onCanvas(line.to);
      ctx.strokeStyle = MEASURE_STROKE;
      ctx.beginPath();
      ctx.moveTo(from.x, from.y);
      ctx.lineTo(to.x, to.y);
      for (const [a, b] of endTicks(from, to, MEASURE_TICK_PX * dpr)) {
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
      }
      ctx.stroke();
      if (line.label) {
        const middle = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
        const width = ctx.measureText(line.label).width + 8 * dpr;
        const height = (MEASURE_LABEL_PX + 6) * dpr;
        ctx.fillStyle = MEASURE_LABEL_FILL;
        ctx.fillRect(middle.x - width / 2, middle.y - height / 2, width, height);
        ctx.fillStyle = MEASURE_LABEL_INK;
        ctx.fillText(line.label, middle.x, middle.y);
      }
      ctx.restore();
    }
    ctx.restore();
  }

  /**
   * Draws every mark on a visible page.
   *
   * The quads are in the page's own display space and the reader may be looking
   * at the page turned --- by the view, or by an edit, or both --- so each is
   * put through {@link turnQuad} with the sum of the two, which
   * `scroller.effectiveTurns` is the one place that adds. The page size handed
   * in is the *document's*, before either turn, which is what `turnQuad` takes.
   */
  private paintMarks(ctx: CanvasRenderingContext2D, dpr: number, visible: readonly number[]): void {
    if (this.marks.length === 0) return;

    // Over the slots on screen rather than over every mark in the document.
    // Placing a mark is what tells you which page it is on, so the list-first
    // order paid for placing all of them in order to draw the few in front of
    // the reader. The order within a page is the model's, which is the z-order
    // the blend modes below assume; two marks on different pages cannot
    // overlap, so nothing depends on the order across them.
    for (const { slot, mark } of this.marksAcross(visible)) {
      const line = mark.kind === "underline" || mark.kind === "strikeout";
      const placed = { slot, quads: this.viewQuadsOn(slot, mark, line) };
      // **The preview is the absence**, which is what the stroke loop below
      // says for a drawing coming apart. A mark the sweep has taken whole is
      // simply not drawn, so the reader watches it go under the nib and there
      // is no ghost copy to keep in step with what will be sent.
      if (this.doomed?.whole.has(mark.id)) continue;

      // The kind decides the ink and the blend, exactly as `is_wash` decides
      // both for the saved file. Set per mark rather than once for the loop:
      // a document can carry all three, and hoisting this out was how every
      // mark came to be drawn as a highlight in the first place.
      const wash = isWash(mark.kind);
      ctx.fillStyle = markInk(mark.color, wash);
      ctx.globalCompositeOperation = wash ? "multiply" : "source-over";

      const origin = this.scroller.pageOrigin(placed.slot);
      // **The mark being dragged is painted where the hand has it, not where the
      // model has it.** The model hears once, when the pointer comes up, so
      // between the press and the release the offset lives only here --- which is
      // also what makes Escape and a `pointercancel` free: clearing `moving` puts
      // the mark back with no command to undo.
      //
      // Added in device pixels rather than to the quad in points, so that it
      // reaches the strokes below by the same two numbers. Offsetting the quad
      // instead would move the rectangle and leave a drawing's strokes behind.
      const live = this.moving?.id === mark.id ? this.moving : null;
      // A corner drag changes the size and leaves the place: the same two
      // numbers, added to the rectangle's far sides and not to all of it.
      // A mark dragged along with the one under the hand is shifted as it is.
      const shift =
        live && !live.grow ? live : this.moving?.others.includes(mark.id) ? this.moving : null;
      const gx = live?.grow ? live.dx * this.zoom * dpr : 0;
      const gy = live?.grow ? live.dy * this.zoom * dpr : 0;
      const ox = shift ? shift.dx * this.zoom * dpr : 0;
      const oy = shift ? shift.dy * this.zoom * dpr : 0;
      // **Ink is drawn from its strokes and never from its quad**, which is the
      // one rectangle in this loop that is not the shape of the mark: it is a
      // box round the drawing, so painting it would put a filled block where a
      // reader drew a line. Same class of defect as the underline that looked
      // like a highlight, and the same tell --- the saved file would be right.
      const style = paintOf(mark.kind);
      if (style === "segments") {
        const drawn = this.viewStrokesOf(mark);
        if (drawn) {
          const unit = mark.kind === "arrow" ? this.measures.pageUnit(mark.page) : 1;
          if (unit === undefined) {
            void this.preparePageUnit(slot, mark.page);
            continue;
          }
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = mark.width * this.zoom * dpr;
          // Round, matching the `1 J 1 j` the appearance stream sets.
          ctx.lineCap = "round";
          ctx.lineJoin = "round";
          for (const stroke of drawn.strokes) {
            strokeSegments(
              ctx,
              stroke.map((point) => ({
                x: (origin.left + point.x * this.zoom) * dpr + ox,
                y: (origin.top + point.y * this.zoom - this.scrollTop) * dpr + oy,
              })),
              mark.kind,
              arrowHead(mark.width, unit) * this.zoom * dpr,
            );
          }
        }
        continue;
      }
      if (style === "path") {
        const inked = this.viewStrokesOf(mark);
        if (inked) {
          ctx.strokeStyle = markInk(mark.color, false);
          // **The mark's own width, not the constant.** PDFium draws this same
          // drawing inside the tile at whatever `w` its appearance stream sets;
          // a constant here would put the default weight on top of the reader's,
          // which reads as a rendering fault rather than as a wrong number.
          ctx.lineWidth = mark.width * this.zoom * dpr;
          // Round, matching the `1 J 1 j` the appearance stream sets: a mitre
          // on a hand-drawn corner spikes, and a butt cap leaves a stroke that
          // stops square where the reader's hand did not.
          ctx.lineCap = "round";
          ctx.lineJoin = "round";
          const going = this.doomed?.marks.get(mark.id);
          for (const [index, stroke] of inked.strokes.entries()) {
            // **The preview is the absence.** A stroke the sweep has taken stops
            // being painted at once, so the reader watches the drawing come
            // apart under the nib; there is no ghost copy to keep in step with
            // what will be sent, because what will be sent is exactly what is
            // no longer here.
            if (going?.has(index)) continue;
            const [first, ...rest] = stroke;
            if (!first) continue;
            ctx.beginPath();
            ctx.moveTo(
              (origin.left + first.x * this.zoom) * dpr + ox,
              (origin.top + first.y * this.zoom - this.scrollTop) * dpr + oy,
            );
            for (const point of rest) {
              ctx.lineTo(
                (origin.left + point.x * this.zoom) * dpr + ox,
                (origin.top + point.y * this.zoom - this.scrollTop) * dpr + oy,
              );
            }
            // One path per stroke, for the reason `save.rs` gives: a single
            // path across all of them joins the end of each to the start of the
            // next with a line the reader never drew.
            ctx.stroke();
          }
        }
        continue;
      }
      for (const quad of placed.quads) {
        const band = line ? quad : markBand(mark.kind, quad);
        const left = (origin.left + band.left * this.zoom) * dpr + ox;
        const top = (origin.top + band.top * this.zoom - this.scrollTop) * dpr + oy;
        const width = (band.right - band.left) * this.zoom * dpr + gx;
        const height = (band.bottom - band.top) * this.zoom * dpr + gy;
        if (this.arranging.has(mark.id)) {
          // Picked: a line round it, solid and heavier on the first picked,
          // which is the one the others will follow, and dashed on the rest.
          const first = this.arranging.list()[0] === mark.id;
          ctx.save();
          ctx.globalCompositeOperation = "source-over";
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = (first ? 2 : 1) * dpr;
          ctx.setLineDash(first ? [] : [4 * dpr, 3 * dpr]);
          const out = 2 * dpr;
          ctx.strokeRect(left - out, top - out, width + 2 * out, height + 2 * out);
          ctx.restore();
        }
        if (
          isResizable(mark.kind) &&
          (this.markNote.openId === mark.id ||
            (this.arranging.count === 1 && this.arranging.has(mark.id)))
        ) {
          // The corner a resize is dragged by, shown on the one mark a reader
          // has picked, or whose box is open: the one they have said they mean.
          const side = 7 * dpr;
          ctx.save();
          ctx.globalCompositeOperation = "source-over";
          ctx.fillStyle = markInk(mark.color, false);
          ctx.fillRect(left + width - side / 2, top + height - side / 2, side, side);
          ctx.restore();
        }
        if (style === "image" && mark.kind === "picture") {
          // Drawn once its pixels arrive; until then, its outline, so a reader
          // sees where it is.
          const image = this.pictures.get(mark.id);
          if (image)
            drawSignature(ctx, image, left, top, width, height, this.scroller.effectiveTurns(slot));
          else {
            ctx.save();
            ctx.strokeStyle = PREVIEW_STROKE;
            ctx.setLineDash([4 * dpr, 4 * dpr]);
            ctx.strokeRect(left, top, width, height);
            ctx.restore();
          }
        } else if (style === "image" && mark.image) {
          let image = this.signatureImages.get(mark.id);
          if (!image) {
            image = signatureCanvas(mark.image);
            this.signatureImages.set(mark.id, image);
          }
          drawSignature(ctx, image, left, top, width, height, this.scroller.effectiveTurns(slot));
        } else if (style === "text") {
          // The reader's words, in the lines the *backend* broke them into.
          // Nothing here measures text: `ctx.measureText` would measure whatever
          // font the system resolved and the file is set in Helvetica, so two
          // measurements would break lines in two places. See `MarkView.lines`.
          //
          // Helvetica first in the stack for the same reason the breaks come
          // from Rust: on a machine that has it the glyphs on screen are the
          // glyphs in the file. Arial next, which was drawn to Helvetica's
          // metrics, then whatever the system calls sans-serif.
          //
          // `fillText` puts the string on a canvas as pixels. It is not a markup
          // sink and cannot become one, which is what lets document-controlled
          // text be drawn here at all -- see `docs/THREAT-MODEL.md` T8.
          ctx.fillStyle = markInk(mark.color, false);
          const size = (TEXT_SIZE / (mark.text_unit ?? 1)) * this.zoom * dpr;
          ctx.font = `${size}px Helvetica, Arial, sans-serif`;
          ctx.textBaseline = "alphabetic";
          const inset = (TEXT_INSET / (mark.text_unit ?? 1)) * this.zoom * dpr;
          const leading = size * TEXT_LEADING;
          // What is being typed in the open box, when there is any: see
          // `markdraft.ts`. Those lines are the backend's as well.
          this.drafts.linesOf(mark).forEach((line, index) => {
            // The same first baseline `save.rs` uses: one size below the top
            // inset, because a baseline placed *at* the top edge hangs the whole
            // line above the box.
            const y = top + inset + size + leading * index;
            if (y > top + height) return;
            ctx.fillText(line, left + inset, y);
          });
        } else if (style === "wave") {
          // Stroked along the band rather than filling it, which is the whole
          // of what a squiggle is. Filling would draw a solid bar two and a
          // half times an underline's height and the file would stay correct --
          // the shape of the defect the underline shipped with.
          //
          // The thickness is the *quad's* `LINE_FRACTION`, not the band's, so a
          // squiggle and an underline over the same words are drawn with the
          // same weight of line. Taking it from the band would make the wave
          // two and a half times heavier than the rule beside it.
          ctx.strokeStyle = markInk(mark.color, false);
          const pen = (quad.bottom - quad.top) * LINE_FRACTION * this.zoom * dpr;
          ctx.lineWidth = pen;
          traceSquiggle(ctx, left, top, width, height, pen);
          ctx.stroke();
        } else if (style === "stamp") {
          // A border and one word, which is both of the two branches around
          // this one and neither of them alone. Drawn as a box would be, plus
          // the word a box has no room for.
          //
          // **The size is measured here and computed in `save.rs`**, and the two
          // cannot be made to agree exactly: the file is set in Helvetica by our
          // own table and this is whatever font the system resolved. That is the
          // text box's situation, and it is why a stamp is one *word* --- a word
          // that overflows is visibly wrong, where a paragraph broken in a
          // different place is not.
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = OUTLINE_WIDTH * this.zoom * dpr;
          ctx.strokeRect(left, top, width, height);
          const word = mark.stamp ? stampWord(mark.stamp) : "";
          const innerW = width - STAMP_INSET * 2 * this.zoom * dpr;
          const innerH = height - STAMP_INSET * 2 * this.zoom * dpr;
          if (word && innerW > 0 && innerH > 0) {
            ctx.fillStyle = markInk(mark.color, false);
            ctx.textBaseline = "alphabetic";
            // One measurement at a nominal size, scaled: `measureText` is linear
            // in the font size, so this is one call rather than a search.
            ctx.font = "100px Helvetica, Arial, sans-serif";
            const unit = Math.max(ctx.measureText(word).width / 100, 1e-6);
            const size = Math.max(1, Math.min(innerW / unit, innerH / STAMP_CAP));
            ctx.font = `${size}px Helvetica, Arial, sans-serif`;
            const drawn = ctx.measureText(word).width;
            ctx.fillText(word, left + (width - drawn) / 2, top + (height + size * STAMP_CAP) / 2);
          }
        } else if (style === "icon") drawBubble(ctx, left, top, width, height);
        else if (style === "outline") {
          // Stroked, not filled, which is the whole of what a box is --- and
          // the same decision `save.rs` makes with `re S` for the file. A
          // filled box hides what it was drawn around, which is the one thing
          // it exists not to do.
          //
          // The stroke straddles the path, so half of it falls outside the
          // rectangle. That is correct here and wrong in the file, where the
          // appearance stream's `/BBox` would clip it --- see `outline_path`,
          // which insets for exactly that reason and which the overlay must not
          // copy, or the two would draw the box at two different sizes.
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = OUTLINE_WIDTH * this.zoom * dpr;
          ctx.strokeRect(left, top, width, height);
        } else if (style === "ellipse") {
          // Stroked like the box, and the same argument for it: a filled ring
          // hides what it was drawn around. What differs is only the path.
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = OUTLINE_WIDTH * this.zoom * dpr;
          traceEllipse(ctx, left, top, width, height);
          ctx.stroke();
        } else if (style === "link") {
          // A dashed frame and a faint wash, and only here: the saved `/Link`
          // draws nothing, so this is how a reader sees where it is.
          ctx.save();
          ctx.globalCompositeOperation = "source-over";
          ctx.fillStyle = markInk(mark.color, false);
          ctx.globalAlpha = 0.1;
          ctx.fillRect(left, top, width, height);
          ctx.globalAlpha = 1;
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = Math.max(1, this.zoom * dpr);
          ctx.setLineDash([4 * dpr, 3 * dpr]);
          ctx.strokeRect(left, top, width, height);
          ctx.restore();
        } else if (style === "field") {
          // A field that is placed and not yet saved: a faint wash, a dashed
          // frame and its name. Dashed like a drag's preview and for a related
          // reason: this is not what the page will look like, it is where a
          // field will be. A saved text field draws nothing until it is filled.
          //
          // The name goes on with `fillText`, which puts pixels on a canvas and
          // is no markup sink --- see the text box above.
          ctx.save();
          ctx.globalCompositeOperation = "source-over";
          ctx.fillStyle = markInk(mark.color, false);
          ctx.globalAlpha = 0.12;
          ctx.fillRect(left, top, width, height);
          ctx.globalAlpha = 1;
          ctx.strokeStyle = markInk(mark.color, false);
          ctx.lineWidth = Math.max(1, this.zoom * dpr);
          ctx.setLineDash([4 * dpr, 3 * dpr]);
          ctx.strokeRect(left, top, width, height);
          ctx.setLineDash([]);
          if (mark.field?.border && mark.field.kind !== "checkbox" && mark.field.kind !== "radio") {
            // The line the saved field will draw round itself, inside the
            // dashed frame: solid, black and one point, as `formfields.rs`
            // writes it.
            const line = Math.max(1, this.zoom * dpr);
            ctx.strokeStyle = "rgb(0, 0, 0)";
            ctx.lineWidth = line;
            ctx.strokeRect(
              left + line * 1.5,
              top + line * 1.5,
              width - line * 3,
              height - line * 3,
            );
          }
          const size = Math.min(FIELD_LABEL_PT * this.zoom * dpr, height * 0.8);
          if (size >= 6 * dpr) {
            ctx.beginPath();
            ctx.rect(left, top, width, height);
            ctx.clip();
            ctx.fillStyle = markInk(mark.color, false);
            ctx.font = `${size}px Helvetica, Arial, sans-serif`;
            ctx.textBaseline = "middle";
            // The name as it is being typed, when its box is open.
            ctx.fillText(this.drafts.noteOf(mark), left + 3 * dpr, top + height / 2);
          }
          ctx.restore();
        } else {
          // `fill`, and the only kind that reaches it is a highlight --- the
          // blend was set per mark above. This was a bare `else` catching
          // whatever the chain above had no branch for, so a kind nobody
          // painted was drawn as a filled rectangle: a wrong picture rather
          // than a missing one, and nothing could go red. `paintOf` is
          // exhaustive, so a new kind is a compile error there instead.
          ctx.fillRect(left, top, width, height);
        }
      }
    }
    // Put back what the caller set, because the two below still rely on it.
    ctx.globalCompositeOperation = "multiply";
  }

  /**
   * The box being dragged, as a dashed outline.
   *
   * **Dashed, where the committed mark is solid**, so the two are never
   * confused: a preview is not yet a mark, and a reader who lets go expects
   * something to change. Drawn from the two page-space corners rather than from
   * the pointer's client position, so it stays on the paper when the view
   * scrolls under a held pointer.
   *
   * Refuses nothing. `boxQuad`'s minimum applies when the drag *ends*; showing
   * a reader the rectangle they are dragging, however small, is what tells them
   * the tool is armed and working.
   */
  private paintDrawing(ctx: CanvasRenderingContext2D, dpr: number): void {
    // **Ink first, and a rectangle is the wrong preview for it.** This painted
    // the rubber band for *every* live drag, ink included, so a reader drawing
    // freehand watched a dashed box stretch from where they pressed to wherever
    // the pen was --- their line appearing only after they let go. It shipped in
    // the commit that added ink and no check saw it: the overlay phase paints
    // marks the model has, and a preview is by definition not one of those.
    //
    // Drawn before the `!live` return, because the strokes already finished
    // have to stay on screen between them: a drawing is several strokes and the
    // reader is looking at the ones they have made while deciding on the next.
    this.paintInkPreview(ctx, dpr);
    this.paintCommentGhost(ctx, dpr);
    this.paintCropPreview(ctx, dpr);
    this.paintGraphic(ctx, dpr);

    const live = this.drawing;
    if (!live || !dragsABox(this.drawArmed)) return;
    const origin = this.scroller.pageOrigin(live.slot);
    const left = Math.min(live.from.x, live.to.x);
    const top = Math.min(live.from.y, live.to.y);
    const right = Math.max(live.from.x, live.to.x);
    const bottom = Math.max(live.from.y, live.to.y);

    ctx.globalCompositeOperation = "source-over";
    ctx.strokeStyle = PREVIEW_STROKE;
    ctx.lineWidth = Math.max(1, OUTLINE_WIDTH * this.zoom * dpr);
    ctx.setLineDash([6 * dpr, 4 * dpr]);
    // **The preview is the shape that will be committed**, which is the lesson
    // the note above records rather than a new one: a rectangle was the wrong
    // preview for ink, and it is the wrong preview for an ellipse for the same
    // reason. A reader dragging out a ring should watch a ring, not a box that
    // turns into one when they let go.
    const px = (origin.left + left * this.zoom) * dpr;
    const py = (origin.top + top * this.zoom - this.scrollTop) * dpr;
    const pw = (right - left) * this.zoom * dpr;
    const ph = (bottom - top) * this.zoom * dpr;
    const placed = this.tool.kind === "draw" ? (this.tool.image ?? this.tool.picture) : undefined;
    if (
      (this.drawArmed === "signature" || this.drawArmed === "picture") &&
      placed &&
      this.signaturePreview
    ) {
      const quad = fitSignature({ left, top, right, bottom }, placed);
      const width = (quad.right - quad.left) * this.zoom * dpr;
      const height = (quad.bottom - quad.top) * this.zoom * dpr;
      ctx.drawImage(this.signaturePreview, px, py, width, height);
      ctx.strokeRect(px, py, width, height);
    } else if (this.drawArmed === "ellipse") {
      traceEllipse(ctx, px, py, pw, ph);
      ctx.stroke();
    } else ctx.strokeRect(px, py, pw, ph);
    // Put back, or every later stroke on this context is dashed --- the mark
    // outlines above are painted on the same canvas on the next frame.
    ctx.setLineDash([]);
  }

  /** The selected graphic: a solid outline and a light tint inside it. */
  private paintGraphic(ctx: CanvasRenderingContext2D, dpr: number): void {
    const live = this.graphic;
    if (!live) return;
    const origin = this.scroller.pageOrigin(live.slot);
    const x0 = (origin.left + live.box.left * this.zoom) * dpr;
    const y0 = (origin.top + live.box.top * this.zoom - this.scrollTop) * dpr;
    const x1 = (origin.left + live.box.right * this.zoom) * dpr;
    const y1 = (origin.top + live.box.bottom * this.zoom - this.scrollTop) * dpr;
    ctx.save();
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = GRAPHIC_FILL;
    ctx.fillRect(x0, y0, x1 - x0, y1 - y0);
    ctx.strokeStyle = PREVIEW_STROKE;
    ctx.lineWidth = 2 * dpr;
    ctx.setLineDash([]);
    ctx.strokeRect(x0 - dpr, y0 - dpr, x1 - x0 + 2 * dpr, y1 - y0 + 2 * dpr);
    ctx.restore();
  }

  /**
   * What a crop would keep, and what it would throw away.
   *
   * **The scrim is the preview, and the rectangle is the hole in it.** A dashed
   * outline alone --- which is what every other gesture here gets --- says "a
   * rectangle is being dragged" and says nothing about which side of it
   * survives. A crop is the one gesture in the application that *removes*
   * something the reader can see, so the feedback has to be about the removal:
   * the four bands outside the rectangle are darkened, and what stays bright is
   * exactly what the page will become.
   *
   * Four `fillRect`s rather than one path with a hole, because the even-odd fill
   * rule and a reversed sub-path are two more things to get right for a result
   * a reader cannot tell apart. Clipped to the page and not to the viewport, so
   * a reader who has scrolled the page's top out of view still sees the scrim
   * end where the paper does.
   */
  private paintCropPreview(ctx: CanvasRenderingContext2D, dpr: number): void {
    const live = this.cropDrawing;
    if (!live) return;
    // **The redaction's preview is this one inverted, and the inversion is the
    // point.** Both gestures are the same drag; a crop keeps the inside and a
    // redaction destroys it, so shading the same band for both would leave the
    // reader with no way to tell from the screen which tool is armed. The scrim
    // marks what goes: outside the rectangle for a crop, inside it for a
    // redaction.
    const marking = this.tool.kind === "redact";
    // A signature's rectangle keeps and removes nothing, so it has no scrim:
    // only the dashed outline, which is where the signature will be.
    const scrim = this.tool.kind !== "place";
    const origin = this.scroller.pageOrigin(live.slot);
    const size = this.laidSize(live.slot);
    // The page's own rectangle on screen, which the scrim is bounded by.
    const px0 = origin.left * dpr;
    const py0 = (origin.top - this.scrollTop) * dpr;
    const px1 = (origin.left + size.width * this.zoom) * dpr;
    const py1 = (origin.top + size.height * this.zoom - this.scrollTop) * dpr;

    // Clamped exactly as the committed rectangle will be, so the preview and the
    // result cannot disagree about a drag that left the page --- which is one
    // flick of the wrist at the edge and the commonest way to draw a crop.
    const quad = boxQuad(live.from, live.to, size);
    const kept = quad ?? { left: 0, top: 0, right: 0, bottom: 0 };
    const kx0 = (origin.left + kept.left * this.zoom) * dpr;
    const ky0 = (origin.top + kept.top * this.zoom - this.scrollTop) * dpr;
    const kx1 = (origin.left + kept.right * this.zoom) * dpr;
    const ky1 = (origin.top + kept.bottom * this.zoom - this.scrollTop) * dpr;

    ctx.save();
    ctx.globalCompositeOperation = "source-over";
    ctx.fillStyle = marking ? REDACT_FILL : CROP_SCRIM;
    // Which bands those are is `scrimBands`, not this loop: the inversion is
    // the whole distinction between the two tools and a branch written inside
    // this call sequence would be reachable by no test --- the fake DOM's
    // `getContext` answers `null`, so nothing here runs under vitest at all.
    for (const [x, y, w, h] of scrim
      ? scrimBands(
          marking,
          { x0: px0, y0: py0, x1: px1, y1: py1 },
          { x0: kx0, y0: ky0, x1: kx1, y1: ky1 },
        )
      : []) {
      ctx.fillRect(x, y, w, h);
    }

    // The outline as well, dashed, which is what says the rectangle is still
    // being dragged rather than already applied --- the scrim alone would look
    // like a crop that had happened and left the rest of the paper showing.
    // Blue for a crop and red for a redaction, matching the fill each one drew.
    ctx.strokeStyle = marking ? REDACT_EDGE : PREVIEW_STROKE;
    ctx.lineWidth = Math.max(1, OUTLINE_WIDTH * this.zoom * dpr);
    ctx.setLineDash([6 * dpr, 4 * dpr]);
    ctx.strokeRect(kx0, ky0, kx1 - kx0, ky1 - ky0);
    ctx.restore();
  }

  /**
   * The bubble the comment tool would drop, following the pointer.
   *
   * **This is what the reader asked the cursor to become.** Arming a shape tool
   * gives a crosshair and nothing else, which is enough for a shape --- the
   * reader is about to drag out a rectangle and will watch it grow. A comment
   * is one press, so between arming and pressing there is no feedback at all,
   * and the command that used to drop the bubble at the top-left corner of the
   * page reads as one that ignores where you are pointing. Reported from use.
   *
   * A cursor image was the obvious answer and is the worse one. It cannot show
   * the *size* the icon will be, so it would not move with the zoom; it is drawn
   * by the window server rather than by us, so it cannot sit under the page's
   * own colours; and a `url(data:...)` in a `cursor` rule is an image load,
   * which the application's `default-src 'self'` policy has an opinion about.
   * This is a shape on our own canvas, in the same dashed preview blue as every
   * other gesture in progress, and it goes exactly where the mark will go
   * because {@link iconQuad} is what places both.
   *
   * It keeps following the pointer while the button is held, and the release
   * drops the comment there ({@link commentGhostAt}). No ghost at all during
   * the press left the rubber band as the only preview, which reads as a box
   * being dragged out.
   */
  private paintCommentGhost(ctx: CanvasRenderingContext2D, dpr: number): void {
    if (this.drawArmed !== "note") return;
    const live = this.drawing;
    const at = commentGhostAt(
      this.armedAt,
      live
        ? { from: { slot: live.slot, ...live.from }, to: { slot: live.slot, ...live.to } }
        : null,
    );
    if (!at) return;
    if (!this.scroller.visiblePages().includes(at.slot)) return;

    const quad = iconQuad(at.x, at.y, this.laidSize(at.slot));
    const origin = this.scroller.pageOrigin(at.slot);
    const left = (origin.left + quad.left * this.zoom) * dpr;
    const top = (origin.top + quad.top * this.zoom - this.scrollTop) * dpr;
    const width = (quad.right - quad.left) * this.zoom * dpr;
    const height = (quad.bottom - quad.top) * this.zoom * dpr;

    ctx.save();
    ctx.globalCompositeOperation = "source-over";
    // Filled faintly as well as outlined, because an outline alone at this size
    // is a few dashes and reads as a smudge over text. The fill is the preview
    // blue at a fifth, so what is underneath stays legible.
    ctx.fillStyle = GHOST_FILL;
    ctx.strokeStyle = PREVIEW_STROKE;
    ctx.lineWidth = Math.max(1, OUTLINE_WIDTH * this.zoom * dpr);
    ctx.setLineDash([5 * dpr, 3 * dpr]);
    drawBubble(ctx, left, top, width, height, PREVIEW_STROKE);
    ctx.restore();
  }

  /**
   * The drawing in progress: the strokes already made, and the one being drawn.
   *
   * **In the preview colour rather than the mark's**, which is the rule the
   * box's dashed outline states: a preview is not yet a mark, and a reader who
   * presses Enter expects something to change. Dashing a freehand line would
   * make it look like a different *kind* of mark rather than an unfinished one,
   * so the colour carries it and the weight stays honest at the armed nib.
   *
   * **The weight is the reader's and the colour is not, and the asymmetry is the
   * point.** A preview says *this is not a mark yet*, which the colour carries;
   * it also has to say *this is how thick your line will be*, which nothing else
   * can. Drawing the preview at {@link INK_WIDTH} while {@link setNib} held
   * something else would answer the second question wrongly, and the reader
   * would only find out after committing.
   *
   * Both in one pass, because they are one thing to the reader: the stroke under
   * the pen is the newest part of the drawing, not a separate object.
   */
  private paintInkPreview(ctx: CanvasRenderingContext2D, dpr: number): void {
    const pending = this.inking;
    const armed = this.drawArmed;
    if (armed !== null && (drawsALine(armed) || placesCorners(armed))) {
      this.paintCornerPreview(ctx, dpr, armed);
      return;
    }
    const live = armed === "ink" ? this.drawing : null;
    if (!pending && !live) return;
    const slot = pending?.slot ?? live?.slot;
    if (slot === undefined) return;

    const origin = this.scroller.pageOrigin(slot);
    ctx.globalCompositeOperation = "source-over";
    ctx.strokeStyle = PREVIEW_STROKE;
    const width = this.previewNib(slot);
    if (width === undefined) return;
    ctx.lineWidth = width * this.zoom * dpr;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    const strokes = [...(pending?.strokes ?? [])];
    // The live one only while it is on the same page as the rest --- `begin`
    // refuses a stroke elsewhere, so this can only differ before the first
    // stroke is kept, and then `pending` is null and the live one is the page.
    if (live && live.slot === slot) strokes.push(live.points);

    for (const stroke of strokes) {
      const [first, ...rest] = stroke.map((point) => this.laidPointOn(slot, point));
      if (!first) continue;
      ctx.beginPath();
      ctx.moveTo(
        (origin.left + first.x * this.zoom) * dpr,
        (origin.top + first.y * this.zoom - this.scrollTop) * dpr,
      );
      for (const point of rest) {
        ctx.lineTo(
          (origin.left + point.x * this.zoom) * dpr,
          (origin.top + point.y * this.zoom - this.scrollTop) * dpr,
        );
      }
      ctx.stroke();
    }
  }

  /**
   * A line, an arrow, a polygon or a polyline being drawn: the corners placed
   * so far and, while the button is held, the segment to the pointer. In the
   * preview colour at the armed nib, for {@link paintInkPreview}'s reason.
   */
  private paintCornerPreview(ctx: CanvasRenderingContext2D, dpr: number, kind: MarkKind): void {
    const live = this.drawing;
    const slot = this.inking?.slot ?? live?.slot;
    if (slot === undefined) return;
    const points = drawsALine(kind)
      ? live
        ? [live.from, live.to]
        : []
      : [...(this.inking?.strokes[0] ?? []), ...(live && live.slot === slot ? [live.to] : [])];
    if (points.length === 0) return;
    const origin = this.scroller.pageOrigin(slot);
    ctx.globalCompositeOperation = "source-over";
    ctx.strokeStyle = PREVIEW_STROKE;
    const page = this.pages.idOf(slot);
    const unit = page === undefined ? undefined : this.measures.pageUnit(page);
    if (unit === undefined) return;
    const width = this.nib / unit;
    ctx.lineWidth = width * this.zoom * dpr;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    strokeSegments(
      ctx,
      points.map((point) => {
        const laid = this.laidPointOn(slot, point);
        return {
          x: (origin.left + laid.x * this.zoom) * dpr,
          y: (origin.top + laid.y * this.zoom - this.scrollTop) * dpr,
        };
      }),
      kind,
      arrowHead(width, unit) * this.zoom * dpr,
    );
  }

  private paintSelection(
    ctx: CanvasRenderingContext2D,
    dpr: number,
    visible: readonly number[],
  ): void {
    if (!this.selection) return;
    ctx.fillStyle = SELECTION_FILL;

    for (const page of visible) {
      const origin = this.scroller.pageOrigin(page);
      for (const quad of this.selection.quadsOn(page, (at) => this.textOn(at))) {
        const left = (origin.left + quad.left * this.zoom) * dpr;
        const top = (origin.top + quad.top * this.zoom - this.scrollTop) * dpr;
        ctx.fillRect(
          left,
          top,
          (quad.right - quad.left) * this.zoom * dpr,
          (quad.bottom - quad.top) * this.zoom * dpr,
        );
      }
    }
  }

  // --- Find in document ----------------------------------------------------

  private searchStatus(): SearchStatus {
    return {
      query: this.searcher.query,
      options: this.searchOptions,
      total: this.searcher.matches.length,
      index: this.currentMatch < 0 ? 0 : this.currentMatch + 1,
      scanned: this.searcher.scanned,
      toScan: this.searcher.toScan,
      // The viewer's own scope, not the scan's copy of it. They agree the
      // moment there is a query --- `search` hands one to the other in the same
      // synchronous step --- and disagree exactly when there is not: a scope
      // taken with an empty find bar is remembered here and never reaches the
      // scan, so the scan's copy said "not scoped" while the button that sets
      // it toggles on {@link searchScoped}. Pressing it then rendered off and
      // behaved on, which is the one state a toggle must not have.
      scoped: this.searchScope !== null,
      running: this.searcher.running,
      unread: this.searcher.unread,
      textless: this.searcher.textless,
      unsearchablePages: this.searcher.unsearchablePages,
      mappingKnown: this.searcher.mappingKnown,
      problem: this.searcher.problem,
    };
  }

  /**
   * Starts a scan for `query`, replacing any scan in progress.
   *
   * It begins at the page being read and wraps, so the first hit a reader is
   * shown is the next one after where they are rather than the first one in the
   * document --- which on a 775-page manual is the difference between a useful
   * search and a jump to the beginning.
   */
  search(query: string, jumpToFirst = true): void {
    this.jumpToFirstMatch = jumpToFirst;
    this.searchOn(query, null);
  }

  /** Runs `query` from the page being read, or from `from` and past it. */
  private searchOn(query: string, from: TextPlace | null): void {
    this.currentMatch = -1;
    this.searchFrom = from;
    const page = from?.page ?? this.currentPage();
    this.scan = this.searcher.run(query, page, this.searchOptions, this.searchScope, from !== null);
    this.wake();
  }

  /** Carry the selection into the next text update only when every hit moved. */
  prepareReplacement(matches: readonly Match[], words: string, replaced: number): void {
    if (!this.searchScope || !replaced || replaced !== matches.length) return;
    this.searchScope = scopeAfter(this.searchScope, matches, words);
    this.adjustedScope = this.searchScope;
  }

  /**
   * Goes on to the match after one that was replaced.
   *
   * The edit has already started the search again, over the changed text and
   * from the page in view (`setTextEdits`). This starts it from the replaced
   * match instead, whose old index means nothing in the new list.
   */
  searchPast(match: Match, replacement: string): void {
    this.jumpToFirstMatch = true;
    this.searchOn(this.searcher.query, placeAfter(match, replacement));
  }

  /** False if another search took over while the caller waited for matches. */
  async searchDone(): Promise<boolean> {
    const pending = this.scan;
    await pending;
    return pending === this.scan;
  }

  /**
   * Confines the search to what is selected, and rescans.
   *
   * Returns whether there was a selection to confine it to. The scope is a
   * **snapshot** taken here, not a live reading --- see `SearchScope`, which has
   * why: clicking on the page clears the selection, so a live scope would
   * quietly become the whole document while the find bar still said otherwise.
   *
   * The selection itself is left alone. A reader who scoped a search is looking
   * at the range they drew, and clearing it would take away the only thing on
   * screen saying what the search is confined to.
   */
  scopeSearchToSelection(): boolean {
    const selection = this.selection;
    if (!selection) return false;
    const scope: SearchScope = [];
    for (const page of selection.pages()) {
      const range = selection.rangeOn(page);
      if (range) scope.push({ page, from: range.from, to: range.to });
    }
    if (scope.length === 0) return false;
    this.searchScope = scope;
    if (this.searcher.query) this.search(this.searcher.query);
    else this.wake();
    return true;
  }

  /** Lets the search see the whole document again, and rescans. */
  clearSearchScope(): void {
    if (!this.searchScope) return;
    this.searchScope = null;
    if (this.searcher.query) this.search(this.searcher.query);
    else this.wake();
  }

  /** Whether the search is confined to a selection. */
  get searchScoped(): boolean {
    return this.searchScope !== null;
  }

  /**
   * The ranges the search is confined to, or null.
   *
   * For `viewercheck.ts`, and it earns the accessor: a check that derives the
   * scope's bounds from the matches it got back cannot fail, because a filter
   * that stopped clipping widens the bounds it is measured against in the same
   * step. Two mutations survived exactly that way.
   */
  get searchScopeRanges(): readonly ScopeRange[] | null {
    return this.searchScope;
  }

  /** OCR offsets expire with this viewer, even if the page order survives. */
  get restorableSearchScope(): readonly ScopeRange[] | null {
    if (
      this.searchScope?.some((range) => {
        const source = this.pages.addressOf(range.page, this.opts.doc);
        return source && this.recovery.has(source.doc, source.page);
      })
    )
      return null;
    return this.searchScope;
  }

  /** Restores a tab's search without widening a search confined to a selection. */
  restoreSearch(query: string, options: SearchOptions, scope: readonly ScopeRange[] | null): void {
    this.searchOptions = options;
    this.searchScope = scope ? scope.map((range) => ({ ...range })) : null;
    if (query) this.search(query, false);
    else this.wake();
  }

  /**
   * Changes how the query is matched, rescanning if there is one.
   *
   * A toggle with no query is remembered rather than refused --- the next search
   * uses it --- but nothing is asked of the backend, because there is nothing to
   * ask about and a scan of 775 pages for `""` is not free just because it finds
   * nothing.
   */
  setSearchOptions(options: SearchOptions): void {
    if (sameOptions(options, this.searchOptions)) return;
    this.searchOptions = options;
    if (this.searcher.query) this.search(this.searcher.query);
    else this.wake();
  }

  /** How a query is currently matched. */
  get searchOptionsNow(): SearchOptions {
    return this.searchOptions;
  }

  /** Drops the query and its results. */
  clearSearch(): void {
    this.currentMatch = -1;
    // The scope goes with the query. It was drawn to narrow *this* search, and
    // leaving it behind would silently narrow the next one --- with the find
    // bar empty, there would be nothing on screen saying so.
    this.searchScope = null;
    this.searcher.clear();
    this.wake();
  }

  /** Moves to the next match, wrapping at the end. */
  nextMatch(): void {
    void this.goToMatch(this.currentMatch + 1);
  }

  /** Moves to the previous match, wrapping at the start. */
  prevMatch(): void {
    void this.goToMatch(this.currentMatch < 0 ? -1 : this.currentMatch - 1);
  }

  /**
   * Moves to a particular match, by its index in {@link searchMatches}.
   *
   * What the results panel calls. Out-of-range wraps rather than being refused,
   * which is the same rule the two steppers get and matters here for the same
   * reason: the list a row was clicked in can be one reply older than the list
   * the index is resolved against.
   */
  showMatch(index: number): void {
    void this.goToMatch(index);
  }

  /**
   * Marks the boxes a LaTeX source line made on page `filePage` of the opened
   * file, counted from 0, and lands on the first, a little below the top of the
   * window. Through {@link goToDestination}, so Back returns to where the
   * reader was.
   *
   * A page of the *file*, because that is what SyncTeX names: once pages are
   * inserted, deleted or moved it is no longer the slot it is shown in, so it
   * is looked up as a link's page is. A page an edit removed marks nothing and
   * moves nothing. The first box is placed under the crop and every turn, as
   * {@link showRegion} places its rectangle and as the boxes are painted.
   */
  showSourceBoxes(filePage: number, rects: readonly SourceRect[]): void {
    const slot = this.pages.slotOf(filePage);
    const id = slot === undefined ? undefined : this.pages.idOf(slot);
    if (slot === undefined || id === undefined) {
      this.sourceBoxes = null;
      this.wake();
      return;
    }
    this.sourceBoxes = { page: id, rects };
    const first = rects[0];
    const top = first
      ? this.viewRectOn(slot, [first.x, first.top, first.x + first.width, first.top + first.height])
          .top
      : null;
    this.scrollToDestination(slot, top === null ? null : Math.max(0, top - SOURCE_MARGIN_PT));
    this.wake();
  }

  /**
   * Paints the words a comparison found changed on this side: `removed` on the
   * older document, `added` on the newer. `spans` are slots and character
   * indices of the text {@link loadText} gave, as `compare.rs` handed them back.
   */
  setDifferences(spans: readonly Painted[], side: "removed" | "added"): void {
    this.differences = { spans, side, current: -1 };
    this.wake();
  }

  /** Makes change `index` the one painted as current, or none with -1. */
  setCurrentDifference(index: number): void {
    if (!this.differences) return;
    this.differences = { ...this.differences, current: index };
    this.wake();
  }

  /** Takes a comparison's paint away. */
  clearDifferences(): void {
    this.differences = null;
    this.wake();
  }

  /** The comparison's spans and the current change, for the checks. */
  get differenceMarks(): {
    spans: readonly Painted[];
    side: "removed" | "added";
    current: number;
  } | null {
    return this.differences;
  }

  /** How many pages the document shows now, inserted and deleted ones counted. */
  get slotCount(): number {
    return this.pages.length;
  }

  /**
   * A page's text as the view shows it, fetched when it is not here; `null`
   * for a page tpdf made, which has none. What a comparison is made from.
   */
  async loadText(slot: number): Promise<PageText | null> {
    const at = this.textAt(slot);
    if (!at) return null;
    const text = await at.cache.load(at.page, at.placement);
    if (!text) throw new Error(TEXT().comparisonReadFailed(slot + 1));
    return text;
  }

  /**
   * Scrolls character `index` of `slot` a third of the way down the window,
   * where a search hit is put, through {@link goToDestination} so Back returns.
   * The page's top when its text has no box for that character.
   */
  async showText(slot: number, index: number): Promise<void> {
    const clamped = Math.max(0, Math.min(slot, this.pages.length - 1));
    const text = await this.loadOn(clamped);
    // The load outlives a document being closed; see `goToMatch`.
    if (this.life.ended) return;
    const length = text?.codes.length ?? 0;
    const at = Math.max(0, Math.min(index, length - 1));
    const [first] = text && length > 0 ? runsFor(text, at, at + 1) : [];
    const third = this.viewportSize().height / 3 / this.zoom;
    this.scrollToDestination(clamped, first ? Math.max(0, first.top - third) : null);
    this.wake();
  }

  /** Takes the forward search's marks away. */
  clearSourceBoxes(): void {
    this.sourceBoxes = null;
    this.wake();
  }

  /**
   * The forward search's marks, for the checks: the slot their page is in
   * now, or `null` when none are marked or their page has gone.
   */
  get sourceMarks(): { page: number; rects: readonly SourceRect[] } | null {
    const marked = this.sourceBoxes;
    const slot = marked ? this.pages.slotOfId(marked.page) : undefined;
    return marked && slot !== undefined ? { page: slot, rects: marked.rects } : null;
  }

  /** Index of the current match in {@link searchMatches}, or -1. */
  get matchIndex(): number {
    return this.currentMatch;
  }

  /** Matches found so far. For the check harness. */
  get searchMatches(): readonly Match[] {
    return this.searcher.matches;
  }

  /** Whether a scan is still running. For the check harness. */
  get searching(): boolean {
    return this.searcher.running;
  }

  /** Why the current result set cannot be marked in full. */
  get searchMarkRefusal(): string | null {
    return this.searcher.markingRefusal;
  }

  /** Wall time of the last completed scan, in ms. For the check harness. */
  get searchElapsedMs(): number {
    return this.searcher.elapsedMs;
  }

  /**
   * Called for every page the scan finishes.
   *
   * A new search jumps to its first match. Restoring a search keeps the saved
   * viewport. A scan that kept
   * moving the viewport as it went would drag a reader through the document
   * while they were trying to read the hit they were already shown.
   */
  private onSearchProgress(): void {
    if (this.jumpToFirstMatch && this.currentMatch < 0 && this.searcher.matches.length > 0) {
      const { matches, running } = this.searcher;
      const first = this.searchFrom ? matchFrom(matches, this.searchFrom, running) : 0;
      if (first >= 0) void this.goToMatch(first);
    }
    this.wake();
  }

  /**
   * Scrolls the match at `index` into view, wrapping the index into range.
   *
   * The page's text has to be loaded to know where on the page the match is,
   * and on a page the reader has never visited it will not be --- so this is
   * async, and the scroll happens when the answer arrives rather than being
   * approximated from the page top.
   */
  private async goToMatch(index: number): Promise<void> {
    const count = this.searcher.matches.length;
    if (count === 0) return;

    const wrapped = ((index % count) + count) % count;
    const match = this.searcher.matches[wrapped];
    if (!match) return;
    this.currentMatch = wrapped;
    this.wake();

    const text = await this.loadOn(match.page);
    // The load outlives a document being closed --- it is an IPC round trip and
    // nothing withdraws it --- so the scroll below would run against a torn-down
    // scroller. See `life`.
    if (!text || this.life.ended || this.searcher.matches[this.currentMatch] !== match) return;
    const [half] = matchHalves([match]);
    const [first] = runsFor(text, half!.from, half!.to);
    const top = this.scroller.pageTopOf(match.page) + (first ? first.top * this.zoom : 0);
    // A third down rather than at the top edge: a hit flush against the top of
    // the viewport has no context above it and reads as though the line before
    // it is missing.
    const viewport = this.viewportSize();
    this.scrollTo(top - viewport.height / 3);
    if (first) {
      const origin = this.scroller.pageOrigin(match.page).left;
      const left = origin + first.left * this.zoom;
      const right = origin + first.right * this.zoom;
      // Keep a visible hit still. For an overwide hit, reveal its start.
      const delta =
        left < 0 || right - left > viewport.width ? left : Math.max(0, right - viewport.width);
      if (delta !== 0) this.panBy(delta);
    }
    this.wake();
  }

  /**
   * Paints every match on a visible page, and the current one differently.
   *
   * A linear scan of every match each frame, which on a common word in a long
   * document is tens of thousands of comparisons --- cheap enough to measure as
   * nothing next to the rest of a frame, and the alternative is a page-keyed
   * index that has to be kept in step with a list that is still growing.
   */
  private paintMatches(
    ctx: CanvasRenderingContext2D,
    dpr: number,
    onScreen: readonly number[],
  ): void {
    const matches = this.searcher.matches;
    if (matches.length === 0) return;

    const visible = new Set(onScreen);
    for (let index = 0; index < matches.length; index++) {
      const match = matches[index];
      if (!match) continue;
      ctx.fillStyle = index === this.currentMatch ? CURRENT_MATCH_FILL : MATCH_FILL;

      // Two halves when the hit runs over a page break, and each is painted by
      // the page it belongs to --- there is no shared coordinate space between
      // two pages, so one rectangle cannot span them. `Infinity` is the first
      // half's end because it runs to wherever that page's text stops, which
      // this does not have to know and `runsFor` clamps.
      for (const { slot, from, to } of matchHalves([match])) {
        if (!visible.has(slot)) continue;
        const text = this.textOn(slot);
        if (!text) continue;
        const origin = this.scroller.pageOrigin(slot);
        for (const quad of runsFor(text, from, to)) {
          ctx.fillRect(
            (origin.left + quad.left * this.zoom) * dpr,
            (origin.top + quad.top * this.zoom - this.scrollTop) * dpr,
            (quad.right - quad.left) * this.zoom * dpr,
            (quad.bottom - quad.top) * this.zoom * dpr,
          );
        }
      }
    }
  }

  /**
   * Paints a comparison's changed words on the visible pages, as
   * {@link paintMatches} paints hits: one rectangle per run of a span's
   * characters on a line, through `runsFor`.
   */
  private paintDifferences(
    ctx: CanvasRenderingContext2D,
    dpr: number,
    onScreen: readonly number[],
  ): void {
    const shown = this.differences;
    if (!shown || shown.spans.length === 0) return;
    const visible = new Set(onScreen);
    const [fill, current] =
      shown.side === "removed"
        ? [REMOVED_FILL, CURRENT_REMOVED_FILL]
        : [ADDED_FILL, CURRENT_ADDED_FILL];
    for (const span of shown.spans) {
      if (!visible.has(span.page)) continue;
      // Not requested if missing, for `paintMatches`' reason.
      const text = this.textOn(span.page);
      if (!text) continue;
      ctx.fillStyle = span.change === shown.current ? current : fill;
      const origin = this.scroller.pageOrigin(span.page);
      for (const quad of runsFor(text, span.start, span.end)) {
        ctx.fillRect(
          (origin.left + quad.left * this.zoom) * dpr,
          (origin.top + quad.top * this.zoom - this.scrollTop) * dpr,
          (quad.right - quad.left) * this.zoom * dpr,
          (quad.bottom - quad.top) * this.zoom * dpr,
        );
      }
    }
  }

  /**
   * The forward search's boxes in CSS pixels on the overlay, where they are
   * painted: under the crop and every turn, as a mark is.
   */
  sourceBoxesOnScreen(): Quad[] {
    const marked = this.sourceMarks;
    if (!marked) return [];
    const origin = this.scroller.pageOrigin(marked.page);
    return marked.rects.map((rect) => {
      const quad = this.viewRectOn(marked.page, [
        rect.x,
        rect.top,
        rect.x + rect.width,
        rect.top + rect.height,
      ]);
      return {
        left: origin.left + quad.left * this.zoom,
        top: origin.top + quad.top * this.zoom - this.scrollTop,
        right: origin.left + quad.right * this.zoom,
        bottom: origin.top + quad.bottom * this.zoom - this.scrollTop,
      };
    });
  }

  /** Paints the forward search's boxes, when their page is on screen. */
  private paintSourceBoxes(
    ctx: CanvasRenderingContext2D,
    dpr: number,
    onScreen: readonly number[],
  ): void {
    const marked = this.sourceMarks;
    if (!marked || !onScreen.includes(marked.page)) return;
    ctx.fillStyle = SOURCE_FILL;
    for (const box of this.sourceBoxesOnScreen()) {
      ctx.fillRect(
        box.left * dpr,
        box.top * dpr,
        (box.right - box.left) * dpr,
        (box.bottom - box.top) * dpr,
      );
    }
  }

  /**
   * Keeps the screen-reader text in step with what is on screen.
   *
   * Runs every frame and is nearly free when nothing changed --- a page already
   * present is not touched, which is the property that keeps a reading cursor
   * alive across a scroll. See `a11y.ts`.
   */
  private syncAccessibleText(visible: readonly number[]): void {
    // Asked for here because a screen-reader user may never search, and is the
    // reader least able to tell that what they are being read is nonsense.
    //
    // This runs every frame and is therefore what *actually* triggers the fetch
    // for every document, ahead of the search path that was written first. At
    // most one fetch per document however often this runs, and it is off the
    // startup path -- which is the only place its measured 0.1--11.9 ms would
    // matter, since warm startup has ~25 ms of margin against its target.
    for (const slot of visible) {
      const at = this.pages.addressOf(slot, this.opts.doc);
      if (at) void this.searcher.ensureMapping(at.doc);
    }
    this.a11y.sync(
      visible,
      (slot) => {
        const source = this.textAt(slot);
        return source?.cache.peekUnturned(source.placement) ?? null;
      },
      (slot) => {
        const source = this.pages.addressOf(slot, this.opts.doc);
        return source !== undefined && this.searcher.unreadablePage(source);
      },
    );
    this.a11y.announce(this.currentPage());
  }

  /** The screen-reader text layer. For the check harness. */
  get accessibleText(): AccessibleText {
    return this.a11y;
  }

  /**
   * Asks for a page's text once, waking the loop when it lands.
   *
   * Keyed by the page of the *file*, like the cache itself: a page's text is a
   * property of the document rather than of where it currently sits, so a
   * deletion above it must not make it be fetched again.
   */
  private requestText(slot: number): void {
    const at = this.textAt(slot);
    if (!at) return;
    // The cache is asked rather than a set kept here. `TextCache` dedupes the
    // request but not the `.then` attached to it, and the frame loop would
    // attach a fresh one every frame of a scroll over a page still being
    // extracted --- so something has to remember. It has to be the cache,
    // because the cache is what *forgets*: a set here went stale the moment a
    // crop dropped a page's extraction, and that page was then never fetched
    // again and could not be selected on for the rest of the session.
    if (!at.cache.worthAsking(at.placement)) return;
    void at.cache.load(at.page, at.placement).then(() => this.wake());
  }

  /**
   * Loads the text of every visible page, so a click can land immediately.
   *
   * Extraction measured 1.4 ms on a dense page, and it shares the render thread
   * with tiles --- so this deliberately runs from the frame loop rather than
   * eagerly at open: on a 775-page document, asking for all of it up front would
   * put a minute of extraction in front of the first tile.
   */
  private prefetchText(visible: readonly number[]): void {
    for (const page of visible) this.requestText(page);
  }

  /** Geometry of the scrollbar thumb, in CSS pixels within the track. */
  private thumbRect(): { top: number; height: number } {
    // The track spans the surface, so its height *is* the viewport's --- read
    // from the cached measurement rather than off the element, because this
    // runs from the frame loop after the thumb's own style has been written,
    // which is exactly the sequence that forces a synchronous layout. See
    // {@link viewportSize}. The two differ only for a root of zero height,
    // where the cache floors at one pixel and the thumb is invisible either
    // way.
    const trackHeight = this.viewportSize().height;
    const { maxScroll } = this.scroller;
    const documentHeight = this.scroller.documentHeight;
    const height = Math.max(
      MIN_THUMB,
      Math.min(trackHeight, (this.viewportSize().height / documentHeight) * trackHeight),
    );
    const travel = trackHeight - height;
    const top = maxScroll > 0 ? (this.scrollTop / maxScroll) * travel : 0;
    return { top, height };
  }

  private paintThumb(): void {
    const { top, height } = this.thumbRect();
    this.thumb.style.top = `${top}px`;
    this.thumb.style.height = `${height}px`;
    this.track.style.visibility = this.scroller.maxScroll > 0 ? "visible" : "hidden";
  }

  /**
   * Starts a middle-button drag of the view.
   *
   * The gesture every PDF reader has: hold the middle button and the pages
   * follow the pointer. It is deliberately *not* a mode --- there is no hand
   * tool to arm and no state to leave behind --- so it costs a reader nothing
   * to discover and cannot be left switched on.
   *
   * It moves both axes, and the horizontal one only does anything past the
   * width of the window: `Scroller.maxPan` is zero at every fit zoom, so on an
   * ordinary document this is a vertical drag until the reader zooms in. It is
   * one of four ways across, with a sideways wheel, Shift with the wheel, and
   * the left and right arrows ({@link onWheel}, {@link onKeyDown}).
   */
  private readonly onPanStart = (event: PointerEvent): void => {
    if (event.button !== MIDDLE_BUTTON || this.panFrom) return;
    // The scrollbar is inside the root and has its own drag, exactly as
    // {@link onSelectStart} says of the primary button.
    if (this.track.contains(event.target as Node)) return;
    // A reader who pans and then presses an arrow key expects the arrow to
    // scroll, and `preventDefault` below is what would otherwise stop the
    // press moving focus here.
    this.root.focus();

    this.panFrom = {
      pointer: event.pointerId,
      x: event.clientX,
      y: event.clientY,
      top: this.scrollTop,
      pan: this.scroller.pan,
    };
    capture(this.root, event.pointerId);
    this.root.addEventListener("pointermove", this.onPanMove);
    this.root.addEventListener("pointerup", this.onPanEnd);
    this.root.addEventListener("pointercancel", this.onPanEnd);
    this.showCursor();
    // **Not tidiness.** A middle press inside a scrollable element starts the
    // platform's own autoscroll, which would then fight this drag and leave an
    // anchor glyph on the page; preventing the default on the pointer event is
    // what suppresses the compatibility mouse event it is built on.
    event.preventDefault();
  };

  /**
   * Moves the view to where the press would have put it.
   *
   * Both displacements are taken from the press rather than from the previous
   * move, for the reason {@link panFrom} gives.
   */
  private readonly onPanMove = (event: PointerEvent): void => {
    const from = this.panFrom;
    if (!from || from.pointer !== event.pointerId) return;
    // **The content follows the pointer.** Dragging down brings the page down
    // with it, which means the view has moved *up* the document -- so the
    // offsets are subtracted. This is the hand-tool convention every reader
    // uses, and the other one, where the view follows the pointer instead,
    // sends the page the opposite way from the hand holding it.
    this.scrollTo(from.top - (event.clientY - from.y));
    if (this.scroller.setPan(from.pan - (event.clientX - from.x))) this.wake();
  };

  /**
   * Ends the drag, whether the button came up or the gesture was taken away.
   *
   * `pointercancel` shares this handler because there is nothing to commit: a
   * pan has no result beyond where the view already is, so an interrupted one
   * is simply a shorter pan.
   */
  private readonly onPanEnd = (event: PointerEvent): void => {
    if (!this.panFrom || this.panFrom.pointer !== event.pointerId) return;
    this.panFrom = null;
    release(this.root, event.pointerId);
    this.root.removeEventListener("pointermove", this.onPanMove);
    this.root.removeEventListener("pointerup", this.onPanEnd);
    this.root.removeEventListener("pointercancel", this.onPanEnd);
    this.showCursor();
  };

  private readonly onTrackPointerDown = (event: PointerEvent): void => {
    if (this.trackDrag) return;
    const trackTop = this.track.getBoundingClientRect().top;
    const y = event.clientY - trackTop;
    const { top, height } = this.thumbRect();

    // Grab the thumb where it was clicked; click the bare track and it centres
    // there, which is what every native scrollbar on this platform does.
    this.trackDrag = {
      pointer: event.pointerId,
      offset: y >= top && y <= top + height ? y - top : height / 2,
    };
    capture(this.track, event.pointerId);
    this.track.addEventListener("pointermove", this.onTrackPointerMove);
    this.track.addEventListener("pointerup", this.onTrackPointerUp);
    // A cancelled drag ends as a release does: every move has already
    // scrolled, so a release has nothing left to commit and the two are one
    // handler. Without it the thumb kept following a pointer the browser had
    // taken away, until some later release on the track.
    this.track.addEventListener("pointercancel", this.onTrackPointerUp);
    this.dragTo(y);
    event.preventDefault();
  };

  private readonly onTrackPointerMove = (event: PointerEvent): void => {
    if (!this.trackDrag || this.trackDrag.pointer !== event.pointerId) return;
    this.dragTo(event.clientY - this.track.getBoundingClientRect().top);
  };

  private readonly onTrackPointerUp = (event: PointerEvent): void => {
    if (!this.trackDrag || this.trackDrag.pointer !== event.pointerId) return;
    this.trackDrag = null;
    release(this.track, event.pointerId);
    this.track.removeEventListener("pointermove", this.onTrackPointerMove);
    this.track.removeEventListener("pointerup", this.onTrackPointerUp);
    this.track.removeEventListener("pointercancel", this.onTrackPointerUp);
  };

  private dragTo(y: number): void {
    if (!this.trackDrag) return;
    const { height } = this.thumbRect();
    const travel = this.root.clientHeight - height;
    if (travel <= 0) return;
    const fraction = Math.max(0, Math.min(1, (y - this.trackDrag.offset) / travel));
    this.scrollTo(fraction * this.scroller.maxScroll);
  }
}
