/**
 * The native menu bar, built from the command registry.
 *
 * ## Why this exists
 *
 * Every command tpdf has was reachable through the palette and through a
 * keyboard chord, and through nothing else. On macOS that left the menu bar
 * holding Tauri's default --- About, Hide, Quit, the web view's Cut/Copy/Paste,
 * Window --- with **no tpdf command in it at all**, so a reader who did not
 * already know ⌘\ or ⌘K had no route to the page strip, and therefore none to
 * deleting or reordering a page. `AGENTS.md` lists discoverability second among
 * three non-negotiables; a Mac reader looks in the menu bar first, and found
 * nothing there.
 *
 * ## One list, three renderings
 *
 * The menu is *generated from* {@link CommandRegistry}: a title comes from the
 * command, an accelerator from `keys.ts`, and enablement from the command's own
 * `enabled` guard. Nothing here restates what a command is or does. That is the
 * same argument `keys.ts` was extracted for --- the palette's shortcut labels
 * were hand-written beside their handlers, and ⌘O was advertised while reaching
 * no handler at all --- applied to a third reader of the same table.
 *
 * What this file *does* own is the **layout**: which command sits in which menu,
 * in what order, with separators. That is genuinely new information and has
 * nowhere else to live. {@link NOT_IN_MENU} is the other half of it, and the two
 * together are checked for completeness in `menubar.test.ts`: a command must be
 * in the layout exactly once or excluded with a reason, so adding a command and
 * forgetting the menu is a red test rather than an omission nobody sees.
 *
 * ## The menu bar takes a key before the web view does
 *
 * This is the constraint that shaped everything else. An accelerator registered
 * on a menu item is claimed by AppKit before the key reaches the page, so a menu
 * item is not a passive label --- it *moves* a shortcut out of whatever has
 * focus. Two families are therefore listed with **no** accelerator:
 *
 *  - **Bindings with no ⌘**, refused in `keys.ts`'s {@link accelerator} itself.
 *    `nav.nextPage` is bare `n`; giving that to the menu would take the letter
 *    out of the find field and out of every text input the application grows.
 *  - **Chords a text field claims anyway**, listed in {@link NO_ACCELERATOR}
 *    below. ⌘Z is the case that proves the rule: `handleWindowKey` carries an
 *    explicit `inTextField` guard on undo *because* stealing it would mean a
 *    reader correcting a typo in the find field silently undid a page rotation.
 *    A menu accelerator cannot see focus, so it would undo exactly that guard.
 *
 * Both keep working as they do today, through handlers that can see what has
 * focus. They appear in the menu for discovery, without a shortcut beside them.
 *
 * ## macOS only
 *
 * On macOS the menu bar lives outside the window and costs the reader no space,
 * which is why its emptiness was a defect. Both platforms also expose common
 * actions in the compact document toolbar. The palette supplies the complete
 * command list, including less frequent actions omitted from that toolbar.
 */

import type { Command, CommandRegistry } from "./commands";
import { accelerator, BINDINGS, type BoundCommand } from "./keys";
import { PALETTE } from "./markcolors";
import { NIBS } from "./marknibs";
import { PAGE_SIZE_NAMES } from "./pagesizes";
import { catalog, UI_LOCALE, type UiLocale } from "./i18n";

/** What each menu in the bar is called. The application menu takes the platform's name. */
const TEXT = catalog({
  "en-US": {
    file: "File",
    otherSide: "Move tab to other side",
    toggleScroll: "Toggle synchronized scrolling",
    edit: "Edit",
    arrange: "Arrange",
    form: "Form",
    page: "Page",
    view: "View",
    go: "Go",
    find: "Find",
  },
  "de-DE": {
    file: "Datei",
    otherSide: "Tab auf die andere Seite verschieben",
    toggleScroll: "Synchrones Scrollen umschalten",
    edit: "Bearbeiten",
    arrange: "Anordnen",
    form: "Formular",
    page: "Seite",
    view: "Ansicht",
    go: "Gehe zu",
    find: "Suchen",
  },
  "tr-TR": {
    file: "Dosya",
    otherSide: "Sekmeyi öbür tarafa taşı",
    toggleScroll: "Eşzamanlı kaydırmayı aç/kapat",
    edit: "Düzen",
    arrange: "Yerleşim",
    form: "Form",
    page: "Sayfa",
    view: "Görüntü",
    go: "Git",
    find: "Bul",
  },
});

