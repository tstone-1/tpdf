/**
 * What to offer a reader whose command was refused, or who is about to lose work.
 *
 * A save, a redaction and a print all reach these rules, and the rules do not
 * know which: what they read is the refusal's own flags. See {@link afterRefusal}
 * for why that is the naming as well as the mechanism.
 *
 * ## Why this is a module rather than three `if`s in `App.svelte`
 *
 * Nothing renders `App.svelte`. The window harness builds its own actions and
 * the unit tests import modules, so a decision written inside the component is
 * a decision no check can reach --- which is how a whole feature shipped inert
 * in 26.8.4 and why `check_viewer_wiring.py` exists. The rules here are the part
 * that can be wrong; the component's job is to display what they return.
 *
 * ## The rule these encode
 *
 * `save.rs`'s comment states it: *the fallback the message names has to keep
 * working, or the refusal strands the reader*. A refusal that says "save them
 * under another name" has to be accompanied by a way to do exactly that, and a
 * Reload that silently spends a journal is the same failure pointed the other
 * way --- the reader loses the work the refusal was protecting.
 *
 * ## Why the decision is made from a flag and not from the message
 *
 * `SaveFailure` carries `changed` and `reopen` as fields. Deciding from the
 * prose would make the backend unable to reword a message without breaking the
 * window, and `docs/TRAPS.md` has an entry about that message being reworded
 * within the week of it being written.
 */

import { basename } from "./paths";
import { catalog } from "./i18n";
import { spoken, spokenError } from "./said";
import { reviewGroups, reviewLines, saidReasons } from "./redactreview";

