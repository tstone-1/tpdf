/**
 * Signing with a certificate the reader already has: the sequence and its words.
 *
 * `docs/PLAN.md` §9 Phase 6 step 2. The backend is `sign_prepare.rs` (the
 * worker's revision), `sign_cms.rs` (the CMS and the splice, in the app
 * process) and `keystore.rs` (the OS store). This module is the frontend's
 * half, and it is here rather than in `App.svelte` because that file is the
 * layer no gate reaches (`AGENTS.md`): the order of the questions, what the
 * reader is told at each refusal, and the sentence after signing all live here
 * with tests, and `App.svelte` only supplies the four things that need the
 * shell --- the chooser, the save panel, the command and the message area.
 *
 * ## The order is a decision
 *
 * 1. **Unsaved edits refuse first**, before anything is asked of the OS: a
 *    signature is over the file, and the reader is looking at the file plus
 *    their edits. The backend refuses the same thing; saying it here saves a
 *    trip through a certificate chooser to be told.
 * 2. **The certificates are listed**, and none usable is a message naming the
 *    ones that were found and why each is not offered.
 * 3. **The reader chooses** a certificate, whether the signature is
 *    **visible** (the default since 2026-10-13: a reader who signs expects to
 *    see the signature on the page) or **invisible**, and whether it **locks
 *    the document** (`signlock.ts`; asked whether anyone else still signs,
 *    with no answer selected).
 * 4. **A visible one is configured, then placed**, before the file is named:
 *    the reader's saved visual signature is read (Phase 4's store; none is not
 *    an error), the appearance panel (`signappearance.ts`) asks what it shows
 *    with a preview the worker draws, and then the viewer's crop drag is armed
 *    for one rectangle. Cancel or Escape in the panel, or Escape or anything
 *    else taking the tool during the drag, cancels the whole signing ---
 *    nothing has been asked of the OS yet, and nothing is written. The worker
 *    draws the appearance inside the revision it signs; nothing here draws it.
 * 5. **The reader names the new file** --- `<name>-signed.pdf` beside the
 *    original. The original is never written.
 * 6. **The result is what a worker read back from the written file**, one line
 *    per signature, the new one first. Its words are `integrity.ts`'s, so a
 *    signature the reader just made is described exactly as the properties
 *    dialog would describe it --- its timestamp too, when it carries one.
 *
 * ## A timestamp, asked for in the chooser
 *
 * The chooser also asks whether to add an RFC 3161 timestamp, and from which
 * authority (`signtimestamp.ts`): one is preselected for a reader who has
 * never chosen, shown by name, and the reader's choice is remembered. The request is the backend's, made after the OS has signed. When
 * it fails, **nothing has been written**, and the reader chooses: try again,
 * sign without a timestamp, or cancel ({@link askAfterStampFailed}). The
 * backend holds the signature it already made meanwhile, so none of the three
 * asks the OS for the key again. Signing without a timestamp is only ever that
 * second, explicit answer.
 *
 * ## Long-term validation data, only with a timestamp
 *
 * Beside the timestamp, a checkbox asks whether to keep the signature
 * verifiable after the certificates expire (PAdES B-LT): the backend then
 * fetches the certificates' revocation data and adds it to the document
 * (`longterm.rs`). It can be ticked only while an authority is chosen, is
 * unticked until the reader ticks it, and is remembered like the timestamp.
 * When the data does not come, **nothing has been written**, and the reader
 * chooses again: try again, sign without it --- the timestamped signature,
 * with nothing asked of the key or the authority again --- or cancel
 * ({@link askAfterLongTermFailed}). A certificate its authority says is
 * revoked is not offered that choice: the backend refuses outright.
 */

import { isLinux } from "./keys";
import { basename } from "./paths";
import type { Integrity } from "./integrity";
import {
  WHY,
  authorityRow,
  revocationRow,
  timestampRow,
  unknownVerdict,
  whyClause,
} from "./integrity";
import type { Revocation } from "./integrity";
import type { Timestamp } from "./properties";
import type { PageId } from "./pages";
import type { SignatureImage } from "./signature";
import type { Appearance, AppearanceOptions } from "./signappearance";
import type { SignTarget } from "./signfield";
import {
  SERVERS,
  addressProblem,
  readLongTerm,
  readStampChoice,
  stampUrl,
  writeLongTerm,
  preselectedStamp,
  writeStampChoice,
  type StampChoice,
} from "./signtimestamp";
import { LOCK_ANSWERS, LOCK_NAME, LOCK_QUESTION, LOCK_UNANSWERED, lockOf } from "./signlock";
import { button, footer as buttons, option, paragraph, section } from "./dialogparts";
import { catalog } from "./i18n";
import { spoken } from "./said";

/** A verdict as a list of signatures names it; `none` is a signature nothing checked. */
type ListedVerdict = Integrity["verdict"] | "none";

/**
 * The signing's words. The American half of {@link afterSigning} is restated
 * in Rust (`words.rs`) for `tpdf sign`, and `cliwording.test.ts` holds the two
 * equal word for word. What the worker or the OS says --- why a certificate is
 * not offered, why a timestamp did not come, the dates it reads back --- is
 * shown as it arrives.
 */