/**
 * The words for the items macOS supplies itself and for the Window menu, which
 * `menu.rs` builds. The platform's items are worded in English unless given
 * words, and only the Turkish window gives them.
 */
export interface PlatformWords {
  window: string;
  services: string;
  hide: string;
  hideOthers: string;
  showAll: string;
  quit: string;
  minimize: string;
  maximize: string;
  fullscreen: string;
}

/** {@link PlatformWords} for `locale`, or `null` where Rust's own words stand. */
export function platformWords(locale: UiLocale = UI_LOCALE): PlatformWords | null {
  if (locale !== "tr-TR") return null;
  return {
    window: "Pencere",
    services: "Servisler",
    hide: "tpdf uygulamasını gizle",
    hideOthers: "Diğerlerini gizle",
    showAll: "Tümünü göster",
    quit: "tpdf uygulamasından çık",
    minimize: "Küçült",
    maximize: "Büyüt",
    fullscreen: "Tam ekrana geç",
  };
}

/** A gap between groups of items. */
export const SEPARATOR = "---";

/** One entry in a menu: a command id, or a separator. */
type LayoutEntry = string;

/** One menu in the bar. */
export interface LayoutSection {
  /** What the menu is called. Ignored for the application menu. */
  title: string;
  items: LayoutEntry[];
  /**
   * Whether this is the application menu --- the leftmost one, named after the
   * application by the platform rather than by us.
   *
   * Its items lead, and Services, Hide and Quit follow them --- all three
   * predefined, added by the Rust side, and the platform's own. There is no
   * predefined About above them: `app.about` is ours and answers the same
   * question, and until 2026-08-21 both were in this menu under one name. See
   * `docs/TRAPS.md`, "A label the platform writes is compared against a label we
   * write by nothing".
   */
  app?: boolean;
}

/**
 * Every menu, in bar order.
 *
 * Find is a menu of its own rather than a submenu of Edit, which is the other
 * convention. It has seven commands and this is a reader before it is an
 * editor: burying the feature people open the application for, one level down,
 * inside a menu named after something else, is the discoverability failure this
 * whole file is fixing, in miniature.
 */