const TEXT = catalog({
  "en-US": {
    beforeReload:
      "Reloading opens the file again and discards the edits you have not saved. " +
      "Save a copy first to keep them.",
    reopenedUnverified:
      "The reopened PDF could not be matched to the redacted file. Treat this revision as unverified.",
    beforeRedactingInPlace: (name: string) =>
      `Redacting removes the marked text from ${name} itself. There is no undo ` +
      "and no original left afterwards. Save a copy first to keep one.",
    afterCopyChanged:
      "The file was written, but the original changed on disk while you had it open, " +
      "so your edits were applied to the newer version. Check it before relying on it.",
    regions: (n: number) => (n === 1 ? "1 region" : `${n} regions`),
    removals: (n: number) => (n === 1 ? "1 removal" : `${n} removals`),
    redactedClean: (removed: string) =>
      `Redacted ${removed}. tpdf read the file back and none of the removed words are in it.`,
    redactionNote: (notes: string) => ` Note: ${notes}.`,
    redactionNotVerified: (removed: string, why: string) =>
      `Redaction not verified. Redacted ${removed}, but tpdf could not prove the file is clean. Checks before adding the fill found: ` +
      `${why}. Treat it as unredacted until you have checked it.`,
    redactionNotVerifiedHead: (removed: string) =>
      `Redaction not verified. Redacted ${removed}, but tpdf could not prove the file is clean. ` +
      "Treat it as unredacted until you have checked it.",
    redactionAlsoChanged:
      " The original also changed on disk while you had it open, so this was " +
      "built from the newer version.",
    rasterSaved: (name: string, regions: number) =>
      `Saved ${name}. Created an image-only PDF with ` +
      `${regions === 1 ? "1 masked region" : `${regions} masked regions`}. ` +
      "The original is unchanged.",
    rasterNotVerified: (why: string) =>
      ` The image-only copy is not verified: tpdf could not prove it is clean. Checks of the written file found: ${why}. ` +
      "Treat it as unredacted until you have checked it.",
    rasterNotVerifiedHead:
      " The image-only copy is not verified: tpdf could not prove it is clean. " +
      "Treat it as unredacted until you have checked it.",
    extracted: (pages: number, name: string) =>
      `Wrote ${pages === 1 ? "1 page" : `${pages} pages`} to ${name}.`,
    splitNothing: "Nothing was written.",
    splitWrote: (count: number, first: string, last: string) =>
      `Wrote ${count} file${count === 1 ? "" : "s"}, ${first} to ${last}.`,
    splitChanged:
      " The original changed on disk while you had it open, so your edits " +
      "were applied to the newer version. Check them before relying on them.",
    merged: (files: number, pages: number) =>
      `Merged this document with ${files === 1 ? "1 other document" : `${files} other documents`}` +
      ` — ${pages === 1 ? "1 page" : `${pages} pages`} in all.`,
    mergeChanged:
      " The original changed on disk while you had it open, " +
      "so your edits were applied to the newer version.",
  },
  "de-DE": {
    reopenedUnverified:
      "Die erneut geöffnete PDF konnte der geschwärzten Datei nicht zugeordnet werden. Diese Fassung ist ungeprüft.",
    beforeReload:
      "Neu laden öffnet die Datei erneut und verwirft deine nicht gespeicherten Änderungen. " +
      "Speichere zuerst eine Kopie, um sie zu behalten.",
    beforeRedactingInPlace: (name: string) =>
      `Das Schwärzen entfernt den markierten Text aus ${name} selbst. Es lässt sich nicht ` +
      "rückgängig machen, und danach gibt es kein Original mehr. Speichere zuerst eine Kopie, um eines zu behalten.",
    afterCopyChanged:
      "Die Datei wurde geschrieben, aber das Original hat sich auf dem Datenträger geändert, während du es geöffnet hattest. " +
      "Deine Änderungen wurden deshalb auf die neuere Fassung angewendet. Prüfe die Datei, bevor du dich auf sie verlässt.",
    regions: (n: number) => (n === 1 ? "1 Bereich" : `${n} Bereiche`),
    removals: (n: number) => (n === 1 ? "1 entfernte Stelle" : `${n} entfernte Stellen`),
    redactedClean: (removed: string) =>
      `Geschwärzt: ${removed}. tpdf hat die Datei erneut gelesen, und keines der entfernten Wörter ist darin enthalten.`,
    redactionNote: (notes: string) => ` Hinweis: ${notes}.`,
    redactionNotVerified: (removed: string, why: string) =>
      `Schwärzung nicht bestätigt. Geschwärzt: ${removed}, aber tpdf konnte nicht nachweisen, dass die Datei sauber ist. ` +
      `Die Prüfung vor dem Einfügen der Füllung ergab: ${why}. Behandle die Datei als ungeschwärzt, bis du sie geprüft hast.`,
    redactionNotVerifiedHead: (removed: string) =>
      `Schwärzung nicht bestätigt. Geschwärzt: ${removed}, aber tpdf konnte nicht nachweisen, dass die Datei sauber ist. ` +
      "Behandle die Datei als ungeschwärzt, bis du sie geprüft hast.",
    redactionAlsoChanged:
      " Außerdem hat sich das Original auf dem Datenträger geändert, während du es geöffnet hattest. " +
      "Das Ergebnis beruht daher auf der neueren Fassung.",
    rasterSaved: (name: string, regions: number) =>
      `${name} gespeichert. Ein PDF nur aus Bildern mit ` +
      `${regions === 1 ? "1 abgedecktem Bereich" : `${regions} abgedeckten Bereichen`} wurde erstellt. ` +
      "Das Original ist unverändert.",
    rasterNotVerified: (why: string) =>
      ` Die Kopie nur aus Bildern ist nicht bestätigt: tpdf konnte nicht nachweisen, dass sie sauber ist. Die Prüfung der geschriebenen Datei ergab: ${why}. ` +
      "Behandle sie als ungeschwärzt, bis du sie geprüft hast.",
    rasterNotVerifiedHead:
      " Die Kopie nur aus Bildern ist nicht bestätigt: tpdf konnte nicht nachweisen, dass sie sauber ist. " +
      "Behandle sie als ungeschwärzt, bis du sie geprüft hast.",
    extracted: (pages: number, name: string) =>
      `${pages === 1 ? "1 Seite" : `${pages} Seiten`} in ${name} geschrieben.`,
    splitNothing: "Es wurde nichts geschrieben.",
    splitWrote: (count: number, first: string, last: string) =>
      `${count} ${count === 1 ? "Datei" : "Dateien"} geschrieben, ${first} bis ${last}.`,
    splitChanged:
      " Das Original hat sich auf dem Datenträger geändert, während du es geöffnet hattest. Deine Änderungen " +
      "wurden deshalb auf die neuere Fassung angewendet. Prüfe sie, bevor du dich auf sie verlässt.",
    merged: (files: number, pages: number) =>
      `Dieses Dokument wurde mit ${files === 1 ? "1 anderen Dokument" : `${files} anderen Dokumenten`} zusammengeführt,` +
      ` insgesamt ${pages === 1 ? "1 Seite" : `${pages} Seiten`}.`,
    mergeChanged:
      " Das Original hat sich auf dem Datenträger geändert, während du es geöffnet hattest. " +
      "Deine Änderungen wurden deshalb auf die neuere Fassung angewendet.",
  },
  "tr-TR": {
    beforeReload:
      "Yeniden yüklemek dosyayı tekrar açar ve kaydetmediğiniz düzenlemeleri siler. Onları korumak için önce kopyasını kaydedin.",
    reopenedUnverified:
      "Yeniden açılan PDF, karartılan dosyayla eşleştirilemedi. Bu sürümü doğrulanmamış sayın.",
    beforeRedactingInPlace: (name) =>
      `Karartma, işaretli metni doğrudan şu dosyadan siler: ${name}. Geri alınamaz ve sonrasında asıl dosya kalmaz. Saklamak için önce kopyasını kaydedin.`,
    afterCopyChanged:
      "Dosya yazıldı, ancak asıl dosya siz açıkken diskte değişmişti; düzenlemeleriniz yeni sürüme uygulandı. Güvenmeden önce denetleyin.",
    regions: (n) => `${n} alan`,
    removals: (n) => `${n} silme`,
    redactedClean: (removed) =>
      `Karartıldı: ${removed}. tpdf dosyayı geri okudu; silinen sözcüklerin hiçbiri içinde yok.`,
    redactionNote: (notes) => ` Not: ${notes}.`,
    redactionNotVerified: (removed, why) =>
      `Karartma doğrulanmadı. Karartıldı: ${removed}; ancak tpdf dosyanın temiz olduğunu kanıtlayamadı. Dolgu eklenmeden önceki denetimde bulunan: ${why}. Denetleyene kadar karartılmamış sayın.`,
    redactionNotVerifiedHead: (removed) =>
      `Karartma doğrulanmadı. Karartıldı: ${removed}; ancak tpdf dosyanın temiz olduğunu kanıtlayamadı. Denetleyene kadar karartılmamış sayın.`,
    redactionAlsoChanged:
      " Asıl dosya da siz açıkken diskte değişmişti, bu yüzden bu dosya yeni sürümden üretildi.",
    rasterSaved: (name, regions) =>
      `Kaydedildi: ${name}. Yalnız görüntüden oluşan bir PDF oluşturuldu; kapatılan alan sayısı: ${regions}. Asıl dosya değişmedi.`,
    rasterNotVerified: (why) =>
      ` Görüntü kopyası doğrulanmadı: tpdf temiz olduğunu kanıtlayamadı. Yazılan dosyanın denetiminde bulunan: ${why}. Denetleyene kadar karartılmamış sayın.`,
    rasterNotVerifiedHead:
      " Görüntü kopyası doğrulanmadı: tpdf temiz olduğunu kanıtlayamadı. Denetleyene kadar karartılmamış sayın.",
    extracted: (pages, name) => `${pages} sayfa yazıldı: ${name}.`,
    splitNothing: "Hiçbir şey yazılmadı.",
    splitWrote: (count, first, last) => `${count} dosya yazıldı: ${first} - ${last}.`,
    splitChanged:
      " Asıl dosya siz açıkken diskte değişmişti; düzenlemeleriniz yeni sürüme uygulandı. Güvenmeden önce denetleyin.",
    merged: (files, pages) =>
      `Bu belge ${files} başka belgeyle birleştirildi — toplam ${pages} sayfa.`,
    mergeChanged:
      " Asıl dosya siz açıkken diskte değişmişti; düzenlemeleriniz yeni sürüme uygulandı.",
  },
  "de-DE-formal": {
    beforeReload:
      "Neu laden öffnet die Datei erneut und verwirft Ihre nicht gespeicherten Änderungen. " +
      "Speichern Sie zuerst eine Kopie, um sie zu behalten.",
    beforeRedactingInPlace: (name: string) =>
      `Das Schwärzen entfernt den markierten Text aus ${name} selbst. Es lässt sich nicht ` +
      "rückgängig machen, und danach gibt es kein Original mehr. Speichern Sie zuerst eine Kopie, um eines zu behalten.",
    afterCopyChanged:
      "Die Datei wurde geschrieben, aber das Original hat sich auf dem Datenträger geändert, während Sie es geöffnet hatten. " +
      "Ihre Änderungen wurden deshalb auf die neuere Fassung angewendet. Prüfen Sie die Datei, bevor Sie sich auf sie verlassen.",
    redactionNotVerified: (removed: string, why: string) =>
      `Schwärzung nicht bestätigt. Geschwärzt: ${removed}, aber tpdf konnte nicht nachweisen, dass die Datei sauber ist. ` +
      `Die Prüfung vor dem Einfügen der Füllung ergab: ${why}. Behandeln Sie die Datei als ungeschwärzt, bis Sie sie geprüft haben.`,
    redactionNotVerifiedHead: (removed: string) =>
      `Schwärzung nicht bestätigt. Geschwärzt: ${removed}, aber tpdf konnte nicht nachweisen, dass die Datei sauber ist. ` +
      "Behandeln Sie die Datei als ungeschwärzt, bis Sie sie geprüft haben.",
    redactionAlsoChanged:
      " Außerdem hat sich das Original auf dem Datenträger geändert, während Sie es geöffnet hatten. " +
      "Das Ergebnis beruht daher auf der neueren Fassung.",
    rasterNotVerified: (why: string) =>
      ` Die Kopie nur aus Bildern ist nicht bestätigt: tpdf konnte nicht nachweisen, dass sie sauber ist. Die Prüfung der geschriebenen Datei ergab: ${why}. ` +
      "Behandeln Sie sie als ungeschwärzt, bis Sie sie geprüft haben.",
    rasterNotVerifiedHead:
      " Die Kopie nur aus Bildern ist nicht bestätigt: tpdf konnte nicht nachweisen, dass sie sauber ist. " +
      "Behandeln Sie sie als ungeschwärzt, bis Sie sie geprüft haben.",
    splitChanged:
      " Das Original hat sich auf dem Datenträger geändert, während Sie es geöffnet hatten. Ihre Änderungen " +
      "wurden deshalb auf die neuere Fassung angewendet. Prüfen Sie sie, bevor Sie sich auf sie verlassen.",
    mergeChanged:
      " Das Original hat sich auf dem Datenträger geändert, während Sie es geöffnet hatten. " +
      "Ihre Änderungen wurden deshalb auf die neuere Fassung angewendet.",
  },
});

