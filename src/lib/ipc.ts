/**
 * The command boundary: which commands exist, and what each one takes and
 * answers.
 *
 * **`src-tauri/src/lib.rs` is the authority.** Its `generate_handler!` list is
 * the set of names and each `#[tauri::command]` signature is the pair of shapes;
 * when the two sides disagree, Rust is right and this file is stale. Field names
 * are the Rust identifiers verbatim, except on a struct carrying
 * `#[serde(rename_all = "camelCase")]` --- `search::Options`, `search::Match`
 * and `search::Carry` do, and their mirrors are camelCase for that reason and
 * that reason only. **Argument keys are the one place the convention is not
 * ours**: Tauri deserialises a command's parameters camelCase, so `startup_mark`
 * takes `atMs` for `at_ms`. It is the only multi-word parameter in the surface.
 *
 * Nothing enforces the mirror. There is no code generation at this seam, which
 * is precisely why the mirror is not allowed to exist more than once: a rename
 * on the Rust side compiles green on both sides of the boundary and surfaces as
 * an `undefined` flowing into layout arithmetic --- a page laid out at `NaN`
 * rather than an error anyone can read. TypeScript cannot see across an
 * `invoke`, so the best available property is that correcting the mirror is a
 * single edit rather than a search.
 *
 * It was a search. `DocumentInfo` was hand-declared in four places, and two of
 * those copies had already stopped being the same type --- they listed `id`,
 * `pages` and `page_count` and omitted the other three fields. That is the
 * benign direction of the drift (a subset still type-checks against the real
 * reply), and it is worth naming anyway, because it is what the divergence looks
 * like *before* it is a bug: four declarations that nobody was comparing.
 *
 * The same shape at the level above it is what {@link Commands} answers: a
 * command name and its argument keys were restated at every call site, so the
 * contract existed on the Rust side --- the registry, plus the `writers` and
 * `classified` gates --- and in no single place here. Those gates catch a name
 * that stopped existing; nothing caught a *shape* that stopped agreeing.
 *
 * Every type import below is `import type`, so `verbatimModuleSyntax` erases it.
 * The runtime graph therefore still points one way --- callers import
 * {@link call} from here, and nothing here imports a caller --- while the map
 * can name the domain types that already exist rather than re-declaring a
 * second, drifting copy of each.
 */

import { invoke } from "@tauri-apps/api/core";

import type { CommentBody } from "./commentformat";
import type { ToolState } from "./clitoolstate";
import type { ExplorerState } from "./explorerstate";
import type { Comments } from "./comments";
import type { Comparison, PageCodes } from "./comparison";
import type { CropGeometry } from "./crop";
import type { GraphicFound, GraphicRequest } from "./graphicexport";
import type { Fill } from "./redactfill";
import type { Applied, Copied, EditState, InPlaceRedaction, Merged, Split } from "./edits";
import type { HiddenText } from "./hiddentext";
import type { Offered } from "./ocrlanguage";
import type { Recognised } from "./recognise";
import type { QueuedOpening } from "./launchplace";
import type { Forward } from "./forward";
import type { Links } from "./links";
import type { MarkColor } from "./markcolors";
import type { PlatformWords, SectionSpec } from "./menubar";
import type { Outline } from "./outline";
import type { WebLinkSource } from "./weblinkdialog";
import type { FilePage, MarkKind, PlacedField, PageId, RegionPlan, StampName } from "./pages";
import type { Properties } from "./properties";
import type { ScrollBenchConfig } from "./scrollbench";
import type { Carry, PageMapping, PageMatches, SearchOptions } from "./search";
import type { Favourite, Place, Session, Sides } from "./session";
import type { Choices, Placement, SignOutcome, SignRecord } from "./signing";
import type { AppearanceOptions, SignaturePreview } from "./signappearance";
import type { PageText } from "./text";
import type { PreparedImport } from "./pendingimport";
import type { CheckRecord } from "./update";
import type { DocHandle } from "./views";

/**
 * Page geometry in PDF points.
 *
 * Sent up front so the scroller can size the document without rendering
 * anything --- see `render.rs`, where the same struct says the same thing.
 */
export interface PageSize {
  width_pt: number;
  height_pt: number;
}