export const MENU_LAYOUT: LayoutSection[] = [
  {
    title: "tpdf",
    app: true,
    // "About tpdf" leads, which is where a reader looks for it on both
    // platforms and is also the order the question comes in: which version is
    // this, and is there a newer one. The first answers without the network.
    items: [
      "app.about",
      "app.checkForUpdates",
      "app.installUpdate",
      // Beside the install rather than anywhere else, because the two are one
      // sequence: whichever of them is live, it is the next thing to press.
      "app.restartForUpdate",
      SEPARATOR,
      "app.disableAutomaticUpdates",
      "app.enableAutomaticUpdates",
      SEPARATOR,
      // Where a Mac reader looks for it: VS Code and others put their
      // equivalent in the application menu.
      "app.installCommandLineTool",
      "app.uninstallCommandLineTool",
      SEPARATOR,
      "app.makeDefaultPdfApp",
      "app.enableExplorerIntegration",
      "app.disableExplorerIntegration",
    ],
  },
  {
    title: TEXT().file,
    items: [
      "file.open",
      "file.fromPictures",
      "file.reload",
      "file.onDiskChange.ask",
      "file.onDiskChange.reload",
      "file.onDiskChange.ignore",
      "file.close",
      "file.closeAll",
      "file.closeOtherTabs",
      "file.closeTabsLeft",
      "file.closeTabsRight",
      "file.reopenClosedTab",
      "file.nextInFolder",
      "file.previousInFolder",
      "file.reopenLastTabs",
      "file.reopenTabsAtLaunch",
      "file.reopenLastDocumentAtLaunch",
      "app.language.system",
      "app.language.en-US",
      "app.language.en-GB",
      "app.language.de-DE",
      "app.language.de-DE-formal",
      "app.language.tr-TR",
      "file.clearRecents",
      SEPARATOR,
      "file.save",
      "file.saveCopy",
      // A copy too, and the one of them that destroys nothing.
      "file.recogniseText",
      "file.recognisePage",
      // Under the command it decides, and outside every document guard: the
      // choice is the reader's and is made with nothing open too.
      "file.recogniseTextLanguage",
      "file.compress",
      // A copy of part of a page rather than of the document.
      "file.saveRegionAsPicture",
      // What lies inside the drag on its own, as SVG, PNG or the stored JPEG.
      "file.saveGraphic",
      // A file the document carries, written out as it is.
      "file.saveAttachment",
      "file.protect",
      "file.unprotect",
      "file.addPageNumbers",
      "file.addWatermark",
      // Beside the copy, because it is one --- and after it rather than before,
      // because the reader reaching for this group most often wants the
      // ordinary one and a destructive item above it is a slip waiting to be
      // made.
      "file.redactRasterCopy",
      "file.redactCopy",
      // After the copy, and by the same argument one line up: of the two ways to
      // redact, the one that leaves the reader an original belongs above the one
      // that does not.
      "file.redactDocument",
      "file.extractPages",
      // Between extract and merge rather than after them: the three read as
      // one-out-of-one, several-out-of-one, one-out-of-several, and that is the
      // order they answer "where does this document's content go".
      "file.splitDocument",
      "file.mergeDocuments",
      SEPARATOR,
      // A group of its own: every item above writes the document's content
      // somewhere, and this one adds a signature to it --- the one write whose
      // result a reader will hand to somebody else as proof. The third keeps
      // the signatures a document already has checkable, and makes none.
      "file.signDocument",
      "file.signField",
      "file.addValidationData",
      SEPARATOR,
      "file.print",
      SEPARATOR,
      // Last, in a group of its own: everything above acts *on* the document
      // and this only reports about it, so it reads as a fourth action when it
      // sits flush against the print item.
      "file.properties",
      // The other item that only reports: it reads the saved file and lists
      // what its pages do not show.
      "file.findHiddenText",
      // And the third: it lists what changed in the words between this
      // document and another.
      "file.compareWith",
    ],
  },
  {
    title: TEXT().edit,
    items: [
      "edit.undo",
      "edit.redo",
      SEPARATOR,
      "edit.copy",
      "edit.copyRegionAsPicture",
      "edit.copyGraphic",
      SEPARATOR,
      // The three marks together, then the removal, then the selection items.
      // Grouped rather than listed in one run because "Remove mark" is the
      // opposite of the three above it and reads as a fourth kind when it sits
      // flush against them.
      "edit.highlightSelection",
      "edit.underlineSelection",
      // Directly under the plain underline, because the two mark the same words
      // with a line in the same place and a reader is choosing between them.
      "edit.squigglySelection",
      "edit.strikeoutSelection",
      // With the three marks rather than above them, because to the model it is
      // a fourth kind and removal applies to it identically. It sits last of
      // the four because it is the one that needs no selection --- the three
      // above are greyed on an untouched page and this one is not, so a reader
      // scanning a live item finds it at the end of a dimmed run.
      "edit.addComment",
      // After the comment, because the two are the pair a reader places
      // themselves rather than marks text with, and before the removal for the
      // reason stated above it.
      "edit.drawBox",
      // Immediately after the box, because the two are one choice: a reader who
      // wants to ring a figure rather than frame it is picking a shape, and two
      // shapes a menu separates read as two unrelated tools.
      "edit.drawEllipse",
      // The shapes of straight lines, with the two shapes for their reason.
      "edit.drawLine",
      "edit.drawArrow",
      "edit.drawPolygon",
      "edit.drawPolyline",
      "edit.addLink",
      "edit.addPicture",
      "edit.pastePicture",
      // After the two shapes, because it is the third thing a drag can place and
      // a reader choosing between them is choosing what appears.
      "edit.addTextBox",
      "edit.editText",
      "edit.doubleClickEdit",
      "edit.doubleClickSelect",
      "edit.addSignature",
      // The four stamps, immediately after the text box because a stamp is the
      // other thing a drag puts *words* on the page --- the difference being
      // whose words they are. Listed rather than folded behind one entry for the
      // reason the colours below are listed: four names a reader picks between
      // are four commands, and a menu offering "Stamp..." and then asking would
      // be slower than the palette they are already in.
      "edit.stamp.approved",
      "edit.stamp.confidential",
      "edit.stamp.draft",
      "edit.stamp.final",
      // After the two shapes: all three arm a tool rather than acting on the
      // document, so they read as a run and a reader who found one has found
      // the others. Third rather than first because the shapes are one choice
      // and splitting them to put freehand in the middle would hide that.
      "edit.draw",
      // The fourth of the armed tools, and last of them so that the three that
      // make a mark stay together above it.
      "edit.erase",
      "edit.removeMark",
      "edit.copyMark",
      "edit.cutMark",
      "edit.pasteMark",
      // After the reader's own marks, because its subject is somebody else's
      // annotation and grouping it with them would read as a fifth way to
      // change your own. Nothing arms it and nothing about it is destructive:
      // it turns a note into a box you can type in.
      "edit.editForeignMark",
      // Beside it, and after it: a reader scanning this menu meets "change what
      // it says" before "add to the thread", which is the order the two commands
      // were built in and the order the popup shows their buttons.
      "edit.replyToComment",
      // Last of the three, and last because it is the destructive one: a reader
      // scanning down meets "change what it says" and "add to the thread"
      // before "take it away", which is the order of increasing consequence
      // rather than the order they were built in.
      "edit.deleteComment",
      SEPARATOR,
      // A group of their own, and the whole palette rather than a selection of
      // it: a menu that offered four of the six colours the swatch row shows
      // would read as the other two being unavailable rather than as an edit
      // somebody made here. Listed from `PALETTE` for the reason `appcommands.ts`
      // builds the commands from it --- a colour added there is in the row, in
      // the palette and in this menu without three files having to agree.
      //
      // Below the marks rather than above, because a reader picking a colour has
      // usually just made one. The default leads, as it does everywhere else.
      ...PALETTE.map((entry) => `edit.color.${entry.id}`),
      SEPARATOR,
      // The nibs, listed from `NIBS` for the palette's reason above. A group of
      // their own rather than folded in with the colours: they are the same
      // *kind* of choice --- what the next mark is made with --- and a single
      // run of eleven items would read as one list a reader has to scan twice,
      // once for a colour word and once for a width word.
      ...NIBS.map((entry) => `edit.nib.${entry.id}`),
      SEPARATOR,
      "edit.selectAll",
      "edit.clearSelection",
    ],
  },
  {
    // The placed rectangles a reader has picked, against each other. A menu
    // of its own: thirteen items that all act on one selection are a group a
    // reader looks for by name, and at the foot of Edit they would double it.
    title: TEXT().arrange,
    items: [
      "edit.duplicate",
      "edit.alignLeft",
      "edit.alignCenter",
      "edit.alignRight",
      SEPARATOR,
      "edit.alignTop",
      "edit.alignMiddle",
      "edit.alignBottom",
      SEPARATOR,
      "edit.distributeAcross",
      "edit.distributeDown",
      SEPARATOR,
      "edit.sameWidth",
      "edit.sameHeight",
      "edit.sameSize",
      SEPARATOR,
      "edit.centerOnPage",
      "edit.middleOnPage",
    ],
  },
  {
    // Everything about a form in one place. These thirteen sat in Edit, the
    // first under Redo and the rest in the middle of a run of sixty, and a
    // reader who had just placed a field looked along the bar for a menu
    // called Form and found none. After Arrange, because lining fields up is
    // what follows placing them. Signing in a signature field stays in File,
    // beside the other signature.
    title: TEXT().form,
    items: [
      "edit.fillForm",
      SEPARATOR,
      // The six kinds a drag places, in the order a paper form uses them.
      "edit.addTextField",
      "edit.addMultilineField",
      "edit.addCheckbox",
      "edit.addDropdown",
      "edit.addRadio",
      "edit.addSignatureField",
      SEPARATOR,
      // What the next field looks like: a setting, and only one of the two is
      // offered at a time.
      "edit.fieldBorderOn",
      "edit.fieldBorderOff",
      SEPARATOR,
      // The fields the file already has.
      "edit.formEditOn",
      "edit.formEditOff",
      "edit.fieldProperties",
      "edit.tabOrder",
    ],
  },
  {
    // A menu of its own, and the reason is the question that started this: the
    // page operations were the least reachable thing in the application, being
    // available only inside a sidebar that itself had no visible route in.
    title: TEXT().page,
    items: [
      "edit.rotatePageClockwise",
      "edit.rotatePageCounterClockwise",
      SEPARATOR,
      // With the moves rather than with the deletion below, and the grouping is
      // the claim: this is a page operation that leaves every existing page
      // alone, which is what it shares with a move and what separates it from
      // the group at the bottom.
      "edit.insertBlankPage",
      // The five named sizes, beside the one that copies the page you are
      // looking at, listed the way the seven colours and the four stamps are:
      // a family built from its own table, so adding a size to `pagesizes.ts`
      // puts it in the menu and in the palette together rather than in one of
      // them.
      ...PAGE_SIZE_NAMES.map((name) => `edit.insertPage.${name}`),
      // The same claim as the blank page's: it adds pages and leaves every
      // existing one alone.
      "edit.insertPages",
      "edit.movePageUp",
      "edit.movePageDown",
      "edit.reversePages",
      SEPARATOR,
      "edit.cropToDrag",
      "edit.cropToContent",
      "edit.resetCrop",
      SEPARATOR,
      // Its own group, between the crops and the deletion rather than beside
      // either. Above the crops it would read as a fourth crop, which is the
      // one confusion this command must not invite --- the two are the same
      // drag with opposite outcomes. It belongs near the deletion instead: both
      // are about content ceasing to exist, and both are palette-and-menu only,
      // with no accelerator, for the reason `edit.deletePage` states.
      "edit.redactRegion",
      "edit.redactSelection",
      "edit.redactMatches",
      // Last of the four and inside the same group, because it is the way back
      // off what the three above put on. Greyed on a document with nothing
      // picked, which is most of the time --- and that is the menu bar's job
      // rather than the context menu's: a menu bar is a stable map of the
      // application, so a reader who has dragged a region and lost track of how
      // to undo it finds the answer here whether or not it is currently live.
      "edit.removeRedaction",
      "edit.deletePage",
    ],
  },
  {
    title: TEXT().view,
    items: [
      "view.nextTab",
      "view.previousTab",
      SEPARATOR,
      "view.sideBySide",
      "view.moveToOtherSide",
      "view.bothSides",
      "view.switchSides",
      "view.focusOtherSide",
      "view.syncScrolling",
      SEPARATOR,
      "view.zoomIn",
      "view.zoomOut",
      "view.zoomTo",
      SEPARATOR,
      "view.fitWidth",
      "view.fitPage",
      "view.fitHeight",
      "view.fitContent",
      "view.actualSize",
      SEPARATOR,
      "view.rotateClockwise",
      "view.rotateCounterClockwise",
      SEPARATOR,
      "view.singlePage",
      "view.facing",
      "view.book",
      "view.rightToLeft",
      "view.continuous",
      "view.pageAtATime",
      "view.wheelPages",
      SEPARATOR,
      "view.fullScreen",
      "view.presentation",
      SEPARATOR,
      "view.toggleSidebar",
      "view.showOutline",
      "view.outlineExpandAll",
      "view.outlineCollapseAll",
      "view.outlineToCurrent",
      "view.showThumbnails",
      "view.showMarks",
      "view.showRedactions",
      SEPARATOR,
      "view.measure",
      "view.measureScale",
      "view.measureScaleAll",
      "view.measureClear",
      SEPARATOR,
      "view.invertPages",
      SEPARATOR,
      "view.tabLabelsLarger",
      "view.tabLabelsSmaller",
      "view.tabLabelsDefault",
    ],
  },
  {
    title: TEXT().go,
    items: [
      "nav.nextPage",
      "nav.previousPage",
      SEPARATOR,
      "nav.firstPage",
      "nav.lastPage",
      "nav.goToPage",
      SEPARATOR,
      "nav.back",
      "nav.forward",
      SEPARATOR,
      "nav.nextLink",
      "nav.previousLink",
      SEPARATOR,
      "nav.addFavourite",
      "nav.removeFavourite",
      "nav.nextFavourite",
      "nav.previousFavourite",
      SEPARATOR,
      "nav.nextMark",
      "nav.previousMark",
      SEPARATOR,
      "nav.nextChange",
      "nav.previousChange",
    ],
  },
  {
    title: TEXT().find,
    items: [
      "find.open",
      "find.next",
      "find.previous",
      SEPARATOR,
      "find.matchCase",
      "find.wholeWord",
      "find.regex",
      "find.inSelection",
    ],
  },
];