/**
 * One thing the window can offer to do about a refusal or a warning.
 *
 * **Every variant needs its own arm where these are rendered.** `App.svelte`
 * matched `saveCopy` and let an `{:else}` draw everything else as *Reload from
 * disk*, which was correct while there were two and would have drawn a button
 * that discards the reader's work under a prompt about destroying their file.
 * That is this repository's own note about a catch-all arm being what makes
 * forgetting the quiet outcome, arriving in the one place where the wrong
 * button is worse than no button.
 */
export type Offer = "requestReload" | "reload" | "saveCopy" | "redact" | "rasterCopy";

/**
 * The half of a refusal these rules read.
 *
 * Named for the two flags rather than for `lib.rs`'s `SaveFailure`, which is
 * only one of the things that arrives in this shape: a print refusal is a
 * `save::Refusal` and carries `changed` alone, and a save's is a `SaveFailure`
 * and carries both. What the rules below need is the same either way, and a
 * name that says *save* is a name the next producer makes wrong.
 */
export interface RefusalShape {
  message: string;
  /**
   * The document is closed, whatever became of the file.
   *
   * `| undefined` explicitly, not merely optional: `exactOptionalPropertyTypes`
   * is on, and the caller reads these off an error object where a missing field
   * is genuinely `undefined` rather than absent. The rules below treat
   * `undefined` and `false` alike, which is asserted, because a backend that
   * stopped sending the field must not start offering reloads.
   */
  reopen?: boolean | undefined;
  /** The file changed on disk since the reader opened it. */
  changed?: boolean | undefined;
}