const TEXT = catalog({
  "en-US": {
    locked: " The signature locks the document: no changes are permitted after it.",
    withoutCertificate:
      " To put a picture of your signature on a page without a certificate, use " +
      "“Place a signature picture, without a certificate…” — it identifies nobody and locks nothing.",
    notWritten: "Not signed: nothing was written.",
    place: "Drag a rectangle where the signature should appear. Esc cancels signing.",
    unsaved:
      "Save your changes first: a signature covers the file as it is on disk, and this " +
      "document has edits that are not in it yet.",
    issuedBy: (issuer: string): string => `Issued by ${issuer}`,
    choiceDetail: (from: string, day: string, method: string): string =>
      `${from}, expires ${day} (${method})`,
    noCertificate: "No certificate that can sign was found",
    noneLinux: (lead: string): string =>
      `${lead} on a smart card or token, or in a certificate file ` +
      "you added. Add a certificate file for signing… adds one.",
    noneStore: (lead: string): string => `${lead} in your keychain or certificate store.`,
    notOffered: (reasons: string): string => ` Found but not offered — ${reasons}.`,
    chooserIntro: "The signed document is saved as a new file; the original is not changed.",
    keyHintLinux:
      "tpdf asks for a smart card's PIN or a certificate file's password in a window of its own, " +
      "passes it to the card or the file, and keeps no copy.",
    keyHint:
      "Your operating system may ask for access to the key or for a PIN; tpdf never sees it.",
    verdict: (verdict: ListedVerdict, why: string): string => {
      switch (verdict) {
        case "none":
          return "not checked";
        case "intact":
          return "intact";
        case "weak":
          return "unchanged under SHA-1 only";
        case "altered":
          return "altered";
        case "broken":
          return "broken";
        case "unchecked":
          return `not checked (${why || "no reason given"})`;
      }
    },
    notInFile: "it is not in the file",
    notIntact: (name: string, field: string, reason: string): string =>
      `${name} was written, but reading it back did not find the new signature ` +
      `${field} intact: ${reason}. Do not rely on that copy.`,
    notCheckedAgain: (name: string, field: string, why: string): string =>
      `${name} was written. The new signature ${field} was intact when tpdf checked it ` +
      `before writing; reading the file back did not check it again, because ${why}.`,
    signedAs: (field: string, name: string): string =>
      `Signed as ${field} and saved to ${name}. Read back after writing, the signature is intact.`,
    // Each part after the first sentence starts a line of its own: the
    // message bar shows a line `Label: value` as a labelled row
    // (`messagelines.ts`), and `tpdf sign` prints the same lines. Until
    // 2026-11-13 they were joined by spaces into one paragraph.
    timestampPart: (value: string): string => `\nTimestamp: ${value}`,
    authorityPart: (value: string): string => `\nTimestamp authority: ${value}`,
    revocationPart: (value: string): string => `\nRevocation: ${value}`,
    authorityRevocationPart: (value: string): string => `\nAuthority revocation: ${value}`,
    archivePart: (listed: string): string => `\nArchive timestamp: ${listed}.`,
    earlierPart: (count: number, listed: string): string =>
      `\nEarlier signature${count === 1 ? "" : "s"}: ${listed}.`,
    neither: "The signing answered neither a signature nor a reason.",
    signDocument: "Sign document",
    certificate: "Certificate",
    appearance: "Appearance",
    visible: "Visible",
    invisible: "Invisible",
    invisibleHint: "The signature is in the file, not on a page.",
    dragHint: "You choose what it shows, with a preview, then drag a rectangle on a page.",
    fieldHint: (field: string): string =>
      `You choose what it shows, with a preview; it is drawn in the field ${field}.`,
    timestamp: "Timestamp",
    noTimestamp: "No timestamp, the time is your computer's clock",
    anotherAuthority: "Another authority…",
    stampNote:
      "A timestamp authority confirms when the signature was made. tpdf sends it a hash " +
      "of the new signature, nothing of the document, and writes nothing if no timestamp " +
      "that checks out comes back.",
    authorityAddress: "Timestamp authority address",
    longTerm: "Keep it verifiable after the certificates expire",
    longTermHint:
      "tpdf also asks the certificate authorities whether the certificates are revoked, adds " +
      "their answers to the document, and asks the timestamp authority once more for a " +
      "timestamp over the whole. Needs a timestamp.",
    cancel: "Cancel",
    sign: "Sign…",
    tryAgain: "Try again",
    stampLabel: "No timestamp",
    stampHeading: "The timestamp could not be added",
    stampHelp:
      "Nothing has been written. The signature is made; you can try the timestamp again, " +
      "or save it without a timestamp, and the key is not asked for again either way.",
    stampWithout: "Sign without a timestamp",
    longTermLabel: "No long-term validation data",
    longTermHeading: "The long-term validation data could not be added",
    longTermHelp:
      "Nothing has been written. The signature is made and timestamped; you can try again, " +
      "or save it without the long-term data — it keeps its timestamp. The key is not asked " +
      "for again either way.",
    longTermWithout: "Sign without long-term data",
  },
  "de-DE": {
    locked: " Die Signatur sperrt das Dokument: Nach ihr sind keine Änderungen erlaubt.",
    withoutCertificate:
      " Um ein Bild deiner Unterschrift ohne Zertifikat auf eine Seite zu setzen, verwende " +
      "„Unterschriftsbild ohne Zertifikat platzieren...“ — es identifiziert niemanden und sperrt nichts.",
    notWritten: "Nicht signiert: Es wurde nichts geschrieben.",
    place:
      "Ziehe ein Rechteck dort auf, wo die Signatur erscheinen soll. Esc bricht das Signieren ab.",
    unsaved:
      "Speichere zuerst deine Änderungen: Eine Signatur erfasst die Datei so, wie sie auf dem " +
      "Datenträger liegt, und dieses Dokument hat Änderungen, die noch nicht darin sind.",
    issuedBy: (issuer: string): string => `Ausgestellt von ${issuer}`,
    // The worker gives the day as YYYY-MM-DD; the window shows DD.MM.YYYY.
    choiceDetail: (from: string, day: string, method: string): string => {
      const parts = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day);
      const shown = parts ? `${parts[3]}.${parts[2]}.${parts[1]}` : day;
      return `${from}, läuft am ${shown} ab (${method})`;
    },
    noCertificate: "Es wurde kein Zertifikat gefunden, das signieren kann",
    noneLinux: (lead: string): string =>
      `${lead}, weder auf einer Smartcard oder einem Token noch in einer Zertifikatsdatei, die ` +
      "du hinzugefügt hast. „Zertifikatsdatei zum Signieren hinzufügen…“ fügt eine hinzu.",
    noneStore: (lead: string): string =>
      `${lead}, weder im Schlüsselbund noch im Zertifikatsspeicher.`,
    notOffered: (reasons: string): string => ` Gefunden, aber nicht angeboten — ${reasons}.`,
    chooserIntro:
      "Das signierte Dokument wird als neue Datei gespeichert; das Original bleibt unverändert.",
    keyHintLinux:
      "tpdf fragt in einem eigenen Fenster nach der PIN einer Smartcard oder dem Passwort einer " +
      "Zertifikatsdatei, gibt sie an die Karte oder die Datei weiter und behält keine Kopie.",
    keyHint:
      "Dein Betriebssystem fragt eventuell nach dem Zugriff auf den Schlüssel oder nach einer PIN; " +
      "tpdf bekommt sie nie zu sehen.",
    verdict: (verdict: ListedVerdict, why: string): string => {
      switch (verdict) {
        case "none":
          return "nicht geprüft";
        case "intact":
          return "intakt";
        case "weak":
          return "unverändert nur unter SHA-1";
        case "altered":
          return "verändert";
        case "broken":
          return "fehlerhaft";
        case "unchecked":
          return `nicht geprüft (${why || "kein Grund angegeben"})`;
      }
    },
    notInFile: "sie ist nicht in der Datei",
    notIntact: (name: string, field: string, reason: string): string =>
      `${name} wurde geschrieben, aber beim Zurücklesen war die neue Signatur ${field} nicht ` +
      `intakt: ${reason}. Verlass dich nicht auf diese Kopie.`,
    // "denn", not "weil": the reason is a main clause in its own words.
    notCheckedAgain: (name: string, field: string, why: string): string =>
      `${name} wurde geschrieben. Die neue Signatur ${field} war intakt, als tpdf sie vor dem ` +
      `Schreiben geprüft hat; beim Zurücklesen der Datei wurde sie nicht erneut geprüft, denn ${why}.`,
    signedAs: (field: string, name: string): string =>
      `Als ${field} signiert und in ${name} gespeichert. Beim Zurücklesen nach dem Schreiben ist ` +
      "die Signatur intakt.",
    timestampPart: (value: string): string => `\nZeitstempel: ${value}`,
    authorityPart: (value: string): string => `\nZeitstempeldienst: ${value}`,
    revocationPart: (value: string): string => `\nWiderruf: ${value}`,
    authorityRevocationPart: (value: string): string =>
      `\nWiderruf des Zeitstempeldienstes: ${value}`,
    archivePart: (listed: string): string => `\nArchivzeitstempel: ${listed}.`,
    earlierPart: (count: number, listed: string): string =>
      `\n${count === 1 ? "Frühere Signatur" : "Frühere Signaturen"}: ${listed}.`,
    neither: "Das Signieren lieferte weder eine Signatur noch einen Grund.",
    signDocument: "Dokument signieren",
    certificate: "Zertifikat",
    appearance: "Erscheinungsbild",
    visible: "Sichtbar",
    invisible: "Unsichtbar",
    invisibleHint: "Die Signatur ist in der Datei enthalten, nicht auf einer Seite sichtbar.",
    dragHint:
      "Du wählst mit einer Vorschau, was sie zeigt, und ziehst dann ein Rechteck auf einer Seite auf.",
    fieldHint: (field: string): string =>
      `Du wählst mit einer Vorschau, was sie zeigt; sie wird im Feld ${field} gezeichnet.`,
    timestamp: "Zeitstempel",
    noTimestamp: "Kein Zeitstempel, die Zeit stammt von der Uhr deines Computers",
    anotherAuthority: "Anderer Zeitstempeldienst…",
    stampNote:
      "Ein Zeitstempeldienst bestätigt, wann die Signatur erstellt wurde. tpdf sendet ihm einen " +
      "Hash der neuen Signatur, nichts vom Dokument, und schreibt nichts, wenn kein Zeitstempel " +
      "zurückkommt, der die Prüfung besteht.",
    authorityAddress: "Adresse des Zeitstempeldienstes",
    longTerm: "Nach Ablauf der Zertifikate prüfbar halten",
    longTermHint:
      "tpdf fragt außerdem die Zertifizierungsstellen, ob die Zertifikate widerrufen sind, fügt " +
      "ihre Antworten dem Dokument hinzu und bittet den Zeitstempeldienst noch einmal um einen " +
      "Zeitstempel über das Ganze. Erfordert einen Zeitstempel.",
    cancel: "Abbrechen",
    sign: "Signieren…",
    tryAgain: "Erneut versuchen",
    stampLabel: "Kein Zeitstempel",
    stampHeading: "Der Zeitstempel konnte nicht hinzugefügt werden",
    stampHelp:
      "Es wurde nichts geschrieben. Die Signatur ist erstellt; du kannst den Zeitstempel erneut " +
      "versuchen oder sie ohne Zeitstempel speichern. In beiden Fällen wird der Schlüssel nicht " +
      "erneut angefragt.",
    stampWithout: "Ohne Zeitstempel signieren",
    longTermLabel: "Keine Langzeitvalidierungsdaten",
    longTermHeading: "Die Langzeitvalidierungsdaten konnten nicht hinzugefügt werden",
    longTermHelp:
      "Es wurde nichts geschrieben. Die Signatur ist erstellt und hat einen Zeitstempel; du kannst " +
      "es erneut versuchen oder sie ohne die Langzeitdaten speichern — sie behält ihren " +
      "Zeitstempel. In beiden Fällen wird der Schlüssel nicht erneut angefragt.",
    longTermWithout: "Ohne Langzeitdaten signieren",
  },
  "tr-TR": {
    locked: " İmza belgeyi kilitliyor: sonrasında değişikliğe izin yok.",
    withoutCertificate:
      " İmzanızın resmini sertifikasız olarak sayfaya koymak için “İmza resmi yerleştir, sertifikasız…” komutunu kullanın — kimseyi tanımlamaz ve hiçbir şeyi kilitlemez.",
    notWritten: "İmzalanmadı: hiçbir şey yazılmadı.",
    place: "İmzanın görüneceği dikdörtgeni sürükleyin. Esc imzalamadan vazgeçer.",
    unsaved:
      "Önce değişiklikleri kaydedin: imza dosyanın diskteki halini kapsar ve bu belgede henüz dosyada olmayan düzenlemeler var.",
    issuedBy: (issuer) => `Veren: ${issuer}`,
    choiceDetail: (from, day, method) => `${from}, son geçerlilik: ${day} (${method})`,
    noCertificate: "İmzalayabilecek sertifika bulunamadı",
    noneLinux: (lead) =>
      `${lead}. Akıllı kart, USB imza aygıtı ya da eklediğiniz bir sertifika dosyası gerekir. “İmzalama için sertifika dosyası ekle…” komutu dosya ekler.`,
    noneStore: (lead) => `${lead} (anahtar zincirinizde ya da sertifika deponuzda).`,
    notOffered: (reasons) => ` Bulunup sunulmayanlar — ${reasons}.`,
    chooserIntro: "İmzalanan belge yeni bir dosya olarak kaydedilir; asıl dosya değişmez.",
    keyHintLinux:
      "tpdf, akıllı kartın PIN’ini ya da sertifika dosyasının parolasını kendi penceresinde sorar, karta ya da dosyaya iletir ve kopyasını tutmaz.",
    keyHint: "İşletim sisteminiz anahtara erişim izni ya da PIN isteyebilir; tpdf bunu hiç görmez.",
    verdict: (verdict, why) => {
      switch (verdict) {
        case "none":
          return "denetlenmedi";
        case "intact":
          return "sağlam";
        case "weak":
          return "yalnız SHA-1 ile değişmemiş";
        case "altered":
          return "değiştirilmiş";
        case "broken":
          return "bozuk";
        case "unchecked":
          return `denetlenmedi (${why || "neden belirtilmedi"})`;
      }
    },
    notInFile: "dosyada yok",
    notIntact: (name, field, reason) =>
      `${name} yazıldı, ancak geri okunduğunda yeni imza sağlam bulunmadı (alan: ${field}): ${reason}. Bu kopyaya güvenmeyin.`,
    notCheckedAgain: (name, field, why) =>
      `${name} yazıldı. Yeni imza yazmadan önceki denetimde sağlamdı (alan: ${field}); dosya geri okunurken yeniden denetlenmedi, çünkü ${why}.`,
    signedAs: (field, name) =>
      `İmzalandı (alan: ${field}) ve kaydedildi: ${name}. Yazdıktan sonra geri okundu; imza sağlam.`,
    timestampPart: (value) => `\nZaman damgası: ${value}`,
    authorityPart: (value) => `\nZaman damgası sunucusu: ${value}`,
    revocationPart: (value) => `\nİptal durumu: ${value}`,
    authorityRevocationPart: (value) => `\nSunucu sertifikasının iptali: ${value}`,
    archivePart: (listed) => `\nArşiv zaman damgası: ${listed}.`,
    earlierPart: (count, listed) => `\nÖnceki imza (${count}): ${listed}.`,
    neither: "İmzalama ne bir imza ne de bir neden döndürdü.",
    signDocument: "Belgeyi imzala",
    certificate: "Sertifika",
    appearance: "Görünüm",
    visible: "Görünür",
    invisible: "Görünmez",
    invisibleHint: "İmza dosyada bulunur, sayfada görünmez.",
    dragHint: "Neyi göstereceğini önizlemeyle seçer, sonra sayfada bir dikdörtgen sürüklersiniz.",
    fieldHint: (field) => `Neyi göstereceğini önizlemeyle seçersiniz; şu alana çizilir: ${field}.`,
    timestamp: "Zaman damgası",
    noTimestamp: "Zaman damgası yok, saat bilgisayarınızın saatidir",
    anotherAuthority: "Başka bir sunucu…",
    stampNote:
      "Zaman damgası sunucusu imzanın ne zaman atıldığını doğrular. tpdf ona yeni imzanın özetini gönderir, belgeden hiçbir şey göndermez ve denetimden geçen bir zaman damgası gelmezse hiçbir şey yazmaz.",
    authorityAddress: "Zaman damgası sunucusunun adresi",
    longTerm: "Sertifikaların süresi dolduktan sonra da doğrulanabilsin",
    longTermHint:
      "tpdf ayrıca sertifika kuruluşlarına sertifikaların iptal edilip edilmediğini sorar, yanıtlarını belgeye ekler ve zaman damgası sunucusundan bütün için bir zaman damgası daha ister. Zaman damgası gerektirir.",
    cancel: "Vazgeç",
    sign: "İmzala…",
    tryAgain: "Yeniden dene",
    stampLabel: "Zaman damgası yok",
    stampHeading: "Zaman damgası eklenemedi",
    stampHelp:
      "Hiçbir şey yazılmadı. İmza hazır; zaman damgasını yeniden deneyebilir ya da damgasız kaydedebilirsiniz; her iki durumda da anahtar yeniden istenmez.",
    stampWithout: "Zaman damgasız imzala",
    longTermLabel: "Uzun süreli doğrulama verisi yok",
    longTermHeading: "Uzun süreli doğrulama verisi eklenemedi",
    longTermHelp:
      "Hiçbir şey yazılmadı. İmza atıldı ve zaman damgalandı; yeniden deneyebilir ya da uzun süreli veri olmadan kaydedebilirsiniz — zaman damgası kalır. Her iki durumda da anahtar yeniden istenmez.",
    longTermWithout: "Uzun süreli veri olmadan imzala",
  },
  "de-DE-formal": {
    withoutCertificate:
      " Um ein Bild Ihrer Unterschrift ohne Zertifikat auf eine Seite zu setzen, verwenden Sie " +
      "„Unterschriftsbild ohne Zertifikat platzieren...“ — es identifiziert niemanden und sperrt nichts.",
    place:
      "Ziehen Sie ein Rechteck dort auf, wo die Signatur erscheinen soll. Esc bricht das Signieren ab.",
    unsaved:
      "Speichern Sie zuerst Ihre Änderungen: Eine Signatur erfasst die Datei so, wie sie auf dem " +
      "Datenträger liegt, und dieses Dokument hat Änderungen, die noch nicht darin sind.",
    noneLinux: (lead: string): string =>
      `${lead}, weder auf einer Smartcard oder einem Token noch in einer Zertifikatsdatei, die ` +
      "Sie hinzugefügt haben. „Zertifikatsdatei zum Signieren hinzufügen…“ fügt eine hinzu.",
    keyHint:
      "Ihr Betriebssystem fragt eventuell nach dem Zugriff auf den Schlüssel oder nach einer PIN; " +
      "tpdf bekommt sie nie zu sehen.",
    notIntact: (name: string, field: string, reason: string): string =>
      `${name} wurde geschrieben, aber beim Zurücklesen war die neue Signatur ${field} nicht ` +
      `intakt: ${reason}. Verlassen Sie sich nicht auf diese Kopie.`,
    dragHint:
      "Sie wählen mit einer Vorschau, was sie zeigt, und ziehen dann ein Rechteck auf einer Seite auf.",
    fieldHint: (field: string): string =>
      `Sie wählen mit einer Vorschau, was sie zeigt; sie wird im Feld ${field} gezeichnet.`,
    noTimestamp: "Kein Zeitstempel, die Zeit stammt von der Uhr Ihres Computers",
    stampHelp:
      "Es wurde nichts geschrieben. Die Signatur ist erstellt; Sie können den Zeitstempel erneut " +
      "versuchen oder sie ohne Zeitstempel speichern. In beiden Fällen wird der Schlüssel nicht " +
      "erneut angefragt.",
    longTermHelp:
      "Es wurde nichts geschrieben. Die Signatur ist erstellt und hat einen Zeitstempel; Sie können " +
      "es erneut versuchen oder sie ohne die Langzeitdaten speichern — sie behält ihren " +
      "Zeitstempel. In beiden Fällen wird der Schlüssel nicht erneut angefragt.",
  },
});

