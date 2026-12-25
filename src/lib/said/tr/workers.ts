/** Workers, rendering, printing and text recognition: `workers.rs`,
 * `worker_child.rs`, `worker.rs`, `worker_shm.rs`, `render.rs`,
 * `sandbox_win.rs`, `print.rs`, `print_win.rs`, `print_linux.rs`,
 * `print_macos.rs`, `print_layout.rs`, `printers_win.rs`, `commands/print.rs`,
 * `ocr.rs`, `ocr_worker.rs`, `ocr_tesseract.rs`, `ocr_gate.rs`,
 * `ocr_windows.rs`, `ocr_vision.rs` and `commands/ocr.rs`. */

import type { Wording } from "../de";

/** `ocr_layer::pages_named`'s `page 2` / `pages 2, 5 and 3 more`, in Turkish. */
function pagesNamed(english: string): string {
  return english.replace(/^pages? /, "sayfa ").replace(/ and (\d+) more$/, " ve $1 sayfa daha");
}

/** `ocr::Script` names, joined by `listed` with " and ", in Turkish. */
const SCRIPTS: Record<string, string> = {
  Latin: "Latin",
  Greek: "Yunan",
  Cyrillic: "Kiril",
  Hebrew: "İbrani",
  Arabic: "Arap",
  Devanagari: "Devanagari",
  Thai: "Tay",
  Korean: "Kore",
  hiragana: "hiragana",
  katakana: "katakana",
  "Chinese characters": "Çin karakterleri",
  "digits and punctuation": "rakamlar ve noktalama işaretleri",
};

function scripts(english: string): string {
  if (english in SCRIPTS) return SCRIPTS[english]!;
  return english
    .split(" and ")
    .map((name) => SCRIPTS[name] ?? name.replace(/^the script at /, "şu konumdaki yazı: "))
    .join(" ve ");
}