/** What the reader is told, and what they can press. */
export interface Prompt {
  message: string;
  /** In the order they should appear. The first is the safer one. */
  offers: Offer[];
}

/**
 * Reads a caught value as a {@link RefusalShape}, whatever was thrown.
 *
 * **One reading of an `unknown`, rather than one per catch.** Every command
 * rejects with whatever its error serialised to: an object for a refusal the
 * backend worded, a string for a panic or a transport failure, and nothing at
 * all is guaranteed. Three catches in `App.svelte` wrote the same cast and the
 * same `?? String(e)` by hand and a fourth --- printing --- wrote neither, so
 * the day printing's refusal grew fields the reader was shown `[object
 * Object]`. A shape with three hand-written readings has three chances to be
 * one field behind the backend.
 *
 * The message falls back to the stringified value because a throw that is not a
 * refusal still has to say something, and something is what a reader standing
 * in front of a command that did nothing needs.
 *
 * **A flag is taken only where it is genuinely a boolean.** A field that
 * arrives as a string or a number is `undefined` here rather than truthy, which
 * matters in one direction only and that direction is expensive: a truthy
 * `reopen` withholds both offers, so a backend sending `"false"` would leave a
 * reader with their edits, a changed file underneath and nothing to press.
 * `undefined` rather than `false`, because {@link RefusalShape} draws that
 * distinction deliberately and it is not this function's to collapse.
 */