/** A certificate the chooser may offer. Mirrors `sign_cms::Choice`. */
export interface Choice {
  /** What goes back to `sign_document` when it is picked. */
  id: string;
  subject: string;
  issuer: string;
  /** `YYYY-MM-DD HH:MM:SS UTC`. */
  expires: string;
  /** `RSA 3072`, `ECDSA P-256`. */
  method: string;
}

/** A certificate with a key that is not offered. Mirrors `sign_cms::Skipped`. */
interface Skipped {
  subject: string;
  /** A clause: "it has expired". */
  why: string;
}

/** What `sign_identities` answers. Mirrors `sign_cms::Choices`. */
export interface Choices {
  usable: Choice[];
  skipped: Skipped[];
}

/** One signature in the written file. Mirrors `sign_cms::Checked`. */
interface Checked {
  field: string;
  integrity: Integrity | null;
  ours: boolean;
  /** Its timestamp as the worker read it back, or `null` for none. */
  timestamp?: Timestamp | null;
  /** The signer's revocation, as the file's own data says: `good` after long-term data. */
  revocation?: Revocation | null;
  /** The archive timestamp a long-term signing writes after the signature (PAdES B-LTA). */
  archive?: boolean;
  /** The level its lock leaves the document at; 1 is *no changes*. Mirrors `Checked::lock`. */
  lock?: number;
}