/** How a page with a sheet to itself is drawn. `print_layout::Scale`. */
export type PrintScale =
  | { kind: "shrink" }
  | { kind: "fit" }
  | { kind: "actual" }
  | { kind: "percent"; percent: number }
  | { kind: "poster"; percent: number };

/** Both sides of the paper, and the edge it turns on. `print_layout::TwoSided`. */
export type TwoSided = "off" | "long" | "short";

/** What the print preview's controls say. `print_layout::Settings`. */
export interface PrintSettings {
  printer: string | null;
  paper: number | null;
  landscape: boolean | null;
  copies: number;
  twoSided: TwoSided | null;
  colour: boolean | null;
  perSheet: number;
  scale: PrintScale;
  /** Whether a page turns a quarter to fit the way its space runs. */
  rotate: boolean;
  /** Whether the comments, highlights, stamps and drawings print. */
  marks: boolean;
  /** The job's pages, zero based and in order; every page when `null`. */
  pages: number[] | null;
}

/**
 * A page placed on a sheet, in points from the printable area's corner.
 * `turned` is a quarter turn anticlockwise; `width` and `height` are then of
 * the turned page as it lands.
 */
export interface PrintPlacement {
  page: number;
  x: number;
  y: number;
  width: number;
  height: number;
  turned: boolean;
}

/** The paper, in points. `print_layout::Paper`. */
export interface PrintPaper {
  width: number;
  height: number;
  left: number;
  top: number;
  printableWidth: number;
  printableHeight: number;
}

/** A printer as set up for this print. `print_layout::Device`. */
export interface PrintDevice {
  printer: string;
  papers: { id: number; name: string }[];
  paper: number;
  landscape: boolean;
  copies: number;
  mostCopies: number;
  twoSided: TwoSided | null;
  colour: boolean | null;
}

/** `commands::print::Setup`. */
export interface PrintSetup {
  printers: string[];
  device: PrintDevice;
  paper: PrintPaper;
  sheets: PrintPlacement[][];
}

/**
 * Why `open_document` refused, when it did.
 *
 * The one refusal a reader can answer carries a flag rather than a recognisable
 * sentence, so `App.svelte` decides to prompt on `locked` and never on the
 * wording. `progressive::Refusal` is the same shape on the Rust side, which is
 * where both fields are written.
 */
export interface OpenRefusal {
  /** What to show. Chosen in `progressive.rs`; never from the document. */
  reason: string;
  /**
   * The document is encrypted and the password it was given --- which may have
   * been none --- did not open it.
   *
   * It says nothing about *whether* one was tried: PDFium reports the same error
   * either way, so only `reason` distinguishes a first ask from a retry.
   */
  locked: boolean;
}

/**
 * Whether a thrown value is an `OpenRefusal` rather than an ordinary error.
 *
 * Tauri serialises a command's `Err` and rejects with it, so what arrives is a
 * plain object and not an `Error` --- `instanceof` cannot be the test, and
 * `String(e)` on one reads `[object Object]`.
 */
export function isOpenRefusal(value: unknown): value is OpenRefusal {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as OpenRefusal).reason === "string" &&
    typeof (value as OpenRefusal).locked === "boolean"
  );
}

/** Result of `open_document`. */
export interface DocumentInfo {
  id: number;
  /** Geometry of every page, or only of page 1 when the open was lazy. */
  pages: PageSize[];
  /** Pages in the document, which is known even when their sizes are not. */
  page_count: number;
  /** Whether `pages` is the whole table or only its first entry. */
  lazy_geometry: boolean;
  /** Time spent opening, i.e. parse and cross-reference repair. */
  open_ms: number;
  /** Milliseconds since process start when the open completed. */
  at_ms: number;
}

/**
 * A mark as it is asked for, before the model has given it an identity.
 *
 * Mirrors `edits::NewMark`, which is the only argument shape in the surface
 * complex enough to have a name of its own. The three defaulted fields there ---
 * `strokes`, `stamp` and `reply_to` --- are required here: a caller on this side
 * always knows which kind it is sending, and the biconditionals the model
 * enforces between `kind`, `stamp` and `reply_to` are refusals rather than
 * omissions.
 */