export function refusalOf(thrown: unknown): RefusalShape {
  const fields = (thrown ?? {}) as {
    message?: unknown;
    reopen?: unknown;
    changed?: unknown;
  };
  return {
    message: typeof fields.message === "string" ? fields.message : String(thrown),
    reopen: flagOf(fields.reopen),
    changed: flagOf(fields.changed),
  };
}

/** A field is an answer only where it is a boolean; anything else is silence. */
function flagOf(field: unknown): boolean | undefined {
  return typeof field === "boolean" ? field : undefined;
}

/**
 * What to offer after an operation was refused.
 *
 * **Named for the refusal rather than for the operation**, which is deliberate
 * and was a rename: this was `afterFailedSave` while a save was the only thing
 * that could produce one, and it decided nothing about saving even then. It
 * reads two flags. A print refused because the file changed underneath wants
 * exactly the answer a save refused for the same reason wants --- the reader's
 * unsaved edits are the print job's input, so writing them somewhere loses
 * nothing and reloading spends them --- and `docs/TRAPS.md` records what a name
 * that describes the population it happens to cover costs the day the
 * population grows.
 *
 * Three cases, and the flags separate them completely:
 *
 *  - **The file changed and the document survived.** Both offers, copy first:
 *    the reader's edits are still in the journal, and writing them somewhere is
 *    the move that loses nothing. Reload is second because it is the one that
 *    spends them.
 *  - **The file changed and the document is closed** (`reopen`). Nothing, and
 *    this said Reload until it was read against what the window does: on a
 *    `reopen` failure `App.svelte` opens the file again by itself, so a Reload
 *    button reloads what is already on screen and Save a copy copies a
 *    freshly-opened, unedited document. Two buttons that look like help and do
 *    nothing are worse than none, because a reader presses them.
 *
 *    A print cannot reach this case, and that is a property of printing rather
 *    than an assumption made here: nothing on that path closes the document, so
 *    its refusals carry no `reopen` at all. The arm is read by saves and
 *    redactions, and it stays a flag rather than a caller's promise.
 *  - **Anything else.** Nothing. "A document must keep at least one page" is
 *    fixed by putting a page back, and a Reload button beside it would offer to
 *    discard the reader's work in exchange for nothing at all.
 */
export function afterRefusal(failure: RefusalShape): Prompt {
  if (!failure.changed || failure.reopen) {
    return { message: failure.message, offers: [] };
  }
  return { message: failure.message, offers: ["saveCopy", "reload"] };
}