/** What `sign_document` answers. Mirrors `sign_cms::Signed`. */
export interface Signed {
  path: string;
  field: string;
  signatures: Checked[];
}

/**
 * A signing whose timestamp, or whose long-term data, did not come. Mirrors
 * `commands::sign::Unstamped`.
 */
interface Unstamped {
  /** Why, as a sentence. */
  why: string;
  /** The signature the backend holds, for `sign_resume` and `sign_discard`. */
  pending: number;
  /** Which did not come: the timestamp, or the long-term data after it. */
  stage?: "timestamp" | "long_term";
}

/**
 * What signing has done in this process. Mirrors `commands::sign::SignRecord`;
 * read by the checks build's signing phase alone, never by the window.
 */
export interface SignRecord {
  /** How many times the OS was asked to sign with a key. */
  key_requests: number;
  /** What the held signature is waiting for, or `null` when none is held. */
  held: "timestamp" | "long_term" | null;
}

/**
 * What `sign_document` and `sign_resume` answer. Mirrors `commands::sign::Signing`:
 * exactly one half is set --- written and read back, or a timestamp that did not
 * come, with nothing written and the made signature held.
 */
export interface SignOutcome {
  signed: Signed | null;
  unstamped: Unstamped | null;
}

/**
 * What the chooser answers: the certificate, whether the signature shows, and
 * the timestamp authority to ask --- `null` for none, which asks nobody.
 */