export interface NewMark {
  kind: MarkKind;
  /** The page, by the identity a state reply gave it --- never a slot. */
  page: PageId;
  /** Four per rectangle, left/top/right/bottom in display space. Empty for ink. */
  quads: number[];
  /** One entry per stroke, each `x y x y ...` in display space. */
  strokes: number[][];
  /** Set for `stamp` and null for every other kind; the model refuses the rest. */
  stamp: StampName | null;
  image?: import("./signature").SignatureImage;
  field?: PlacedField;
  /** The comment this one answers, as `[number, generation]`. */
  reply_to: readonly [number, number] | null;
  color: MarkColor;
  /** The nib, in points. Read by the ink arm and sent by all of them. */
  width: number;
  author: string;
  note: CommentBody;
}

/** Four numbers, in whichever space the command taking them names. */
type Rect = readonly [number, number, number, number];

/**
 * A command taking no arguments.
 *
 * `Record<never, never>` rather than `{}`, because `keyof` it is `never` --- and
 * that is what {@link Args} branches on to decide whether {@link call} takes a
 * second parameter at all.
 */
type NoArgs = Record<never, never>;

/**
 * Every command the backend registers, with what it takes and what it answers.
 *
 * **In `generate_handler!`'s own order**, so the two lists can be read side by
 * side and diffed line for line --- which is the property a gate over this map
 * would assert, and the reason the keys are plain identifiers rather than
 * anything computed.
 *
 * `reply` is the `Ok` side of the command's `Result`; a rejection carries the
 * `Err` side and is not typed here, because `invoke` rejects with `unknown` and
 * the two refusals a caller acts on ({@link OpenRefusal}, `SaveFailure`) are
 * recognised by shape at the site that acts on them.
 *
 * A Rust `Option` parameter is written two ways, deliberately. Optional (`?:`)
 * where the frontend really does omit the key --- `open_document`'s password on
 * the startup path, `print_document`'s document when a check prints a file it
 * has not opened. Required-and-nullable everywhere else, because `null` means
 * something there ("put the file's own box back", "insert at the front") and a
 * caller should have to say it rather than reach the same behaviour by
 * forgetting a key.
 */