export default {
  // workers.rs
  "{OUTLIVED_MARK}: it was {mapped} bytes when it was opened and is {backing} now, so the part of the document past that point is gone. Open it again to read the new file.":
    (a) =>
      `Bu dosya açıkken diskte değiştirildi: açıldığında ${a.mapped} bayttı, şimdi ${a.backing} bayt. Bu yüzden belgenin o noktadan sonraki bölümü artık yok. Yeni dosyayı okumak için yeniden açın.`,
  "a replacement worker could not unlock the document: {e}":
    "yedek arka plan işlemi belgenin kilidini açamadı: {e}",
  "{error} --- the request exceeded its deadline": "{error} — istek süre sınırını aştı",
  "{path:?} is empty": "{path} boş",
  "{e} --- the document did not open within the deadline":
    "{e} — belge süre sınırı içinde açılmadı",
  // worker_child.rs
  "tpdf could not load its PDF engine. Reinstalling should fix it. ({e})":
    "tpdf PDF motorunu yükleyemedi. Yeniden kurmak sorunu gidermelidir. ({e})",
  "That password did not open this document.": "Bu parola belgeyi açmadı.",
  // worker.rs and sandbox_win.rs: what became of a worker
  "still running": "hâlâ çalışıyor",
  "killed by signal {signal}": "{signal} numaralı sinyalle sonlandırıldı",
  "exited with code {code}": "{code} koduyla kapandı",
  "exited with {how}": "şu durumla kapandı: {how}",
  "killed by its parent": "onu başlatan işlem tarafından sonlandırıldı",
  "could not be waited on: {e}": "bitmesi beklenemedi: {e}",
  "spawn failed: {e}": "işlem başlatılamadı: {e}",
  "worker stopped answering ({why})": "arka plan işlemi yanıt vermeyi kesti ({why})",
  // worker_shm.rs
  "could not open {path:?}: {e}": "{path} açılamadı: {e}",
  "could not stat {path:?}: {e}": "dosya bilgisi alınamadı: {path}: {e}",
  "could not map {path:?}: {e}": "{path} belleğe eşlenemedi: {e}",
  // render.rs
  "document {doc} has been closed": "{doc} numaralı belge kapatılmış",
  "no such document: {doc}": "böyle bir belge yok: {doc}",
  "the render service has stopped": "görüntüleme hizmeti durdu",
  "render failed with Pdfium status {status}":
    "görüntüleme başarısız oldu (PDFium durumu: {status})",
  "text preview was cancelled": "metin önizlemesinden vazgeçildi",
  "the preview could not be drawn: {reason}": "önizleme çizilemedi: {reason}",
  "the preview was cancelled": "önizlemeden vazgeçildi",
  "the drawing was abandoned": "çizim işleminden vazgeçildi",
  "A print job can select at most 100,000 pages.":
    "Bir yazdırma işinde en çok 100.000 sayfa seçilebilir.",
  "A poster print job can contain at most 100,000 sides.":
    "Poster yazdırma işi en çok 100.000 yüz içerebilir.",
  // print.rs
  "This encrypted document requires a password to open. tpdf cannot print it.":
    "Bu şifreli belgeyi açmak için parola gerekiyor. tpdf onu yazdıramıyor.",
  "This document is encrypted. Only the whole, unchanged document can be printed.":
    "Bu belge şifreli. Yalnız belgenin tamamı, değiştirilmeden yazdırılabilir.",
  "the print job has {found} pages, not the {expected} asked for":
    "yazdırma işindeki sayfa sayısı {found}, istenen ise {expected}",
  "the print job came out empty": "yazdırma işi boş çıktı",
  "pages {first} to {last} run backwards": "{first} - {last} sayfa aralığı ters yönde",
  "there is no page 0 to print from": "yazdırılacak 0 numaralı bir sayfa yok",
  "page {last} is not in this job, which has {count}":
    "{last}. sayfa bu yazdırma işinde yok; işteki sayfa sayısı: {count}",
  "No page has reached the printer": "Yazıcıya hiç sayfa ulaşmadı",
  "1 page reached the printer, and none since":
    "Yazıcıya 1 sayfa ulaştı, ardından başka sayfa gelmedi",
  "{many} pages reached the printer, and none since":
    "Yazıcıya {many} sayfa ulaştı, ardından başka sayfa gelmedi",
  "{sent} for a minute. The print queue may be stuck: open Settings, Printers & scanners, choose the printer and open its print queue. If the queue starts again, the rest will print.":
    "{sent}. Bir dakikadır durum değişmedi. Yazdırma kuyruğu takılmış olabilir: Ayarlar’ı, ardından Yazıcılar ve tarayıcılar bölümünü açın, yazıcıyı seçip yazdırma kuyruğunu açın. Kuyruk yeniden çalışırsa kalan sayfalar yazdırılır.",
  "this document has a page tpdf made, which a page range cannot name":
    "bu belgede tpdf’in oluşturduğu bir sayfa var; sayfa aralığı bu sayfayı belirtemez",
  "no pages selected": "sayfa seçilmedi",
  "page {page} is not in this document, which has {count}":
    "{page}. sayfa bu belgede yok; belgedeki sayfa sayısı: {count}",
  // print_win.rs
  "the OS parser could not read the print job":
    "işletim sisteminin ayrıştırıcısı yazdırma işini okuyamadı",
  "a page {width} pixels wide is too wide to print":
    "{width} piksel genişliğindeki sayfa yazdırmak için çok geniş",
  "a {width}x{height} page is too large to print":
    "{width}x{height} boyutundaki sayfa yazdırmak için çok büyük",
  "page too wide": "sayfa çok geniş",
  "page too tall": "sayfa çok yüksek",
  "band too tall": "bant çok yüksek",
  "the worker could not open the print job: {why}":
    "arka plan işlemi yazdırma işini açamadı: {why}",
  "the worker returned incomplete page sizes": "arka plan işlemi sayfa boyutlarını eksik döndürdü",
  "sheet {index} is not in this job, which has {count}":
    "{index} numaralı yaprak bu işte yok; işteki yaprak sayısı: {count}",
  "this print job has no pages in it": "bu yazdırma işinde sayfa yok",
  "the print dialog failed: CDERR {code:#06x}": "yazdırma penceresi açılamadı: CDERR {code}",
  // print_linux.rs
  "GTK would not make a print dialog": "GTK yazdırma penceresi oluşturmadı",
  "no printer was chosen": "yazıcı seçilmedi",
  "the printer {name:?} cannot take a PDF, and tpdf prints only the PDF itself":
    "{name} yazıcısı PDF alamıyor; tpdf yalnız PDF dosyasının kendisini yazdırır",
  "GTK would not make a print job": "GTK yazdırma işi oluşturmadı",
  "GTK would not take the print job: {why}": "GTK yazdırma işini almadı: {why}",
  "{name:?} prints every page of the document, so it cannot print only the pages chosen; choose All Pages, or a printer":
    "{name} belgenin her sayfasını yazdırıyor, yalnız seçilen sayfaları yazdıramıyor; Tüm Sayfalar’ı ya da bir yazıcı seçin",
  "Enter a page range or choose All Pages": "Bir sayfa aralığı yazın ya da Tüm Sayfalar’ı seçin",
  "GTK dropped the print job without an answer": "GTK yazdırma işini yanıt vermeden bıraktı",
  "GTK did not say the job was sent within {secs} s":
    "GTK {secs} sn içinde işin gönderildiğini bildirmedi",
  "no printer named {name:?}; GTK listed {seen:?}":
    "{name} adlı yazıcı yok; GTK’nin listelediği yazıcılar: {seen}",
  "no reason was given": "neden bildirilmedi",
  // print_macos.rs
  "PDFKit could not read the print job": "PDFKit yazdırma işini okuyamadı",
  "PDFKit would not build a print operation for this document":
    "PDFKit bu belge için yazdırma işlemi oluşturmadı",
  // print_layout.rs
  "{other} pages to a sheet is not a choice": "yaprak başına {other} sayfa seçeneği yok",
  "the paper has no printable area": "kâğıtta yazdırılabilir alan yok",
  "a scale of {percent}% is not between 1% and {MOST_PERCENT}%":
    "%{percent} ölçek, %1 ile %{MOST_PERCENT} arasında değil",
  "a poster takes one page to a sheet": "posterde her yaprağa tek sayfa basılır",
  "page {page} as a poster at {percent}% takes {count} sheets, more than the {MOST_POSTER_SHEETS} tpdf prints of one page":
    "{page}. sayfa %{percent} ölçekli poster olarak {count} yaprak tutuyor; tpdf tek sayfa için en çok {MOST_POSTER_SHEETS} yaprak yazdırır",
  "page {page} is not in this job": "{page}. sayfa bu işte yok",
  "page {page} has no size": "{page}. sayfanın boyutu yok",
  // printers_win.rs
  "the printers could not be listed: {e}": "yazıcılar listelenemedi: {e}",
  "the printer {name} could not be opened: {e}": "{name} yazıcısı açılamadı: {e}",
  "the driver of {name} gives no settings": "yazıcı sürücüsü hiç ayar vermiyor: {name}",
  "the driver of {name} gives no settings ({got})":
    "yazıcı sürücüsü hiç ayar vermiyor: {name} ({got})",
  "the driver of {name} refused the settings ({other})":
    "yazıcı sürücüsü ayarları kabul etmedi: {name} ({other})",
  "the printer {name} could not be prepared: {e}": "{name} yazıcısı hazırlanamadı: {e}",
  // commands/print.rs
  "the print panel could not be shown: {e}": "yazdırma paneli gösterilemedi: {e}",
  "the print job could not be built: {e}": "yazdırma işi oluşturulamadı: {e}",
  "the print preview is unavailable": "baskı önizlemesi kullanılamıyor",
  "another page of this preview is being drawn": "bu önizlemenin başka bir sayfası çiziliyor",
  "the print preview could not start: {e}": "baskı önizlemesi başlatılamadı: {e}",
  "the printer is chosen in the system's print dialog here":
    "burada yazıcı, sistemin yazdırma penceresinde seçilir",
  "the printer could not be asked: {e}": "yazıcıya sorulamadı: {e}",
  "no printer is installed": "kurulu yazıcı yok",
  "the printer {asked:?} is not installed on this computer":
    "{asked} yazıcısı bu bilgisayarda kurulu değil",
  "the worker claims {page_count} pages, more than any document can have":
    "arka plan işlemi {page_count} sayfa bildiriyor; hiçbir belge bu kadar sayfa içeremez",
  "the worker described {listed} of {page_count} pages, which is not what it was asked":
    "arka plan işlemi {page_count} sayfanın {listed} tanesini tanımladı; istenen bu değildi",
  "the worker described a sample of {width} by {height} pixels, which no sample is":
    "arka plan işlemi {width} x {height} piksellik bir örnek tanımladı; böyle bir örnek olamaz",
  "the worker's sample {which} holds {held} bytes, and {width} by {height} RGB pixels are not that many":
    "arka plan işleminin {which} numaralı örneğinde {held} bayt var; {width} x {height} RGB piksel bu kadar etmez",
  "no page is chosen to print": "yazdırılacak sayfa seçilmedi",
  "the print job could not be read: {why}": "yazdırma işi okunamadı: {why}",
  "the page could not be drawn: {e}": "sayfa çizilemedi: {e}",
  "that page is not in the print job": "bu sayfa yazdırma işinde yok",
  "the page is too wide": "sayfa çok geniş",
  "the page is too tall": "sayfa çok yüksek",
  "a tile is too wide": "bir karo çok geniş",
  "a tile is too tall": "bir karo çok yüksek",
  "the page has no size to draw": "sayfanın çizilecek bir boyutu yok",
  "the page is too tall to preview": "sayfa önizlenemeyecek kadar yüksek",
  "the printer did not accept the number of copies": "yazıcı kopya sayısını kabul etmedi",
  "no printer has been chosen for this print": "bu baskı için yazıcı seçilmedi",
  "the print could not start: {e}": "yazdırma başlatılamadı: {e}",
  "the print job could not be read back, so it will not be printed":
    "yazdırma işi geri okunamadı, bu yüzden yazdırılmayacak",
  "the working document has no plan to print": "çalışma belgesinin yazdırılacak bir planı yok",
  "the print panel could not be shown on the main thread":
    "yazdırma paneli ana iş parçacığında gösterilemedi",
  "the print panel could not be shown on the main thread: {e}":
    "yazdırma paneli ana iş parçacığında gösterilemedi: {e}",
  "the print job could not be read back, so it will not be printed: {e}":
    "yazdırma işi geri okunamadı, bu yüzden yazdırılmayacak: {e}",
  // ocr.rs
  "no engine available: {detail}": "kullanılabilir metin tanıma motoru yok: {detail}",
  "the engine crashed: {detail}": "metin tanıma motoru çöktü: {detail}",
  "the engine timed out: {detail}": "metin tanıma motoru zaman aşımına uğradı: {detail}",
  "the engine rejected the image: {detail}": "metin tanıma motoru görüntüyü kabul etmedi: {detail}",
  "the image buffer is malformed: {detail}": "görüntü arabelleği bozuk: {detail}",
  "the selected area has no extracted word boxes with a usable height (for example, its visible words may be images), leaving nothing to size a control against; OCR verification cannot certify this removal":
    "seçilen alanda kullanılabilir yükseklikte çıkarılmış sözcük kutusu yok (örneğin görünen sözcükler resim olabilir); denetim sözcüğünün boyutunu belirleyecek bir şey kalmıyor ve OCR doğrulaması bu kaldırmayı onaylayamıyor",
  "an empty control token is read back by every engine and by none":
    "boş bir denetim sözcüğünü her motor hem okumuş hem okumamış sayılır",
  "the regions cover every word on this page, so there is nothing left for the engine to read back and nothing here can be certified":
    "alanlar bu sayfadaki her sözcüğü kapsıyor; motorun geri okuyacağı bir şey kalmadı ve burada hiçbir şey onaylanamaz",
  "every word left on this page is set larger than the {size_pt:.1} pt that was removed, so reading one back would say nothing about the small print":
    "bu sayfada kalan her sözcük, kaldırılan {size_pt} punto metinden daha büyük; birini geri okumak küçük yazılar hakkında bir şey söylemez",
  "no word left on this page draws {MIN_CONTROL_CHARS} characters at {size_pt:.1} pt or smaller, and a shorter control is read back by accident":
    "bu sayfada kalan hiçbir sözcük {size_pt} punto ya da daha küçük boyutta {MIN_CONTROL_CHARS} karakter içermiyor; daha kısa bir denetim sözcüğü rastlantıyla da okunabilir",
  "the control token {token:?}, drawn at {size:.1} pt, was not read back from the probe image. The engine is not able to read text of that size here, so its finding nothing else says nothing about what survived.":
    "{size} punto ile çizilen {token} denetim sözcüğü sınama görüntüsünden geri okunamadı. Motor burada bu boyuttaki metni okuyamıyor; başka bir şey bulamaması geriye ne kaldığını göstermez.",
  "the text removed here was written in {removed}, and the control word {token:?} only shows that the engine reads {shown} on this page. Its finding nothing in a script it was not shown to read says nothing about what survived.":
    (a) =>
      `burada kaldırılan metnin yazısı: ${scripts(a.removed!)}. ${a.token} denetim sözcüğü ise motorun bu sayfada yalnız şunu okuduğunu gösteriyor: ${scripts(a.shown!)}. Okuyabildiği gösterilmemiş bir yazıda bir şey bulamaması geriye ne kaldığını göstermez.`,
  "{count} legible span(s) survive; these pixels are not redacted":
    "{count} okunabilir parça kaldı; bu pikseller karartılmamış",
  "not verified, so not certified: {why}": "doğrulanamadı, bu yüzden onaylanmadı: {why}",
  // ocr_worker.rs
  "the OCR worker stopped listening: {e}": "OCR işlemi artık veri almıyor: {e}",
  "the OCR worker's reply broke: {e}": "OCR işleminin yanıtı yarıda kesildi: {e}",
  "the OCR worker stopped without answering": "OCR işlemi yanıt vermeden durdu",
  "the OCR worker did not answer within {secs} seconds":
    "OCR işlemi {secs} saniye içinde yanıt vermedi",
  "the OCR worker's reply did not parse: {e}": "OCR işleminin yanıtı çözümlenemedi: {e}",
  // ocr_tesseract.rs
  "no text-recognition language data is installed": "kurulu metin tanıma dil verisi yok",
  "tpdf has no text-recognition data for {asked}; it reads {offered}":
    "tpdf’te şu dil için metin tanıma verisi yok: {asked}. Okuyabildikleri: {offered}",
  "text recognition needs Tesseract 5, and {library} could not be loaded ({e}); on Ubuntu and Debian it is the package libtesseract5, on Fedora tesseract-libs":
    "metin tanıma için Tesseract 5 gerekiyor; {library} yüklenemedi ({e}). Ubuntu ve Debian’da libtesseract5, Fedora’da tesseract-libs paketidir",
  "tpdf's text-recognition language data is not where tpdf looks for it; reinstalling should fix it":
    "tpdf’in metin tanıma dil verisi beklenen yerde değil; yeniden kurmak sorunu gidermelidir",
  "Tesseract could not start with {codes} from {dir}":
    "Tesseract başlatılamadı. Diller: {codes}, klasör: {dir}",
  "Tesseract could not read the image": "Tesseract görüntüyü okuyamadı",
  "Tesseract recognised the image and returned no results":
    "Tesseract görüntüyü tanıdı ama hiç sonuç döndürmedi",
  // ocr_gate.rs
  "the probe image would be {width_pt} x {probe_height_pt} pt and the control is {size_pt} pt, so no render scale can be chosen":
    "sınama görüntüsü {width_pt} x {probe_height_pt} punto, denetim sözcüğü {size_pt} punto olacaktı; bu yüzden görüntüleme ölçeği seçilemiyor",
  "the probe image for this region is {width_pt:.0} x {probe_height_pt:.0} pt, which at the smallest scale the engine can read at is {at_floor} bytes against a {capacity} byte buffer, so it could not be rendered for the check":
    "bu alanın sınama görüntüsü {width_pt} x {probe_height_pt} punto; motorun okuyabildiği en küçük ölçekte {at_floor} bayt tutuyor, arabellek ise {capacity} bayt. Bu yüzden denetim için görüntülenemedi",
  "the smallest thing this page removed is {control_pt:.1} pt, and a control that size needs {wanted:.1}x to reach {MIN_CONTROL_PX:.0} px — past the {MAX_SCALE:.0}x ceiling, so no rendering of this page can prove the removal":
    "bu sayfadan kaldırılan en küçük şey {control_pt} punto; bu boyuttaki bir denetim sözcüğünün {MIN_CONTROL_PX} piksele ulaşması için {wanted}x gerekiyor. Bu, {MAX_SCALE}x sınırını aşıyor; bu sayfanın hiçbir görüntüsü kaldırmayı kanıtlayamaz",
  "the area at {rect:?} pt is not on a page {width_px} px wide, so there was nothing to read for the check":
    "{rect} punto konumundaki alan, {width_px} piksel genişliğindeki sayfanın üzerinde değil; denetim için okunacak bir şey yoktu",
  "page {page}: the removed area still reads as text when the written page is rendered — {read}":
    "{page}. sayfa: yazılan sayfa görüntülendiğinde kaldırılan alan hâlâ metin olarak okunuyor — {read}",
  "page {page}: the removed area could not be shown unreadable. {why}":
    "{page}. sayfa: kaldırılan alanın okunamaz olduğu gösterilemedi. {why}",
  "something the engine could not quote": "motorun aktaramadığı bir şey",
  "page {page}: the marked areas held no text, so the check was sized from the smallest print left on the page: nothing {size:.1} pt or larger is readable there":
    "{page}. sayfa: işaretli alanlarda metin yoktu, bu yüzden denetim sayfada kalan en küçük yazıya göre yapıldı: orada {size} punto ve daha büyük hiçbir şey okunmuyor",
  "the removed areas could not be read back. {why}": "kaldırılan alanlar geri okunamadı. {why}",
  "A marked area extends beyond the saved page":
    "İşaretli bir alan kaydedilen sayfanın dışına taşıyor",
  "The print height of angled or mixed-direction text could not be measured":
    "Eğik ya da karışık yönlü metnin baskı yüksekliği ölçülemedi",
  "The page geometry exceeds the supported range": "Sayfa geometrisi desteklenen aralığı aşıyor",
  "The cropped page has no measurable area": "Kırpılan sayfanın ölçülebilir bir alanı yok",
  "The written page dimensions differ from the geometry of its marked areas":
    "Yazılan sayfanın boyutları, işaretli alanlarının geometrisinden farklı",
  "the written file could not be reopened to read the removed areas back, so they could not be shown unreadable: {reason}":
    "kaldırılan alanları geri okumak için yazılan dosya yeniden açılamadı, bu yüzden okunamaz oldukları gösterilemedi: {reason}",
  "the area at {rect:?} pt is not on a page of {height_px} px, so there was nothing to render for the check":
    "{rect} punto konumundaki alan, {height_px} piksellik sayfanın üzerinde değil; denetim için görüntülenecek bir şey yoktu",
  "this page is {width_px} px wide at scale {scale}, too wide to render as one strip":
    "bu sayfa {scale} ölçeğinde {width_px} piksel genişliğinde; tek şerit olarak görüntülenemeyecek kadar geniş",
  "this area is {rows} px tall at scale {scale}, too tall to render as one strip":
    "bu alan {scale} ölçeğinde {rows} piksel yüksekliğinde; tek şerit olarak görüntülenemeyecek kadar yüksek",
  "the render of this area was abandoned, so it could not be checked":
    "bu alanın görüntülenmesinden vazgeçildi, bu yüzden denetlenemedi",
  "the render service did not answer within {secs} s while checking the removed areas":
    "kaldırılan alanlar denetlenirken görüntüleme hizmeti {secs} sn içinde yanıt vermedi",
  // ocr_windows.rs and ocr_vision.rs
  "listing languages: {e}": "diller listelenirken: {e}",
  "no engine for {tag}: {e}": "şu dil için metin tanıma motoru yok: {tag}: {e}",
  "no OCR recogniser language pack is installed on this machine":
    "bu bilgisayarda kurulu OCR tanıyıcı dil paketi yok",
  "no engine from the profile ({profile}) and none from {tag} ({e})":
    "ne profilden ({profile}) ne de {tag} dilinden bir metin tanıma motoru alınabildi ({e})",
  "{width}x{height} exceeds this engine's largest edge of {max} px":
    "{width}x{height}, bu motorun en büyük kenar sınırını ({max} piksel) aşıyor",
  "Vision refused the image when asked to read any script: {e}":
    "Vision, herhangi bir yazıyı okuması istendiğinde görüntüyü kabul etmedi: {e}",
  "Vision refused the image: {e}": "Vision görüntüyü kabul etmedi: {e}",
  // commands/ocr.rs
  "The original file could not be verified. Reopen it before recognising text.":
    "Özgün dosya doğrulanamadı. Metni tanımadan önce yeniden açın.",
  "Text recognition stopped: {e}": "Metin tanıma durdu: {e}",
  "This page is too large to recognise.": "Bu sayfa tanınamayacak kadar büyük.",
  "The page render was abandoned.": "Sayfanın görüntülenmesinden vazgeçildi.",
  "The page was rendered at the wrong size.": "Sayfa yanlış boyutta görüntülendi.",
  "The selected recognition language is unavailable. Choose another language.":
    "Seçilen tanıma dili kullanılamıyor. Başka bir dil seçin.",
  "No words could be recognised on this page.": "Bu sayfada hiçbir sözcük tanınamadı.",
  "Recognition returned invalid word positions.": "Tanıma geçersiz sözcük konumları döndürdü.",
  "the render of page {n} was abandoned": "{n}. sayfanın görüntülenmesinden vazgeçildi",
  "page {n} was rendered at the wrong size": "{n}. sayfa yanlış boyutta görüntülendi",
  "The text could not be read. {why}": "Metin okunamadı. {why}",
  "Page {n} could not be read: {why}": "{n}. sayfa okunamadı: {why}",
  "No page was given text. The recogniser refused {pages}, {means}.": (a) =>
    `Hiçbir sayfaya metin eklenmedi. Tanıyıcının kabul etmediği: ${pagesNamed(a.pages!)}. Bunun nedeni genellikle okuyamadığı bir yazı ya da yazı türü anlaşılamayacak kadar bulanık bir taramadır.`,
  "Every page already has text, so there is nothing to add.":
    "Her sayfada zaten metin var, eklenecek bir şey yok.",
  "No text was recognised on any page.": "Hiçbir sayfada metin tanınmadı.",
  "{refusal} Too large to recognise: {pages}.": (a) =>
    `${a.refusal} Tanınamayacak kadar büyük: ${pagesNamed(a.pages!)}.`,
  "Too large to recognise: {pages}.": (a) => `Tanınamayacak kadar büyük: ${pagesNamed(a.pages!)}.`,
  "Every page is too large to render finely enough to read its text.":
    "Her sayfa, metnini okuyacak kadar ayrıntılı görüntülenemeyecek kadar büyük.",
  "No page was given text: each one either has text already, or none was recognised on it.":
    "Hiçbir sayfaya metin eklenmedi: her birinde ya zaten metin var ya da hiçbir şey tanınmadı.",
  "The copy could not be opened to check it, so it was not kept: {reason}":
    "Kopya denetlenmek için açılamadı, bu yüzden saklanmadı: {reason}",
  "The copy has {count} pages where the document has {pages}, so it was not kept.":
    "Kopyadaki sayfa sayısı {count}, belgedeki ise {pages}; bu yüzden kopya saklanmadı.",
  "Page {page} of the copy did not read back with the text that was recognised, so the copy was not kept.":
    "Kopyanın {page}. sayfası, tanınan metinle geri okunamadı; bu yüzden kopya saklanmadı.",
  "{why} No copy was written.": "{why} Kopya yazılmadı.",
  "Text recognition did not run: {e}": "Metin tanıma çalışmadı: {e}",
  "The languages could not be listed: {e}": "Diller listelenemedi: {e}",
} satisfies Record<string, Wording>;