export interface Chosen {
  identity: string;
  visible: boolean;
  timestamp: string | null;
  /** Long-term validation data as well; only ever with a timestamp. */
  longTerm?: boolean;
  /** Whether the signature locks the document against any later change. */
  lock?: boolean;
}

/** What the reader chose after a timestamp, or the long-term data, did not come. */
type AfterStamp = "retry" | "without" | null;

/**
 * What the sentence after signing adds for a signature that read back as
 * locking the document. `words::LOCKED`, word for word.
 */
export const LOCKED = TEXT().locked;

/**
 * Where a reader with no certificate is sent: the picture of a signature that
 * needs none, by the name its command has.
 */
export const WITHOUT_CERTIFICATE = TEXT().withoutCertificate;

/** What is said when the reader cancels after a timestamp did not come. */
export const NOT_WRITTEN = TEXT().notWritten;

/** Where a visible signature goes. Mirrors `commands::sign::Placement`. */
export interface Placement {
  /** The page's id, as every page command carries it. */
  page: PageId;
  /** `left, top, right, bottom` in points, in the page's display space. */
  rect: [number, number, number, number];
  /** The image the reader chose, or `null` for words alone. */
  image: SignatureImage | null;
  /** Which lines are drawn, and the reason and location. */
  options: AppearanceOptions;
}

/**
 * What the reader is told while the placement is armed.
 *
 * Said in the message area as well as the status line's short label, because
 * the chooser that asked for it has just closed and nothing else on screen says
 * the next drag is a signature.
 *
 * @public `App.svelte` reads it through `import * as signing`, which knip cannot follow.
 */
export const PLACE = TEXT().place;

/** The refusal for a document with edits nobody has saved. */
export const UNSAVED = TEXT().unsaved;

/** The name the save panel suggests: `report.pdf` becomes `report-signed.pdf`. */
export function signedName(openPath: string): string {
  const stem = openPath.replace(/\.pdf$/i, "");
  return `${stem}-signed.pdf`;
}

/** The date part of an expiry, which is all a chooser needs to show. */
function day(expires: string): string {
  return expires.split(" ")[0] ?? expires;
}

/**
 * The smaller line under a certificate in the chooser: from whom, until when,
 * and how. Display names alone cannot establish self-signing.
 */
export function choiceDetail(choice: Choice): string {
  const said = TEXT();
  const from = said.issuedBy(choice.issuer);
  return said.choiceDetail(from, day(choice.expires), choice.method);
}

/**
 * How {@link nothingToChoose} begins on every platform, whatever was skipped.
 * Exported for `fieldcheck.ts`, which has to tell this answer from any other
 * failure that mentions a certificate.
 */
export const NO_CERTIFICATE = TEXT().noCertificate;

/**
 * What to say when there is nothing to choose from.
 *
 * Names what *was* found, when anything was: a reader whose card holds only an
 * expired certificate is otherwise told they have none, and goes looking for
 * the wrong problem.
 */
export function nothingToChoose(choices: Choices, linux = isLinux()): string {
  // Linux has no keychain or certificate store: a smart card is read through
  // PKCS#11 and a certificate file is added to tpdf (`certfiles.rs`).
  const none = linux ? TEXT().noneLinux(NO_CERTIFICATE) : TEXT().noneStore(NO_CERTIFICATE);
  if (choices.skipped.length === 0) return none + WITHOUT_CERTIFICATE;
  // Each reason is the backend's clause (`sign_cms::Skipped`), as it came.
  const reasons = choices.skipped.map((s) => `${s.subject}: ${spoken(s.why)}`).join("; ");
  return `${none}${TEXT().notOffered(reasons)}${WITHOUT_CERTIFICATE}`;
}

/** The chooser's line under its heading. */
export const CHOOSER_INTRO = TEXT().chooserIntro;

/**
 * The line under the certificates: who asks for the PIN. On macOS and Windows
 * the system does and tpdf never sees it; on Linux there is no such service,
 * so tpdf asks in a window of its own and hands the answer to the card or the
 * certificate file (`pin_prompt.rs`).
 */
export function keyHint(linux = isLinux()): string {
  return linux ? TEXT().keyHintLinux : TEXT().keyHint;
}

/**
 * A verdict in a few words, for a list of signatures.
 *
 * The verdict and its reason arrive as JSON, so either can be a value a newer
 * backend added: both are asked about first (`integrity.ts`, `isKnown`), and an
 * unknown one is said to be unknown rather than passed on as `undefined`.
 */
function verdict(integrity: Integrity | null): string {
  if (!integrity) return TEXT().verdict("none", "");
  const unknown = unknownVerdict(integrity.verdict);
  if (unknown !== null) return unknown;
  return TEXT().verdict(integrity.verdict, whyClause(integrity.why));
}

/**
 * The sentence after signing, from what a worker read back.
 *
 * Leads with the new signature and says where the file went; then every
 * earlier signature, because keeping those intact is the half of signing a
 * reader cannot see and most needs to be told. The new signature not being
 * intact is stated first and plainly --- it should not happen, since the app
 * refuses to write one its own check would not call intact, and a sentence that
 * buried it would be the reassuring branch.
 *
 * **One verdict is neither**: a new signature the read-back did not check
 * because the document's signatures together are past the hashing budget,
 * which is spent in the order the fields are listed and reaches the new one
 * last. The copy is not a failed one --- the signature was found intact over
 * the bytes that were then written --- and it was not read back intact
 * either, so the sentence says which check happened and which did not. Until
 * 2026-10-09 this was the failure above, said of a correct copy.
 */