/**
 * What to say before reloading, or `null` when it can simply happen.
 *
 * Reload reopens the file, which closes the document and spends the journal. On
 * an unedited document that costs nothing and a confirmation would be noise. On
 * an edited one it is the reader's work, and until 2026-08-19 it went without a
 * word --- the command was written before there was anything to lose, and
 * nothing revisited it when there was.
 *
 * Save a copy leads, for the same reason it leads above.
 */
export function beforeReload(dirty: boolean): Prompt | null {
  if (!dirty) return null;
  return {
    message: TEXT().beforeReload,
    offers: ["saveCopy", "reload"],
  };
}

/**
 * What the Reload command does once it is asked: the prompt to show, or `null`
 * to reload.
 *
 * **Drafts are settled before `dirty` is read.** A form answer or a note still
 * being typed is not an edit until its box closes, so a `dirty` read first says
 * there is nothing to lose and the reload then discards the words. A draft that
 * cannot be committed is work at stake too, and gets the prompt.
 */
export async function reloadAsked(host: {
  settle(): Promise<void>;
  dirty(): boolean;
}): Promise<Prompt | null> {
  let unsettled = false;
  try {
    await host.settle();
  } catch {
    unsettled = true;
  }
  return beforeReload(host.dirty() || unsettled);
}

/**
 * What to say before removing marked regions from the reader's own file.
 *
 * **Unconditional, where {@link beforeReload} asks whether there is anything to
 * lose.** There always is: the file the reader opened is about to stop
 * containing the words they marked, and no copy of it exists. Reload spends a
 * journal, which is work; this spends the document, which is the thing the work
 * was about.
 *
 * The measure of whether this is over-cautious is the sibling command: *Redact
 * and save as* writes somewhere else and asks nothing, because a reader who
 * dislikes the result still has the original open. Take the original away and
 * the last chance to stop moves here.
 *
 * Save a copy leads, for the reason it leads in both rules above, and here it is
 * more than an ordering: it is the only way to keep an unredacted copy, and the
 * working document is still unredacted at the moment this is on screen.
 *
 * `name` is the file's own name rather than its path. A reader with two windows
 * open needs to know which one this is; the directory it sits in does not help
 * them decide and would push the sentence off the line.
 */
export function beforeRedactingInPlace(name: string): Prompt {
  return {
    message: TEXT().beforeRedactingInPlace(name),
    offers: ["saveCopy", "redact"],
  };
}

/**
 * What to say after a copy was written from a source that had changed.
 *
 * `null` for the ordinary case, because a copy that worked says so by the file
 * appearing where the reader put it --- `App.svelte` explains why success is
 * otherwise silent.
 *
 * Not an error, and that is the point of it being separate: the file is written
 * and is the best tpdf can produce. What the reader cannot be left to discover
 * is that it was built from a document that is no longer the one on screen.
 */
export function afterCopy(copied: { changed?: boolean }): string | null {
  if (!copied.changed) return null;
  return (
    // "The file", not "the copy": three commands reach this --- Save a copy,
    // Extract pages and Merge documents --- and the second of them was not
    // calling it at all until 2026-08-24, while `lib.rs`'s own comment on
    // `extract_pages` said the reader "is told the same way". A sentence naming
    // one caller is how that stays wrong when it is fixed.
    TEXT().afterCopyChanged
  );
}

/**
 * What to say after a redaction, which is **always** something.
 *
 * {@link afterCopy}'s opposite, and the asymmetry is the whole of
 * `docs/PLAN.md` §6. A copy that worked is silent, because the file appearing
 * where the reader put it is the acknowledgement. A redaction is never silent:
 * the reader has just destroyed content on the strength of a claim, and the
 * claim is the thing they need to see. §6 step 4 puts it as *reports verified,
 * or not verified with specifics --- never a bare success*, and the second half
 * is what this exists for.
 *
 * The counts are both said because they answer different questions. *Regions* is
 * what the reader marked, so it is what they can check against the panel;
 * *removals* is what actually came out of the content stream, and the two differ
 * whenever a region covers several lines or two regions share one.
 *
 * A source that changed under the reader is appended rather than replacing
 * anything, because it is a fact about a *different* thing --- which document
 * this was built from --- and dropping either sentence loses something a reader
 * has to act on.
 */