export interface Commands {
  open_document: {
    args: { path: string; password?: string | undefined };
    reply: DocumentInfo;
  };
  /** The file's length-and-time stamp at open and now. See `diskwatch.ts`. */
  document_stamp: {
    args: { doc: DocHandle; path: string };
    reply: [string | null, string | null];
  };
  /** Whether the file's bytes differ from what was opened; `null` for cannot tell. */
  document_differs: { args: { doc: DocHandle; path: string }; reply: boolean | null };
  redaction_output_matches: { args: { doc: DocHandle; digest: number[] }; reply: boolean };
  page_rotate: {
    args: { doc: DocHandle; page: PageId; turns: number };
    reply: EditState;
  };
  page_crop: {
    args: { doc: DocHandle; page: PageId; to: Rect | null };
    reply: EditState;
  };
  page_content_box: {
    args: { doc: DocHandle; page: number; crop?: readonly [number, number, number, number] | null };
    reply: [number, number, number, number] | null;
  };
  page_geometry: {
    args: { doc: DocHandle; page: FilePage; crop: Rect | null };
    reply: CropGeometry;
  };
  page_units: { args: { doc: DocHandle; pages: FilePage[] }; reply: number[] };
  page_crop_box: {
    args: { doc: DocHandle; page: number; rect: Rect };
    reply: [number, number, number, number];
  };
  page_delete: { args: { doc: DocHandle; page: PageId }; reply: EditState };
  page_move: {
    args: { doc: DocHandle; page: PageId; after: PageId | null };
    reply: EditState;
  };
  page_reverse: { args: { doc: DocHandle }; reply: EditState };
  page_insert: {
    args: {
      doc: DocHandle;
      after: PageId | null;
      size: readonly [number, number];
    };
    reply: EditState;
  };
  page_import_prepare: {
    args: { doc: DocHandle; path: string };
    reply: PreparedImport;
  };
  page_import: {
    args: { doc: DocHandle; pending: number; after: PageId | null; pages: number[] };
    reply: EditState;
  };
  page_import_cancel: { args: { doc: DocHandle; pending: number }; reply: boolean };
  annot_mark: {
    args: { doc: DocHandle; mark: NewMark; sweep?: number; unit?: number };
    reply: EditState;
  };
  annot_paste: { args: Uint8Array; reply: EditState };
  annot_cut: { args: { doc: DocHandle; marks: number[]; sweep: number }; reply: EditState };
  annot_remove: {
    args: { doc: DocHandle; mark: number; sweep: number };
    reply: EditState;
  };
  redact_mark: {
    args: { doc: DocHandle; page: PageId; area: Rect };
    reply: EditState;
  };
  redact_marks: {
    args: { doc: DocHandle; regions: readonly (readonly [PageId, Rect])[] };
    reply: EditState;
  };
  redact_remove: {
    args: { doc: DocHandle; redaction: number };
    reply: EditState;
  };
  redaction_plans: {
    args: { doc: DocHandle; page: FilePage; regions: readonly Rect[] };
    reply: RegionPlan[];
  };
  redact_copy: {
    args: { doc: DocHandle; source: string; path: string; fill: Fill };
    reply: Applied;
  };
  redact_raster_copy: {
    args: { doc: DocHandle; source: string; path: string; fill: Fill };
    reply: Applied;
  };
  redact_document: {
    args: { doc: DocHandle; source: string; fill: Fill };
    reply: InPlaceRedaction;
  };
  ocr_copy: {
    args: { doc: DocHandle; source: string; path: string; run: number; language: string | null };
    reply: Recognised;
  };
  recognise_page: {
    args: { doc: DocHandle; page: number; language: string | null };
    reply: PageText;
  };
  search_text: {
    args: {
      page: number;
      codes: number[];
      query: string;
      options: SearchOptions & { bounds?: [number, number] };
      carry?: Carry | undefined;
    };
    reply: PageMatches;
  };
  ocr_cancel: { args: { run: number }; reply: void };
  ocr_languages: { args: NoArgs; reply: Offered };
  hidden_text: { args: { doc: DocHandle; run: number }; reply: HiddenText };
  hidden_text_cancel: { args: { run: number }; reply: void };
  annot_erase: {
    args: { doc: DocHandle; mark: number; remove: number[]; sweep: number };
    reply: EditState;
  };
  annot_note: {
    args: { doc: DocHandle; mark: number; note: CommentBody };
    reply: EditState;
  };
  /**
   * The lines a text box would draw `note` in, for words still being typed.
   *
   * `left` and `right` are the box's edges as the last state carried them. No
   * document and nothing stored: {@link annot_note} is still what the journal
   * hears, when the box closes. See `markdraft.ts`.
   */
  annot_draft_lines: {
    args: { note: string; left: number; right: number };
    reply: string[];
  };
  annot_rewrite: {
    args: {
      doc: DocHandle;
      object: readonly [number, number];
      page: PageId;
      body: CommentBody;
    };
    reply: EditState;
  };
  annot_discard: {
    args: { doc: DocHandle; object: readonly [number, number]; page: PageId };
    reply: EditState;
  };
  annot_recolor: {
    args: { doc: DocHandle; mark: number; color: MarkColor };
    reply: EditState;
  };
  annot_move: {
    args: { doc: DocHandle; mark: number; dx: number; dy: number };
    reply: EditState;
  };
  annot_resize: {
    args: { doc: DocHandle; mark: number; rect: [number, number, number, number] };
    reply: EditState;
  };
  annot_arrange: {
    args: {
      doc: DocHandle;
      moves: { mark: number; rect: [number, number, number, number] }[];
      sweep: number;
    };
    reply: EditState;
  };
  form_field_edit: {
    args: { doc: DocHandle; targets: import("./savedfields").FieldTarget[]; sweep: number };
    reply: EditState;
  };
  annot_field_props: {
    args: { doc: DocHandle; mark: number; props: import("./savedfields").FieldProps; unit: number };
    reply: EditState;
  };
  form_tab_order: { args: { doc: DocHandle }; reply: EditState };
  annot_resize_signature: {
    args: { doc: DocHandle; mark: number; width: number };
    reply: EditState;
  };
  /** The body `picture.ts`'s `pictureBody` builds: a header and the pixels, as bytes. */
  annot_picture: { args: Uint8Array; reply: EditState };
  /** A picture's pixels as bytes, four a pixel; the size is in its `MarkView`. */
  annot_picture_pixels: { args: { doc: DocHandle; mark: number }; reply: ArrayBuffer };
  /** A picture file decoded in a worker: `readPicture`'s layout. */
  picture_open: { args: { path: string }; reply: ArrayBuffer };
  /** A pasted picture file's bytes, decoded in a worker: `readPicture`'s layout. */
  picture_decode: { args: Uint8Array; reply: ArrayBuffer };
  /** A region rendered by a worker and written as a PNG: `tile` is a tile's path and query (`regionSpec`). */
  region_save: { args: { tile: string; path: string }; reply: void };
  /** A region rendered by a worker and put on the clipboard as a PNG; macOS only. */
  region_copy: { args: { tile: string }; reply: void };
  /** What the region holds: pictures and drawings wholly inside it (`graphic.rs`). Exports nothing. */
  graphic_find: { args: { doc: number; request: GraphicRequest }; reply: GraphicFound };
  /** The region's graphic written at `path` in `request.format`; the reply says what was written. */
  graphic_save: {
    args: { doc: number; request: GraphicRequest; path: string };
    reply: GraphicFound;
  };
  /** The region's graphic as PNG bytes, for the web view's clipboard on Windows. */
  graphic_png: { args: { doc: number; request: GraphicRequest }; reply: ArrayBuffer };
  /** The region's graphic put on the clipboard as a PNG; macOS and Linux. */
  graphic_copy: { args: { doc: number; request: GraphicRequest }; reply: GraphicFound };
  /**
   * One page drawn by a worker as a metafile with its words as text, put on the clipboard; Windows only.
   * The reply is how many texts a clip or a cover hid, which the copy left out (`pagecopy.rs`).
   */
  page_copy_powerpoint: {
    args: {
      doc: DocHandle;
      page: number;
      crop: [number, number, number, number] | null;
      turns: number;
    };
    reply: number;
  };
  /** An embedded file decoded in a worker and saved; the reply is its size in bytes. */
  attachment_save: {
    args: { doc: DocHandle; source: string; index: number; path: string };
    reply: number;
  };
  signature_store: {
    args: {
      action:
        | { kind: "load" }
        | { kind: "save"; image: import("./signature").SignatureImage }
        | { kind: "forget" };
    };
    reply: import("./signature").SignatureImage | null;
  };
  edit_undo: { args: { doc: DocHandle }; reply: EditState };
  edit_redo: { args: { doc: DocHandle }; reply: EditState };
  edit_state: { args: { doc: DocHandle }; reply: EditState };
  save_document: { args: { doc: DocHandle; source: string }; reply: void };
  save_copy: {
    args: { doc: DocHandle; source: string; path: string };
    reply: Copied;
  };
  validate_new_password: { args: { password: string }; reply: void };
  protect_copy: {
    args: { doc: DocHandle; source: string; path: string; password: string | null };
    reply: Copied;
  };
  add_text_copy: {
    args: { doc: DocHandle; source: string; path: string; added: import("./addtext").AddedText[] };
    reply: Copied;
  };
  compress_estimate: {
    args: { doc: DocHandle; source: string; pictures: import("./compress").Pictures | null };
    reply: import("./compress").Shrinkage;
  };
  compress_copy: {
    args: {
      doc: DocHandle;
      source: string;
      path: string;
      pictures: import("./compress").Pictures | null;
    };
    reply: import("./compress").CompressionSize;
  };
  extract_pages: {
    args: { doc: DocHandle; source: string; path: string; slots: number[] };
    reply: Copied;
  };
  split_document: {
    args: { doc: DocHandle; source: string; path: string; groups: number[][] };
    reply: Split;
  };
  merge_documents: {
    args: { doc: DocHandle; source: string; path: string; others: string[] };
    reply: Merged;
  };
  images_to_pdf: {
    args: { images: string[]; path: string };
    reply: import("./pictures").Made;
  };
  /** The reader's certificates with a key, sorted into offered and not. */
  set_signing_language: { args: { locale: import("./i18n").UiLocale }; reply: void };
  sign_identities: { args: NoArgs; reply: Choices };
  sign_add_certificate_file: { args: { path: string }; reply: string | null };
  /**
   * Draws a visible signature's appearance for a `size` (points) rectangle, by
   * the worker's signing code, before anything is signed. See `signappearance.ts`.
   */
  sign_preview: {
    args: {
      doc: DocHandle;
      identity: string;
      size: [number, number];
      image: import("./signature").SignatureImage | null;
      options: AppearanceOptions;
    };
    reply: SignaturePreview;
  };
  /**
   * Signs the open document with the certificate `identity` names and writes
   * the result to `path`, a new file. See `signing.ts`.
   */
  sign_document: {
    /**
     * `placement` is `null` for an invisible signature; `timestamp` the
     * authority to ask, or `null` to ask nobody.
     */
    args: {
      doc: DocHandle;
      source: string;
      identity: string;
      path: string;
      replace: boolean;
      placement: Placement | null;
      timestamp: string | null;
      /** Long-term validation data as well; refused without `timestamp`. */
      longTerm: boolean;
      /**
       * The empty signature field to sign, by its full name, or `null` for a
       * field of the signature's own. With one, `placement` is drawn in the
       * field's rectangle.
       */
      field: string | null;
      /** Whether the signature locks the document against any later change. */
      lock: boolean;
    };
    reply: SignOutcome;
  };
  /**
   * Writes the signature held after a timestamp or long-term data did not
   * come: stamped by `timestamp`, or without one for `null`, and with its
   * long-term data gathered again for `longTerm`. The OS is not asked again.
   */
  sign_resume: {
    args: { pending: number; timestamp: string | null; longTerm: boolean };
    reply: SignOutcome;
  };
  /** Drops the held signature; nothing is written. */
  sign_discard: { args: { pending: number }; reply: void };
  /** How often the OS was asked for a key, and what is held. The checks build's alone. */
  sign_record: { args: NoArgs; reply: SignRecord };
  /**
   * Adds long-term validation data for the open document's signatures, and
   * an archive timestamp from `timestamp` over the whole, and writes the
   * result to `path`, a new file. The reply is the sentence to show. See
   * `validationdata.ts`.
   */
  add_validation_data: {
    args: { doc: DocHandle; source: string; path: string; timestamp: string; replace: boolean };
    reply: string;
  };
  keyboard_positions: { args: NoArgs; reply: Record<string, string> };
  /** AppKit's `paste:` sent to the web view; false where the platform has none. */
  paste: { args: NoArgs; reply: boolean };
  /** The reply is the event name the menu emits on, or null when none was built. */
  set_menu: {
    args: { sections: SectionSpec[]; platform?: PlatformWords };
    reply: string | null;
  };
  set_menu_enabled: {
    args: { state: Record<string, boolean> };
    reply: void;
  };
  close_document: { args: { doc: DocHandle }; reply: void };
  reveal_file: { args: { path: string }; reply: void };
  matching_open_path: {
    args: { path: string; candidates: string[]; forOutput?: boolean };
    reply: string | null;
  };
  folder_pdfs: { args: { path: string }; reply: string[] };
  /** The reply counts the documents released. */
  release_documents: { args: NoArgs; reply: number };
  page_text: {
    args: { doc: DocHandle; page: FilePage; crop: Rect | null };
    reply: PageText;
  };
  search_page: {
    args: {
      doc: DocHandle;
      page: FilePage;
      /**
       * The whole run to answer, in walk order, `page` being its first entry.
       *
       * Omitted is the single-page request this command has always been, and
       * the reply is then byte-identical to what it was. With a run, the pages
       * after the first arrive in {@link PageMatches.more} --- and there may be
       * **fewer of them than were asked for**, because a reply is bounded: read
       * how many came back rather than assuming the run was completed. See
       * `render::run_search_range`.
       */
      pages?: FilePage[] | undefined;
      query: string;
      options: SearchOptions & { bounds?: [number, number] };
      carry?: Carry | undefined;
    };
    reply: PageMatches;
  };
  /** Pure: the words of two documents the caller read, compared. See `compare.rs`. */
  compare_texts: {
    args: { left: PageCodes[]; right: PageCodes[] };
    reply: Comparison;
  };
  document_outline: { args: { doc: DocHandle }; reply: Outline };
  document_text_runs: {
    args: { doc: DocHandle; page: number; change?: import("./textedit").TextChange };
    reply: import("./textedit").TextRuns;
  };
  text_replace: {
    args: { doc: DocHandle; page: number; change: import("./textedit").TextChange };
    reply: EditState;
  };
  /** Replaces what the search found; `sweep` names it as one undo step. See `findreplace.rs`. */
  text_replace_found: {
    args: {
      doc: DocHandle;
      query: string;
      options: SearchOptions;
      replacement: string;
      found: import("./findreplace").FoundOn[];
      sweep: number;
    };
    reply: import("./findreplace").Replaced;
  };
  document_form: { args: { doc: DocHandle }; reply: import("./forms").Form };
  form_fill: {
    args: { doc: DocHandle; object: [number, number]; value: import("./forms").FormValue };
    reply: EditState;
  };
  document_comments: { args: { doc: DocHandle }; reply: Comments };
  document_links: { args: { doc: DocHandle }; reply: Links };
  /**
   * Opens a web link the reader confirmed.
   *
   * **There is no `url` argument and there cannot be one.** `token` indexes a
   * list the app process keeps and this side never receives, so the widest
   * thing this can ask for is an address the document already contained ---
   * see `webopen.rs`. `source` says which scan numbered the token, because the
   * two number independently.
   */
  open_web_link: {
    args: { doc: DocHandle; source: WebLinkSource; token: number };
    reply: void;
  };
  document_properties: { args: { doc: DocHandle }; reply: Properties };
  fetch_signature_roots: { args: { doc: DocHandle; source: string }; reply: Properties };
  document_mapping: { args: { doc: DocHandle }; reply: PageMapping[] };
  /** The reply is the name of the event a double-click delivers a path on. */
  launch_open_event: { args: NoArgs; reply: string };
  app_version: { args: NoArgs; reply: string };
  /**
   * How an update check ended, for the diagnostics log (`commands/app.rs`).
   * A closed set of outcomes; Rust bounds the two strings it carries.
   */
  note_update_check: { args: { check: CheckRecord; ms: number; launch: boolean }; reply: void };
  /**
   * Links `/usr/local/bin/tpdf` to the bundled command-line tool, or removes
   * that link (`clitool.rs`). No path: the webview can ask for this one change.
   * The reply is the sentence to show; a refusal is the error.
   */
  command_line_tool: { args: { install: boolean }; reply: string };
  /**
   * What `command_line_tool` would find, read and not changed: no argument, and
   * `null` where there is nothing to read (`clitoolstate.ts` has what it greys).
   */
  command_line_tool_state: { args: NoArgs; reply: ToolState | null };
  /**
   * Makes tpdf the default application for PDFs (`defaultapp.rs`); on Windows,
   * opens Settings where the reader chooses. The reply is the sentence to show.
   */
  default_pdf_app: { args: NoArgs; reply: string };
  /** Who answers Explorer for PDF thumbnails and previews; `null` off Windows. */
  explorer_state: { args: NoArgs; reply: ExplorerState | null };
  /**
   * Turns tpdf's Explorer handlers on or off (`explorer.rs`); `replace` is the
   * reader's answer to replacing another program's. The reply is the sentence.
   */
  explorer_set: { args: { on: boolean; replace: boolean }; reply: string };
  pending_launch_paths: { args: NoArgs; reply: QueuedOpening[] };
  acknowledge_launch_path: { args: { request: number }; reply: void };
  synctex_forward: { args: { pdf: string; source: string; line: number }; reply: Forward };
  session_load: { args: NoArgs; reply: Session };
  session_remember: { args: { place: Place }; reply: void };
  session_set_invert_pages: { args: { invert: boolean }; reply: void };
  session_set_favourites: { args: { favourites: Favourite[] }; reply: void };
  session_set_ocr_language: { args: { language: string | null }; reply: void };
  session_set_tabs: {
    args: { paths: string[]; active: string | null; sides: Sides | null };
    reply: void;
  };
  session_set_restore_tabs: { args: { restore: boolean }; reply: void };
  /** Takes one document off the remembered list. The path is never opened. */
  session_forget: { args: { path: string }; reply: void };
  /** Empties the remembered list, leaving the preferences and the open tabs. */
  session_clear_places: { args: NoArgs; reply: void };
  print_document: {
    args: {
      path: string;
      doc?: DocHandle | null;
      pages: number[] | null;
      turns: number;
    };
    reply: void;
  };
  /**
   * Builds the job `print_document` would print and holds it for the preview
   * (`commands::print::Previews`). The reply is camelCase: `PrintPreview` carries
   * `rename_all`.
   */
  print_prepare: {
    args: {
      path: string;
      doc?: DocHandle | null;
      pages: number[] | null;
      turns: number;
    };
    reply: { job: number; pages: PageSize[] };
  };
  /** One sheet of the held job as a PNG `data:` URL. */
  print_preview_page: {
    args: { job: number; index: number; width: number; marks?: boolean };
    reply: string;
  };
  /**
   * Prints the held job. With `settings` (Windows) on the printer the preview
   * chose, laid out as it showed; without, through the platform's dialog.
   */
  print_confirm: { args: { job: number; settings?: PrintSettings | null }; reply: void };
  print_discard: { args: { job: number }; reply: void };
  /** Windows: sets the preview's printer up and lays the job out on its paper. */
  print_printers: { args: Record<string, never>; reply: string[] };
  print_setup: { args: { job: number; settings: PrintSettings }; reply: PrintSetup };
  /** Windows: the driver's own settings dialog, then as `print_setup`. */
  print_printer_settings: { args: { job: number; settings: PrintSettings }; reply: PrintSetup };
  /** Windows: stops the print being drawn. Does nothing elsewhere. */
  print_cancel: { args: NoArgs; reply: void };
  process_elapsed_ms: { args: NoArgs; reply: number };
  autobench_path: { args: NoArgs; reply: string | null };
  viewercheck_path: { args: NoArgs; reply: string | null };
  viewercheck_scratch: { args: NoArgs; reply: string | null };
  reading_manifest: { args: NoArgs; reply: string | null };
  corpus_manifest: { args: NoArgs; reply: string | null };
  geometry_manifest: { args: NoArgs; reply: string | null };
  sessioncheck_mode: { args: NoArgs; reply: string | null };
  opencheck_mode: { args: NoArgs; reply: string | null };
  markcheck_mode: { args: NoArgs; reply: string | null };
  startup_path: { args: NoArgs; reply: string | null };
  scrollbench_config: { args: NoArgs; reply: ScrollBenchConfig | null };
  /** `atMs`, not `at_ms`: Tauri deserialises parameters camelCase. */
  startup_mark: { args: { name: string; atMs: number }; reply: void };
  startup_timeline: { args: NoArgs; reply: [string, number][] };
  startup_pre_main_ms: { args: NoArgs; reply: number | null };
  spike_print: { args: { text: string }; reply: void };
  spike_exit: { args: { code: number }; reply: void };
}