export function afterSigning(signed: Signed): string {
  const name = basename(signed.path);
  const ours = signed.signatures.find((s) => s.ours);
  const earlier = signed.signatures.filter((s) => !s.ours && !s.archive);
  const archives = signed.signatures.filter((s) => s.archive);
  const unchecked = ours?.integrity?.verdict === "unchecked" && ours.integrity.why === "budget";
  const said = TEXT();
  if (!ours || (ours.integrity?.verdict !== "intact" && !unchecked)) {
    return said.notIntact(name, signed.field, ours ? verdict(ours.integrity) : said.notInFile);
  }
  let text = unchecked
    ? said.notCheckedAgain(name, signed.field, WHY.budget)
    : said.signedAs(signed.field, name);
  // The lock, as read back and only beside an intact verdict: a signature not
  // checked again was not held to its lock either (`sign_finish::read_back`).
  if (ours.lock === 1 && !unchecked) text += LOCKED;
  // The timestamp is said of a signature read back intact: for one not
  // checked again there is no reading of it to report. (Its revocation rows
  // need no such rule: a standing is only ever beside an intact verdict.)
  //
  // The authority's standing too: over plain HTTP a token from an authority
  // other than the one asked can arrive and check out, and it must not read
  // like the one the reader chose (`docs/THREAT-MODEL.md` §T10).
  const stamp = unchecked ? null : ours.timestamp;
  if (stamp) {
    const by = stamp.authority?.subject_cn || stamp.authority?.subject || "";
    text += said.timestampPart(timestampRow(stamp.when, by, stamp.integrity, false).value);
    const authority = authorityRow(stamp.trust, stamp.authority?.from, stamp.authority?.until);
    if (authority) text += said.authorityPart(authority.value);
  }
  // Long-term data: said only when the file's own data answers `good`, which
  // is what a signing that added it must read back as. A signing that added
  // none reads `none`, and says nothing more than it did before.
  if (ours.revocation?.standing === "good") {
    const signer = revocationRow(ours.revocation);
    if (signer) text += said.revocationPart(signer.value);
    const authority = revocationRow(stamp?.revocation ?? null, true);
    if (authority && stamp?.revocation?.standing === "good") {
      text += said.authorityRevocationPart(authority.value);
    }
  }
  // The archive timestamp a long-term signing adds after the signature: named
  // apart, because it is neither earlier nor a signature anybody made.
  if (archives.length > 0) {
    const listed = archives.map((s) => `${s.field} ${verdict(s.integrity)}`).join(", ");
    text += said.archivePart(listed);
  }
  if (earlier.length > 0) {
    const listed = earlier.map((s) => `${s.field} ${verdict(s.integrity)}`).join(", ");
    text += said.earlierPart(earlier.length, listed);
  }
  return text;
}

/** Green means read back intact, including signatures already in the file. */
export function succeeded(signed: Signed): boolean {
  return (
    signed.signatures.some((s) => s.ours) &&
    signed.signatures.every((s) => s.integrity?.verdict === "intact")
  );
}

/** What {@link signDocument} needs from the shell. */
export interface SigningShell {
  /**
   * Commits whatever the reader is still typing --- a form answer with the
   * caret in it, a note in its box --- and waits for the edit that makes.
   * Rejects when a draft cannot be committed.
   */
  settle(): Promise<void>;
  /** Whether the document has edits that are not in the file. Asked after {@link settle}. */
  dirty(): boolean;
  /** The file the document was opened from. */
  openPath: string;
  /** `sign_identities`. */
  list(): Promise<Choices>;
  /**
   * The chooser: the certificate and the appearance, or `null` for Cancel.
   * `field` is the signature field being signed, when there is one.
   */
  choose(choices: Choice[], field: string | null): Promise<Chosen | null>;
  /** The reader's saved visual signature, or `null` when there is none. */
  savedImage(): Promise<SignatureImage | null>;
  /** The appearance panel for `identity`: the choices, or `null` for Cancel. */
  appearance(identity: string, saved: SignatureImage | null): Promise<Appearance | null>;
  /** Arms the placement: where the reader dragged, or `null` for Escape. */
  place(): Promise<{ page: PageId; rect: [number, number, number, number] } | null>;
  /** The selected path and permission to replace it, or `null` for Cancel. */
  saveAs(suggested: string): Promise<{ path: string; replace: boolean } | null>;
  /**
   * `sign_document`, with `null` for an invisible signature and `null` for no
   * timestamp, whether to add long-term validation data, and whether the
   * signature locks the document.
   */
  sign(
    identity: string,
    path: string,
    placement: Placement | null,
    timestamp: string | null,
    longTerm: boolean,
    field: string | null,
    lock: boolean,
    replace: boolean,
  ): Promise<SignOutcome>;
  /** The question after a timestamp did not come, with the reason. */
  stampFailed(why: string): Promise<AfterStamp>;
  /** The question after the long-term data did not come, with the reason. */
  longTermFailed(why: string): Promise<AfterStamp>;
  /**
   * `sign_resume`: the held signature, stamped by `timestamp` or, for `null`,
   * not --- and, with `longTerm`, its long-term data gathered again.
   */
  resume(pending: number, timestamp: string | null, longTerm: boolean): Promise<SignOutcome>;
  /** `sign_discard`: the held signature is dropped, and nothing is written. */
  discard(pending: number): Promise<void>;
  completed?(signed: Signed): void;
}

/**
 * The whole sequence, in the module note's order.
 *
 * Answers the sentence to show, or `null` when the reader cancelled --- which
 * is an answer and not an event worth a message. A refusal from the backend is
 * thrown on, for the caller to show as it shows every other.
 *
 * With `field`, an empty signature field of the document, the signature goes
 * into that field: a visible one is drawn in the field's rectangle, so nothing
 * is dragged, and an invisible one is written into it all the same.
 */