/**
 * Commands that are deliberately not in the menu, by id prefix, with the reason.
 *
 * An exclusion has to be written down for the same reason `viewer_sweep.py`
 * makes one: a list that quietly omits things is indistinguishable from a list
 * that has fallen behind. Matched by prefix because the one entry here names a
 * group whose members are created and destroyed at runtime.
 */
export const NOT_IN_MENU: { prefix: string; reason: string }[] = [
  {
    prefix: "edit.copyPageForPowerPoint",
    reason:
      "offered on Windows only, which has no menu bar: on macOS and Linux the " +
      "item would sit greyed for good; the page's right-click menu offers it",
  },
  {
    prefix: "file.addCertificateFile",
    reason:
      "offered on Linux only, and the menu is built once for every platform: " +
      "on macOS and Windows the item would sit greyed, pointing at the system's " +
      "own store; the palette offers it where it works",
  },
  {
    prefix: "recent.",
    reason:
      "the recent-document list is rebuilt whenever a file is opened, and a " +
      "menu that follows it needs rebuilding with it — File > Open Recent is " +
      "worth having and is its own piece of work",
  },
  {
    // The whole id, not a family: a prefix one character shorter would
    // exclude `edit.insertPages` too, which is in the Page menu.
    prefix: "edit.insertPages.range",
    reason:
      "the second question Insert pages from file... asks, offered only while " +
      "a file it opened is waiting; a menu item would be greyed at every other " +
      "moment and do nothing the item before it does not",
  },
  {
    // The whole id, for the reason above: `file.recogniseTextLanguage` is in
    // the File menu.
    prefix: "file.recogniseTextLanguage.choice",
    reason:
      "the question Recognise text: language... asks once this machine's " +
      "languages are listed, offered only while that list is held; the menu " +
      "item before it is the way in",
  },
  {
    // The whole id, for the reason above: `file.saveAttachment` is in the
    // File menu.
    prefix: "file.saveAttachment.choice",
    reason:
      "the question Save an attachment... asks when a document carries several, " +
      "offered only while that list is held; the menu item before it is the way in",
  },
];