/**
 * The second parameter of {@link call}, or nothing at all.
 *
 * A tuple rather than an optional parameter so that the argument-less commands
 * are called as `call("app_version")` and every other one *must* pass its
 * arguments: an optional parameter would make `call("page_delete")` legal, which
 * is the omission this map exists to make impossible.
 */
type Args<K extends keyof Commands> = [keyof Commands[K]["args"]] extends [never]
  ? []
  : [args: Commands[K]["args"]];

/**
 * Invokes a backend command by name, with its arguments and its reply typed.
 *
 * The one cast in this file, and it is Tauri's shape rather than ours:
 * `InvokeArgs` is `Record<string, unknown>`, and an object type is assignable to
 * that only once the checker can see its keys --- which it cannot for a generic
 * `K`. The value being cast is the caller's own literal, already checked against
 * `Commands[K]["args"]` at the call site, so the cast widens a checked type
 * rather than standing in for a missing check.
 */
export function call<K extends keyof Commands>(
  command: K,
  ...rest: Args<K>
): Promise<Commands[K]["reply"]> {
  const [args] = rest as [Commands[K]["args"]?];
  return invoke<Commands[K]["reply"]>(command, args);
}

/** Physical points per native unit on the addressed file page. */
export async function physicalPageUnit(doc: DocHandle, page: FilePage): Promise<number> {
  return (await physicalPageUnits(doc, [page]))[0]!;
}

export async function physicalPageUnits(doc: DocHandle, pages: FilePage[]): Promise<number[]> {
  const units = await call("page_units", { doc, pages });
  if (units.length !== pages.length || units.some((unit) => !Number.isFinite(unit) || unit <= 0)) {
    throw new Error("the page has an invalid user unit");
  }
  return units;
}