export async function signDocument(
  shell: SigningShell,
  field: SignTarget | null = null,
): Promise<string | null> {
  // Before `dirty` is read, and that order is the point. What is signed is
  // the file on disk, and a form answer commits only when its control loses
  // the keyboard: read first, the document says it is saved while the answer
  // is on screen, the chooser's dialog then takes the keyboard, and the commit
  // that makes is refused because a document task is running. The copy would
  // be signed without the answer and reported intact.
  await shell.settle();
  if (shell.dirty()) return UNSAVED;
  const choices = await shell.list();
  if (choices.usable.length === 0) return nothingToChoose(choices);
  const chosen = await shell.choose(choices.usable, field?.name ?? null);
  if (chosen === null) return null;
  let placement: Placement | null = null;
  if (chosen.visible) {
    // The saved image before the panel, so a store that cannot be read says so
    // before the reader has chosen anything.
    const saved = await shell.savedImage();
    const appearance = await shell.appearance(chosen.identity, saved);
    if (appearance === null) return null;
    const placed = field ? { page: field.page, rect: field.rect } : await shell.place();
    if (placed === null) return null;
    placement = { ...placed, image: appearance.image, options: appearance.options };
  }
  const target = await shell.saveAs(signedName(shell.openPath));
  if (!target) return null;
  // Long-term data only ever with a timestamp: the backend refuses it without
  // one, and this never asks.
  const longTerm = chosen.longTerm === true && chosen.timestamp !== null;
  let outcome = await shell.sign(
    chosen.identity,
    target.path,
    placement,
    chosen.timestamp,
    longTerm,
    field?.name ?? null,
    chosen.lock === true,
    target.replace,
  );
  // A timestamp or long-term data that did not come: nothing is written until
  // the reader says what to do, and signing without either is only ever that
  // answer.
  while (outcome.unstamped) {
    const { why, pending, stage } = outcome.unstamped;
    const afterLongTerm = stage === "long_term";
    const next = afterLongTerm ? await shell.longTermFailed(why) : await shell.stampFailed(why);
    if (next === null) {
      await shell.discard(pending);
      return NOT_WRITTEN;
    }
    outcome = afterLongTerm
      ? // The timestamp is already in the held signature; only the data is asked again.
        await shell.resume(pending, chosen.timestamp, next === "retry")
      : await shell.resume(
          pending,
          next === "retry" ? chosen.timestamp : null,
          next === "retry" && longTerm,
        );
  }
  if (!outcome.signed) throw new Error(TEXT().neither);
  shell.completed?.(outcome.signed);
  return afterSigning(outcome.signed);
}

/**
 * The chooser: one radio button per certificate, the first selected; the
 * appearance, visible selected; the timestamp, as the reader last chose it,
 * with one authority preselected for a reader who has never chosen
 * (`signtimestamp.ts`); and whether anyone else still has to sign, which
 * decides the lock, with no answer selected until the reader gives one
 * (`signlock.ts`).
 *
 * A modal on the same surface as the signed-save warning. Built from
 * `textContent` only, since a certificate's subject is somebody else's text.
 */
export function askIdentity(
  choices: Choice[],
  storage?: () => Pick<Storage, "getItem" | "setItem">,
  field: string | null = null,
  hidden = false,
): Promise<Chosen | null> {
  const previous = document.activeElement as HTMLElement | null;
  const dialog = document.createElement("dialog");
  // Its look is `dialog.css`: four sections, each a small label over its
  // controls, every explanation a smaller grey line under what it explains.
  // Until 2026-10-16 each option was one sentence, "option — explanation",
  // all at one size and colour, and the reader saw a wall of wrapped text.
  dialog.className = "sign-identity-dialog tpdf-dialog";
  const said = TEXT();
  dialog.setAttribute("aria-label", said.signDocument);
  const heading = document.createElement("h2");
  heading.textContent = said.signDocument;
  const intro = paragraph("tpdf-dialog-intro", CHOOSER_INTRO);

  const certificates = section(said.certificate);
  const list = document.createElement("div");
  list.setAttribute("role", "radiogroup");
  list.setAttribute("aria-label", said.certificate);
  list.className = "tpdf-dialog-stack";
  const radios = choices.map((choice, at) => {
    const radio = document.createElement("input");
    radio.type = "radio";
    radio.name = "sign-identity";
    radio.value = choice.id;
    radio.checked = at === 0;
    list.append(option(radio, choice.subject, choiceDetail(choice)));
    return radio;
  });
  certificates.append(list, paragraph("tpdf-dialog-hint", keyHint()));

  // The appearance: visible first and selected. Until 2026-10-13 invisible
  // was, as what signing did before there was a choice; a reader who signs
  // expects to see the signature on the page, and one who does not is one
  // click from the other.
  const appearanceSection = section(said.appearance);
  const shows = document.createElement("div");
  shows.setAttribute("role", "radiogroup");
  shows.setAttribute("aria-label", said.appearance);
  shows.className = "tpdf-segmented";
  const appearance = (value: string, text: string, checked: boolean) => {
    const radio = document.createElement("input");
    radio.type = "radio";
    radio.name = "sign-appearance";
    radio.value = value;
    radio.checked = checked;
    const label = document.createElement("label");
    const words = document.createElement("span");
    words.textContent = text;
    label.append(radio, words);
    shows.append(label);
    return radio;
  };
  const visible = appearance("visible", said.visible, !hidden);
  const invisible = appearance("invisible", said.invisible, hidden);
  visible.disabled = hidden;
  // In a signature field the field is where it shows and nothing is dragged.
  const appearanceHint = paragraph("tpdf-dialog-hint", "");
  const hintId = "sign-appearance-hint";
  appearanceHint.setAttribute("id", hintId);
  visible.setAttribute("aria-describedby", hintId);
  invisible.setAttribute("aria-describedby", hintId);
  const syncAppearance = () => {
    appearanceHint.textContent = invisible.checked
      ? said.invisibleHint
      : field === null
        ? said.dragHint
        : said.fieldHint(field);
  };
  for (const radio of [visible, invisible]) radio.addEventListener("change", syncAppearance);
  syncAppearance();
  appearanceSection.append(shows, appearanceHint);

  // The timestamp: as last chosen. A reader who has never chosen sees one
  // authority selected, by name, under a note saying what is sent to it;
  // nothing is asked of it until they press Sign. A list rather than a radio
  // per authority, which was five rows for one setting.
  const remembered = readStampChoice(storage, undefined, preselectedStamp);
  const stamps = section(said.timestamp);
  const stampList = document.createElement("select");
  stampList.name = "sign-timestamp";
  stampList.setAttribute("aria-label", said.timestamp);
  const entry = (value: string, text: string) => {
    const one = document.createElement("option");
    one.value = value;
    one.textContent = text;
    stampList.append(one);
  };
  entry("none", said.noTimestamp);
  for (const server of SERVERS) entry(server.name, server.label);
  entry("other", said.anotherAuthority);
  // After the entries exist: a list's value names one of its entries.
  stampList.value = remembered.server;
  const stampNote = paragraph("tpdf-dialog-hint", said.stampNote);
  // The address, shown only while *another authority* is chosen, with the
  // line that says what is wrong with it.
  const other = document.createElement("div");
  other.className = "tpdf-dialog-stack";
  const otherUrl = document.createElement("input");
  otherUrl.type = "url";
  otherUrl.value = remembered.url;
  otherUrl.placeholder = "https://";
  otherUrl.setAttribute("aria-label", said.authorityAddress);
  const problem = document.createElement("p");
  problem.setAttribute("role", "alert");
  other.append(otherUrl, problem);
  // Long-term data: a checkbox, ticked only as the reader last left it, and
  // only while an authority is chosen --- it rests on the timestamp.
  const longTerm = document.createElement("input");
  longTerm.type = "checkbox";
  longTerm.name = "sign-long-term";
  longTerm.checked = readLongTerm(storage);
  const longTermLabel = option(longTerm, said.longTerm, said.longTermHint);
  const syncStamp = () => {
    longTerm.disabled = stampList.value === "none";
    other.hidden = stampList.value !== "other";
  };
  stampList.addEventListener("change", syncStamp);
  syncStamp();
  stamps.append(stampList, other, stampNote, longTermLabel);

  // The lock, asked about the people: nothing selected, and not remembered
  // (`signlock.ts`).
  const locks = section(LOCK_QUESTION, true);
  locks.setAttribute("role", "radiogroup");
  locks.setAttribute("aria-label", LOCK_QUESTION);
  const lockRadios = LOCK_ANSWERS.map((answer) => {
    const radio = document.createElement("input");
    radio.type = "radio";
    radio.name = LOCK_NAME;
    radio.value = answer.value;
    radio.checked = false;
    locks.append(option(radio, answer.text, answer.hint));
    return radio;
  });
  const unanswered = document.createElement("p");
  unanswered.setAttribute("role", "alert");
  locks.append(unanswered);
  const cancel = button(said.cancel);
  const next = button(said.sign, true);
  dialog.append(
    heading,
    intro,
    certificates,
    appearanceSection,
    stamps,
    locks,
    buttons(cancel, next),
  );
  document.body.append(dialog);
  return new Promise((resolve) => {
    let settled = false;
    const finish = (chosen: Chosen | null) => {
      if (settled) return;
      settled = true;
      dialog.close();
      dialog.remove();
      previous?.focus();
      resolve(chosen);
    };
    cancel.addEventListener("click", () => finish(null));
    next.addEventListener("click", () => {
      const identity = radios.find((radio) => radio.checked)?.value;
      if (identity === undefined) return finish(null);
      // No answer to the lock question holds the chooser open: a lock nobody
      // chose is what the question replaced.
      const lock = lockOf(lockRadios.find((radio) => radio.checked)?.value);
      if (lock === null) {
        unanswered.textContent = LOCK_UNANSWERED;
        return;
      }
      // Answered now, so the line asking for it goes: left standing, it read
      // beside the timestamp address's alert below as a second thing still
      // wrong.
      unanswered.textContent = "";
      const chosenStamp: StampChoice = {
        server: stampList.value || "none",
        url: otherUrl.value,
      };
      // *Other* with an address tpdf would not ask holds the chooser open: a
      // typo must not turn into a signing with no timestamp.
      if (chosenStamp.server === "other") {
        const wrong = addressProblem(chosenStamp.url);
        if (wrong !== null) {
          problem.textContent = wrong;
          return;
        }
      }
      writeStampChoice(chosenStamp, storage);
      writeLongTerm(longTerm.checked, storage);
      const timestamp = stampUrl(chosenStamp);
      finish({
        identity,
        visible: visible.checked,
        timestamp,
        longTerm: longTerm.checked && timestamp !== null,
        lock,
      });
    });
    dialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      finish(null);
    });
    dialog.addEventListener("close", () => finish(null));
    dialog.addEventListener("keydown", (event) => event.stopPropagation());
    dialog.showModal();
    radios[0]?.focus();
  });
}