/**
 * Commands listed without a shortcut, and why each one.
 *
 * Every entry is a chord that a text field claims. See the note at the top: an
 * accelerator here would be taken by the menu bar before the find field could
 * see it, and each of these means something different inside a field than
 * outside one. The bindings themselves are untouched --- `handleWindowKey` and
 * the surface still match them, and they still know what has focus.
 */
const NO_ACCELERATOR: Record<string, string> = {
  "edit.undo": "⌘Z is text undo inside the find field; handleWindowKey guards it",
  "edit.redo": "⇧⌘Z, the same guard as undo",
  "edit.copy": "⌘C copies the find field's text when the field has focus",
  "edit.selectAll": "⌘A selects the find field's text when the field has focus",
  "edit.pastePicture": "⌘V pastes text into the find field; handleWindowKey sends it",
  "edit.clearSelection": "Esc closes the find bar, and a menu accelerator on it would fire first",
};

/** One item as the Rust side wants it. */
type ItemSpec =
  | { kind: "separator" }
  | {
      kind: "command";
      id: string;
      title: string;
      /** Null means the item shows no shortcut. */
      accelerator: string | null;
      enabled: boolean;
    };

/** One menu as the Rust side wants it. */
export interface SectionSpec {
  title: string;
  app: boolean;
  items: ItemSpec[];
}