export function afterRedaction(applied: {
  regions: number;
  shows: number;
  verified: boolean;
  why: string[];
  notes?: string[];
  changed?: boolean;
  kinds?: string[];
}): string {
  const removed = `${TEXT().regions(applied.regions)}, ${TEXT().removals(applied.shows)}`;
  // The reasons grouped by what each asks of the reader, one line a group,
  // whenever the reply says which is which (`redactreview.ts`). The sentence
  // about a changed original joins the first line, which is the verdict's.
  const groups = applied.verified ? null : reviewGroups(applied.why, applied.kinds);
  if (groups !== null) {
    const head =
      TEXT().redactionNotVerifiedHead(removed) +
      (applied.changed ? TEXT().redactionAlsoChanged : "");
    return [
      head,
      ...reviewLines(
        groups.map((g) => ({ ...g, reasons: saidReasons(g.reasons, (w) => spoken(w)) })),
      ),
    ].join("\n");
  }
  const verdict = applied.verified
    ? TEXT().redactedClean(removed) +
      // What the clean verdict covers less of than usual: `redact::Applied::notes`.
      (applied.notes?.length
        ? TEXT().redactionNote(applied.notes.map((n) => spoken(n)).join("; "))
        : "")
    : // Named as a failure to *prove* rather than as a failure to remove,
      // because those are different and only one of them is known. A blind spot
      // is a scan that could not look, and telling a reader their words are
      // still there when nothing said so would be its own confident lie.
      TEXT().redactionNotVerified(removed, applied.why.map((w) => spoken(w)).join("; "));
  if (!applied.changed) return verdict;
  return `${verdict}${TEXT().redactionAlsoChanged}`;
}

/** Keep the verification verdict visible even when reopening the written file fails. */
export async function afterRedactionReopen(
  message: string,
  success: boolean,
  reopen: () => Promise<string | null>,
  matches?: () => Promise<boolean | null>,
): Promise<{ message: string; success: boolean }> {
  const problem = await reopen().catch(spokenError);
  if (matches) {
    // A failed reopen has no displayed output to compare. Keep the write report
    // with its error. A warning on a successful open still needs a byte match.
    const same = await matches().catch(() => false);
    if (same === false || (same === null && !problem)) {
      return {
        message: [TEXT().reopenedUnverified, problem].filter(Boolean).join("\n"),
        success: false,
      };
    }
  }
  if (problem) return { message: message + "\n" + problem, success: false };
  return { message, success };
}

/** Pending regions remain available after a copy, so an unverified copy can be retried. */
export function afterRedactionCopy(applied: Parameters<typeof afterRedaction>[0]): {
  message: string;
  offers: Offer[];
  success: boolean;
} {
  return {
    success: applied.verified && !applied.changed && !applied.notes?.length,
    message: afterRedaction(applied),
    offers: !applied.verified && !applied.changed ? ["rasterCopy"] : [],
  };
}

/**
 * What to say after creating the deliberately image-only redaction fallback.
 *
 * The file is written either way, and a reader who asked for it is told where.
 * Its verdict is the same `redact::Applied` the other two redactions return:
 * the marked areas are proved painted over before the file is published, and a
 * code elsewhere on the page that still holds the name is found afterwards. So
 * this says *not verified* with the reasons when there are any, and is a
 * success only when there are none and no note qualifies the verdict.
 */
export function afterRasterRedaction(
  applied: {
    regions: number;
    verified: boolean;
    why: string[];
    notes?: string[];
    kinds?: string[];
  },
  name: string,
): { message: string; success: boolean } {
  const saved = TEXT().rasterSaved(name, applied.regions);
  const groups = applied.verified ? null : reviewGroups(applied.why, applied.kinds);
  if (groups !== null) {
    const lines = reviewLines(
      groups.map((g) => ({ ...g, reasons: saidReasons(g.reasons, (w) => spoken(w)) })),
    );
    return { message: [saved + TEXT().rasterNotVerifiedHead, ...lines].join("\n"), success: false };
  }
  if (!applied.verified) {
    return {
      message: saved + TEXT().rasterNotVerified(applied.why.map((w) => spoken(w)).join("; ")),
      success: false,
    };
  }
  // A note qualifies a clean verdict, so it is said, and the tone is the
  // copy's: a success only with nothing beside it ({@link afterRedactionCopy}).
  if (!applied.notes?.length) return { message: saved, success: true };
  return {
    message: saved + TEXT().redactionNote(applied.notes.map((n) => spoken(n)).join("; ")),
    success: false,
  };
}