/**
 * The question after a timestamp did not come: try again, sign without one, or
 * cancel. **Nothing has been written**, and the dialog says so --- and the
 * signature already made is what either of the first two writes, so the OS is
 * not asked again. Cancel is the default, and Escape is Cancel: a reader who
 * reads nothing gets no file rather than a signature without the timestamp
 * they asked for.
 *
 * @public Called from `App.svelte` as `signing.askAfterStampFailed`.
 */
export function askAfterStampFailed(why: string): Promise<AfterStamp> {
  const said = TEXT();
  return askAfter({
    className: "sign-timestamp-dialog",
    label: said.stampLabel,
    heading: said.stampHeading,
    why,
    help: said.stampHelp,
    without: said.stampWithout,
  });
}

/**
 * The question after the long-term data did not come: try again, sign without
 * it, or cancel --- {@link askAfterStampFailed}'s question one step later.
 * Without it, the signature keeps its timestamp; neither the key nor the
 * authority is asked again. Cancel is the default, and Escape is Cancel.
 *
 * @public Called from `App.svelte` as `signing.askAfterLongTermFailed`.
 */
export function askAfterLongTermFailed(why: string): Promise<AfterStamp> {
  const said = TEXT();
  return askAfter({
    className: "sign-long-term-dialog",
    label: said.longTermLabel,
    heading: said.longTermHeading,
    why,
    help: said.longTermHelp,
    without: said.longTermWithout,
  });
}

/** What {@link askAfter} shows. */
interface AfterQuestion {
  className: string;
  label: string;
  heading: string;
  why: string;
  help: string;
  without: string;
}

/** The dialog both questions are: the reason, then Cancel, without, or Try again. */
function askAfter(question: AfterQuestion): Promise<AfterStamp> {
  const previous = document.activeElement as HTMLElement | null;
  const dialog = document.createElement("dialog");
  dialog.className = `${question.className} tpdf-dialog`;
  dialog.setAttribute("aria-label", question.label);
  const heading = document.createElement("h2");
  heading.textContent = question.heading;
  // The reason is the backend's sentence, as it came.
  const reason = paragraph("", `${spoken(question.why)}.`);
  const help = paragraph("tpdf-dialog-intro", question.help);
  const cancel = button(TEXT().cancel);
  const without = button(question.without);
  // Try again is the one drawn as the dialog's work; Cancel keeps the focus,
  // so Enter on a dialog nobody read still writes nothing.
  const retry = button(TEXT().tryAgain, true);
  dialog.append(heading, reason, help, buttons(cancel, without, retry));
  document.body.append(dialog);
  return new Promise((resolve) => {
    let settled = false;
    const finish = (answer: AfterStamp) => {
      if (settled) return;
      settled = true;
      dialog.close();
      dialog.remove();
      previous?.focus();
      resolve(answer);
    };
    cancel.addEventListener("click", () => finish(null));
    without.addEventListener("click", () => finish("without"));
    retry.addEventListener("click", () => finish("retry"));
    dialog.addEventListener("cancel", (event) => {
      event.preventDefault();
      finish(null);
    });
    dialog.addEventListener("close", () => finish(null));
    dialog.addEventListener("keydown", (event) => event.stopPropagation());
    dialog.showModal();
    cancel.focus();
  });
}