/**
 * Reads the registry into the shape the Rust side builds a menu from.
 *
 * A command in the layout that the registry does not have is **skipped**, not
 * substituted: a menu item that names nothing would sit there looking live and
 * do nothing when chosen. The completeness test is what turns that into a
 * failure at the time it is introduced; here it degrades to an absence.
 */
export function buildMenu(registry: CommandRegistry): SectionSpec[] {
  return MENU_LAYOUT.map((section) => ({
    title: section.title,
    app: section.app ?? false,
    items: section.items.flatMap((entry): ItemSpec[] => {
      if (entry === SEPARATOR) return [{ kind: "separator" }];
      const command = registry.find(entry);
      if (!command) return [];
      return [
        {
          kind: "command",
          id: command.id,
          title:
            entry === "view.moveToOtherSide"
              ? TEXT().otherSide
              : entry === "view.syncScrolling"
                ? TEXT().toggleScroll
                : command.title,
          accelerator: acceleratorFor(command.id),
          enabled: command.enabled?.() ?? true,
        },
      ];
    }),
  }));
}

/**
 * The accelerator a menu item may claim for a command, or null.
 *
 * Two independent refusals, and keeping them apart is the point: `keys.ts`
 * refuses a binding that holds no ⌘, which is a fact about the *binding*, and
 * {@link NO_ACCELERATOR} refuses four that do, which is a fact about what else
 * on the platform wants that chord.
 */