/**
 * What to say after an extraction, which is always something.
 *
 * {@link afterMerge}'s reason, not {@link afterCopy}'s. A copy is the whole
 * document, so the file is what was asked for. An extract is the pages the
 * reader typed, and which pages went in cannot be told from the folder. Until
 * 2026-11-15 it was silent, and under NVDA nothing at all was heard after the
 * save dialog closed: the window looked exactly as it had before Enter.
 *
 * The changed-source sentence is appended, as for a split.
 */
export function afterExtract(
  extracted: { changed?: boolean },
  path: string,
  pages: number,
): string {
  const said = TEXT().extracted(pages, basename(path));
  return extracted.changed ? `${said} ${TEXT().afterCopyChanged}` : said;
}

/**
 * What to say after a split, which is always something.
 *
 * {@link afterMerge}'s exception for {@link afterCopy}'s reason, arriving from
 * the other direction. A copy and an extract go to the name the reader typed,
 * so the file appearing is the acknowledgement. A split goes to names the
 * reader never typed and never saw: `save::split_paths` derives them from the
 * chosen one, and the chosen one is not among them. A reader told nothing would
 * look for the file they named and not find it.
 *
 * So the first and last names are the report. Not all of them --- a split can
 * make sixty files and this is one line --- and not a count alone, which says
 * how many without saying where.
 */
export function afterSplit(split: { changed?: boolean; paths: string[] }): string {
  const count = split.paths.length;
  const first = basename(split.paths[0] ?? "");
  const last = basename(split.paths[count - 1] ?? "");
  const said = count === 0 ? TEXT().splitNothing : TEXT().splitWrote(count, first, last);
  if (!split.changed) return said;
  return `${said}${TEXT().splitChanged}`;
}

/**
 * What to say after a merge, which is always something.
 *
 * The one write path whose success is **not** silent, and the exception is
 * deliberate rather than an inconsistency with {@link afterCopy}. A copy and an
 * extract produce what the reader asked for by name --- a file here, these three
 * pages --- so the file appearing is the acknowledgement. A merge produces
 * however many pages the documents it was given happened to hold, and a reader
 * who picked four files cannot tell from the destination that all four went in
 * without opening it and counting.
 *
 * So the counts are the report, and they are the reason `save::Merged` carries
 * them at all: a field describing what the caller could not otherwise check,
 * with no caller reading it, is the shape this repository has a trap about.
 *
 * A source that changed under the reader is appended rather than replacing the
 * counts. Both facts are true and the reader needs both --- the merge happened,
 * and it was built from a document that is no longer the one on screen.
 */
export function afterMerge(merged: { changed?: boolean; pages: number; files: number }): string {
  const said = TEXT().merged(merged.files, merged.pages);
  if (!merged.changed) return said;
  return `${said}${TEXT().mergeChanged}`;
}

/** How a sentence of ours that was written to follow another begins. */
const OURS = /^(could not|cannot|the|this|no|nothing|a|an) /;

/**
 * A failure as a reader is shown it.
 *
 * Most of what is shown is written for a reader already. What is not is the
 * tail the operating system puts on a failed call, and the lower case of a
 * sentence written to follow "error:" on a command line: a document that is
 * no longer there was reported as `could not open "...": No such file or
 * directory (os error 2)`. The number is for looking up, and nobody at a
 * window will.
 *
 * It changes how a message looks and never what it is taken for, which is
 * decided from the failure's flags above and not from its words. The first
 * letter is raised only for the handful of words our own sentences begin
 * with: a message may begin with a file's name, and `a.pdf` is not `A.pdf`.
 */
export function plainly(message: string): string {
  const said = message.replace(/ \(os error \d+\)/g, "");
  return OURS.test(said) ? said[0]!.toUpperCase() + said.slice(1) : said;
}