export function acceleratorFor(id: string): string | null {
  if (id in NO_ACCELERATOR) return null;
  const binding = BINDINGS[id as BoundCommand] as (typeof BINDINGS)[BoundCommand] | undefined;
  return binding ? accelerator(binding) : null;
}

/** The current enabled state of every command the menu shows, by id. */
export function menuEnablement(registry: CommandRegistry): Record<string, boolean> {
  const state: Record<string, boolean> = {};
  for (const section of MENU_LAYOUT) {
    for (const entry of section.items) {
      if (entry === SEPARATOR) continue;
      const command = registry.find(entry);
      if (command) state[command.id] = command.enabled?.() ?? true;
    }
  }
  return state;
}

/** What {@link runMenuCommand} needs from the palette. */
export interface MenuPalette {
  /** Open the palette already committed to `id`, waiting for its value. */
  askFor(id: string): void;
}

/**
 * Runs what a menu item asks for.
 *
 * A command that takes an argument cannot be run from a menu --- there is
 * nowhere to type the value --- so it opens the palette in argument mode, which
 * is exactly what ⌥⌘G does for "Go to page". The menu item's title already ends
 * in an ellipsis, which is the platform's own promise that choosing it will ask
 * for something rather than act.
 *
 * Returns whether anything was reached, so a caller can tell a stale menu from a
 * command that declined to run.
 */
export function runMenuCommand(
  registry: CommandRegistry,
  palette: MenuPalette | null,
  id: string,
): boolean {
  const command: Command | undefined = registry.find(id);
  if (!command) return false;
  if (!(command.enabled?.() ?? true)) return false;
  if (command.argument) {
    if (!palette) return false;
    palette.askFor(id);
    return true;
  }
  return registry.run(id);
}
