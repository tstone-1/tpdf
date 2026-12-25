/** Saving, redaction and its verification, the page tree and merging:
 * `save.rs`, `save/`, `save_outside.rs`, `save_order.rs`, `redact.rs`,
 * `redact/glyph_cut.rs`, `raster_redact.rs`, `redaction_fill.rs`, `verify.rs`,
 * `pagetree.rs`, `merge.rs`, `sweep.rs`, `docgraph.rs`, `redaction_steps.rs`,
 * `codes.rs`, `commands/redact.rs` and `commands/save.rs`. */

import type { Wording } from "../de";

export default {
  "the comment being answered is not on the reply's page":
    "yanıtlanan yorum, yanıtın sayfasında değil",
  "The original changed while it was opening. Reopen it before continuing.":
    "Özgün dosya açılırken değişti. Devam etmeden önce yeniden açın.",
  "This PDF is too large to insert pages from. The limit is {limit} MiB.":
    "Bu PDF, içinden sayfa eklenemeyecek kadar büyük. Sınır {limit} MiB.",
  "The formatting of this saved text box cannot be preserved when editing its text":
    "Bu kayıtlı metin kutusunun metni düzenlenirken biçimlendirmesi korunamıyor",
  "Invalid text size in save plan": "Kayıt planındaki yazı boyutu geçersiz",
  "Cannot read the page attribute /{key}: {e}": "Sayfanın /{key} özniteliği okunamadı: {e}",
  "The page has no usable media box": "Sayfanın kullanılabilir bir ortam kutusu (MediaBox) yok",
  "The page would inherit a different value after moving":
    "Sayfa taşındıktan sonra farklı bir değer devralırdı",
  "The imported form field cannot be flattened with a verified current appearance":
    "İçe aktarılan form alanı, doğrulanmış güncel bir görünümle düzleştirilemiyor",
  "An imported form field has no usable appearance to preserve":
    "İçe aktarılan bir form alanının korunabilecek kullanılabilir bir görünümü yok",
  "Page {number}: the removed area could not be checked on the written page: {why}":
    "{number}. sayfa: kaldırılan alan yazılan sayfada denetlenemedi: {why}",
  "the source could not be verified": "kaynak doğrulanamadı",
  "the copy would not be smaller than the source": "kopya kaynaktan küçük olmayacaktı",
  "the staged file was not measured": "hazırlanan dosya ölçülmedi",
  "the document's page labels could not be remapped":
    "belgenin sayfa etiketleri yeniden eşlenemedi",
  // redact.rs: what stays, and why.
  "object {at} is a picture this document draws {times} time(s). Placements outside the marked regions remain":
    "{at} numaralı nesne, bu belgenin {times} kez çizdiği bir resim. İşaretli alanların dışındaki yerleşimleri duruyor",
  "object {at} is a drawing that reaches beyond the region and is not a straight line or a rectangle that can be cut at its edge, so it was left":
    "{at} numaralı nesne, alanın dışına taşan ve kenardan kesilebilecek düz bir çizgi ya da dikdörtgen olmayan bir çizim; bu yüzden bırakıldı",
  "object {at} is a drawing that also clips what is drawn after it, so it was left":
    "{at} numaralı nesne, kendisinden sonra çizilenleri de kırpan bir çizim; bu yüzden bırakıldı",
  "object {at} is a drawing inside the region that could not be found in the page's content by position, so it was left":
    "{at} numaralı nesne, alanın içinde olan ama sayfa içeriğinde konumuna göre bulunamayan bir çizim; bu yüzden bırakıldı",
  "object {at} is text whose width could not be measured, and the text after it on its line starts where it ends. Removing it would move that text, so it was left":
    "{at} numaralı nesne, genişliği ölçülemeyen bir metin; satırda ardından gelen metin onun bittiği yerde başlıyor. Kaldırmak o metni kaydıracağı için bırakıldı",
  "object {at} is {what} drawn {times} time(s) in this document; removing it here would leave every other copy, and the object itself, in the file — so it was left":
    "{at} numaralı nesne bu belgede {times} kez çiziliyor (türü: {what}); buradan kaldırmak diğer tüm kopyaları ve nesnenin kendisini dosyada bırakırdı, bu yüzden bırakıldı",
  "object {at} is {what} that overlaps the region and was left in place":
    "{at} numaralı nesne alanla örtüşüyor (türü: {what}) ve yerinde bırakıldı",
  "a picture": "resim",
  "a drawing": "çizim",
  "a colour gradient": "renk geçişi",
  "a reusable block of content": "yeniden kullanılabilir içerik bloğu",
  "something of a kind tpdf cannot read": "tpdf’in okuyamadığı türde bir şey",
  // redact.rs: reading and rewriting content streams.
  "the form's content stream could not be read: {why}": "formun içerik akışı okunamadı: {why}",
  "the form's content stream will not decode: {why}":
    "formun içerik akışının kodu çözülemiyor: {why}",
  "the form's content stream": "formun içerik akışı",
  "{what} does not parse to its end, and writing back the part that could be read would drop the rest of it. Nothing was removed.":
    "{what} sonuna kadar çözümlenemiyor; okunabilen kısmı geri yazmak kalanını yok ederdi. Hiçbir şey kaldırılmadı.",
  "the region covers a marked-content span whose property list is the shared resource /{name}, and it carries /{key}. Editing it would change every other page that uses it, so nothing was removed.":
    "alan, özellik listesi ortak /{name} kaynağı olan bir işaretli içerik parçasını kapsıyor ve bu liste /{key} taşıyor. Onu düzenlemek, onu kullanan diğer her sayfayı değiştirirdi; bu yüzden hiçbir şey kaldırılmadı.",
  "the page names no content stream, so there was nothing to replace":
    "sayfada içerik akışı yok, bu yüzden değiştirilecek bir şey yoktu",
  "the page's content could not be replaced: {why}": "sayfanın içeriği değiştirilemedi: {why}",
  "the page does not read back as the content that was written for it, so nothing can be said to have been removed":
    "sayfa, onun için yazılan içerik olarak geri okunmuyor; bu yüzden hiçbir şeyin kaldırıldığı söylenemez",
  "the page's content stream could not be read: {why}": "sayfanın içerik akışı okunamadı: {why}",
  "the page's content stream": "sayfanın içerik akışı",
  "the page has {count} text-showing operator(s) and PDFium reported {text_objects} text object(s). Removing by position needs those to agree, so nothing was removed.":
    "sayfadaki metin gösterme işleci sayısı {count}, PDFium’un bildirdiği metin nesnesi sayısı ise {text_objects}. Konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "there is no show operator {ordinal} on this page, which has {count}":
    "bu sayfada {ordinal} numaralı gösterme işleci yok; işleç sayısı: {count}",
  "the rewritten content stream will not encode: {why}":
    "yeniden yazılan içerik akışı kodlanamıyor: {why}",
  "object {at} is not one of the {count} form(s) on this page":
    "{at} numaralı nesne bu sayfadaki formlardan biri değil (form sayısı: {count})",
  "the content stream will not decode: {why}": "içerik akışının kodu çözülemiyor: {why}",
  "the page draws {draws} form XObject(s) and PDFium reported {reported}. Removing from one by position needs those to agree, so nothing was removed.":
    "sayfanın çizdiği form XObject sayısı {draws}, PDFium’un bildirdiği ise {reported}. Birinin içinden konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "the text you marked is inside a form that this document draws {times} time(s). Removing it would change every one of them, including places you did not mark, so nothing was removed.":
    "işaretlediğiniz metin, bu belgenin {times} kez çizdiği bir formun içinde. Onu kaldırmak, işaretlemediğiniz yerler dahil hepsini değiştirirdi; bu yüzden hiçbir şey kaldırılmadı.",
  "this form has {count} text-showing operator(s) and PDFium reported {text_objects} text object(s). Removing by position needs those to agree, so nothing was removed.":
    "bu formdaki metin gösterme işleci sayısı {count}, PDFium’un bildirdiği metin nesnesi sayısı ise {text_objects}. Konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "there is no show operator {ordinal} in this form, which has {count}":
    "bu formda {ordinal} numaralı gösterme işleci yok; işleç sayısı: {count}",
  "the rewritten form stream will not encode: {why}":
    "yeniden yazılan form akışı kodlanamıyor: {why}",
  "the form's content stream could not be replaced: {why}":
    "formun içerik akışı değiştirilemedi: {why}",
  "the rewritten form stream will not compress: {why}":
    "yeniden yazılan form akışı sıkıştırılamıyor: {why}",
  "the picture you marked is inside a form that this document draws {times} time(s). Removing it would change every one of them, including places you did not mark, so nothing was removed.":
    "işaretlediğiniz resim, bu belgenin {times} kez çizdiği bir formun içinde. Onu kaldırmak, işaretlemediğiniz yerler dahil hepsini değiştirirdi; bu yüzden hiçbir şey kaldırılmadı.",
  "this form draws {count} picture(s) and PDFium reported {pictures}. Removing one by position needs those to agree, so nothing was removed.":
    "bu formun çizdiği resim sayısı {count}, PDFium’un bildirdiği ise {pictures}. Konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "there is no picture {ordinal} in this form, which draws {count}":
    "bu formda {ordinal} numaralı resim yok; çizilen resim sayısı: {count}",
  "the form could not be read: {why}": "form okunamadı: {why}",
  "the form's XObject list could not be read: {why}": "formun XObject listesi okunamadı: {why}",
  "the form's resources could not be read: {why}": "formun kaynakları okunamadı: {why}",
  "the page draws {count} image(s) and PDFium reported {image_objects}. Removing one by position needs those to agree, so nothing was removed.":
    "sayfanın çizdiği resim sayısı {count}, PDFium’un bildirdiği ise {image_objects}. Konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "there is no image {ordinal} on this page, which draws {count}":
    "bu sayfada {ordinal} numaralı resim yok; çizilen resim sayısı: {count}",
  "the page paints {count} path(s) and PDFium reported {path_objects}. Removing one by position needs those to agree, so nothing was removed.":
    "sayfanın boyadığı yol sayısı {count}, PDFium’un bildirdiği ise {path_objects}. Konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "there is no path {ordinal} on this page, which paints {count}":
    "bu sayfada {ordinal} numaralı yol yok; boyanan yol sayısı: {count}",
  "a drawing you marked also clips what is drawn after it, and removing it would change the page outside the region — so nothing was removed.":
    "işaretlediğiniz bir çizim kendisinden sonra çizilenleri de kırpıyor; onu kaldırmak sayfayı alanın dışında da değiştirirdi. Bu yüzden hiçbir şey kaldırılmadı.",
  "a drawing that was to be cut at the region's edge cannot be split exactly on this page — so nothing was removed.":
    "alanın kenarından kesilecek bir çizim bu sayfada tam olarak bölünemiyor; bu yüzden hiçbir şey kaldırılmadı.",
  "the drawing you marked is inside a form that this document draws {times} time(s). Changing it would change every one of them, including places you did not mark, so nothing was removed.":
    "işaretlediğiniz çizim, bu belgenin {times} kez çizdiği bir formun içinde. Onu değiştirmek, işaretlemediğiniz yerler dahil hepsini değiştirirdi; bu yüzden hiçbir şey kaldırılmadı.",
  "this form paints {count} path(s) and PDFium reported {expected}. Removing one by position needs those to agree, so nothing was removed.":
    "bu formun boyadığı yol sayısı {count}, PDFium’un bildirdiği ise {expected}. Konuma göre kaldırmak için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "the page's resources name no XObject list to remove from":
    "sayfanın kaynaklarında, içinden kaldırılacak bir XObject listesi yok",
  "the page has no resource dictionary": "sayfanın kaynak sözlüğü yok",
  "the page's resources list no XObjects": "sayfanın kaynaklarında XObject listelenmiyor",
  "the form named {name} is written into the page rather than being its own object, which this cannot rewrite":
    "{name} adlı form kendi nesnesi olarak değil, sayfanın içine yazılmış; bu yeniden yazılamıyor",
  "the page's resources do not name an XObject {name}":
    "sayfanın kaynaklarında {name} adlı bir XObject yok",
  // redact.rs: what the check after a redaction could and could not say.
  "the scan reads the whole file and could not say which page every word above is on, and this document holds {inserted} page(s) inserted from another document --- no region was marked on any of them and nothing in the write changed them, so a word reported above may be a second copy sitting on one of those pages":
    "tarama dosyanın tamamını okur ve yukarıdaki sözcüklerin hangi sayfada olduğunu söyleyemedi. Bu belgede başka bir belgeden eklenen {inserted} sayfa var — bunların hiçbirinde alan işaretlenmedi ve yazma sırasında hiçbiri değişmedi; yani yukarıda bildirilen bir sözcük o sayfalardan birindeki ikinci bir kopya olabilir",
  "{words} is too short to be told apart from the rest of the file: the check reads the whole file, where one or two characters also occur in the page's own numbers and other text, so it cannot say whether the marked one was removed --- mark the whole word or number to get an answer":
    "{words} dosyanın geri kalanından ayırt edilemeyecek kadar kısa: denetim dosyanın tamamını okur ve bir iki karakter sayfanın sayılarında ve başka metinlerde de geçer. Bu yüzden işaretlenenin kaldırılıp kaldırılmadığını söyleyemez — yanıt almak için sözcüğün ya da sayının tamamını işaretleyin",
  "a word reported above is still on {pages}, where regions were marked for removal":
    "yukarıda bildirilen bir sözcük, kaldırılmak üzere alan işaretlenen yerlerde hâlâ duruyor: {pages}",
  "every word reported above is on a page no region was marked on":
    "yukarıda bildirilen her sözcük, hiç alan işaretlenmemiş bir sayfada",
  "every word reported above is on a page no region was marked on --- {pages} carried the regions, and none of them carries any of those words":
    "yukarıda bildirilen her sözcük, hiç alan işaretlenmemiş bir sayfada — alanların olduğu yer: {pages}; bunların hiçbirinde o sözcükler yok",
  "removing this text inside a form would move the following text":
    "bu metni bir formun içinden kaldırmak sonraki metni kaydırırdı",
  "the form's content stream is too large": "formun içerik akışı çok büyük",
  "the picture is referenced by a form whose placement could not be verified":
    "resme, yerleşimi doğrulanamayan bir form başvuruyor",
  "the document carries validation data that could not be decoded":
    "belgede kodu çözülemeyen doğrulama verisi var",
  // redact/glyph_cut.rs
  "a line of text is not shaped the way it was when it was measured, so nothing was removed":
    "bir metin satırı ölçüldüğü zamanki biçiminde değil, bu yüzden hiçbir şey kaldırılmadı",
  "a line of text was not measured to the show after it, so nothing was removed":
    "bir metin satırı kendisinden sonraki gösterime kadar ölçülmemiş, bu yüzden hiçbir şey kaldırılmadı",
  "the page has {count} text-showing operator(s) and PDFium reported {text_objects} text object(s). Cutting by position needs those to agree, so nothing was removed.":
    "sayfadaki metin gösterme işleci sayısı {count}, PDFium’un bildirdiği metin nesnesi sayısı ise {text_objects}. Konuma göre kesmek için bunların eşit olması gerekir; hiçbir şey kaldırılmadı.",
  "show operator {ordinal} is cut twice, so nothing was removed":
    "{ordinal} numaralı gösterme işleci iki kez kesiliyor, bu yüzden hiçbir şey kaldırılmadı",
  "a line of text is in a font whose codes this cannot count, so nothing was removed":
    "bir metin satırı, kodları sayılamayan bir yazı tipinde; bu yüzden hiçbir şey kaldırılmadı",
  // raster_redact.rs: the image-only copy.
  "raster document could not be read: {e:?}": "görüntü tabanlı belge okunamadı: {e}",
  "raster redaction requires finite positive page dimensions":
    "görüntüye dönüştürerek karartma için sayfa boyutları sonlu ve pozitif olmalı",
  "The page is too large for an image-only PDF in ordinary points.":
    "Sayfa, olağan punto ölçüleriyle yalnız görüntüden oluşan bir PDF için çok büyük.",
  "page exceeds the raster redaction pixel limit":
    "sayfa, görüntüye dönüştürerek karartmanın piksel sınırını aşıyor",
  "missing region corners": "alan köşeleri eksik",
  "a marked region lies outside its output page":
    "işaretli bir alan çıktı sayfasının dışında kalıyor",
  "a marked region has invalid or zero dimensions":
    "işaretli bir alanın boyutları geçersiz ya da sıfır",
  "PDFium could not locate a marked region": "PDFium işaretli bir alanı bulamadı",
  "a raster redaction render did not complete":
    "görüntüye dönüştürerek karartmada bir görüntüleme tamamlanmadı",
  "a raster redaction pixel was not opaque":
    "görüntüye dönüştürerek karartmada bir piksel opak değildi",
  "could not read raster PDF: {e}": "görüntü tabanlı PDF okunamadı: {e}",
  "raster output could not be unlocked for verification":
    "görüntü tabanlı çıktının kilidi doğrulama için açılamadı",
  "unexpected raster output trailer": "görüntü tabanlı çıktının sonu (trailer) beklenenden farklı",
  "raster output object inventory changed: expected {expected}, read {read}":
    "görüntü tabanlı çıktının nesne dökümü değişti: beklenen {expected}, okunan {read}",
  "unexpected raster image carrier": "beklenmeyen bir görüntü taşıyıcısı var",
  "raster image geometry or encoding changed": "görüntünün geometrisi ya da kodlaması değişti",
  "raster pixels changed during serialization": "pikseller yazılırken değişti",
  "raster drawing commands changed": "görüntüdeki çizim komutları değişti",
  "raster page graph changed": "görüntü tabanlı sayfa grafiği değişti",
  "save text edits before applying redactions":
    "karartmaları uygulamadan önce metin düzenlemelerini kaydedin",
  "no complete redaction regions were supplied": "eksiksiz bir karartma alanı verilmedi",
  "raster redaction page limit exceeded": "görüntüye dönüştürerek karartmanın sayfa sınırı aşıldı",
  "An image-only copy is drawn from this document's own pages, and some of these came from another document. Redact without the image-only option, or save this document, reopen it, and make an image-only copy there.":
    "Yalnız görüntüden oluşan kopya bu belgenin kendi sayfalarından çizilir; bu sayfalardan bazıları ise başka bir belgeden geldi. Yalnız görüntü seçeneği olmadan karartın ya da bu belgeyi kaydedin, yeniden açın ve görüntü kopyasını orada oluşturun.",
  "working PDF exceeds raster redaction size limit":
    "çalışma PDF’si, görüntüye dönüştürerek karartmanın boyut sınırını aşıyor",
  "cannot preserve an encryption policy without its key":
    "anahtarı olmadan şifreleme ayarları korunamaz",
  "raster working page count disagrees with the plan":
    "görüntü tabanlı çalışma belgesinin sayfa sayısı planla uyuşmuyor",
  "a marked source does not name exactly one output page":
    "işaretli bir kaynak tam olarak tek bir çıktı sayfasını göstermiyor",
  "raster redaction exceeded its time limit": "görüntüye dönüştürerek karartma süre sınırını aştı",
  "raster size overflow": "görüntü boyutu taştı",
  "document exceeds raster redaction pixel budget":
    "belge, görüntüye dönüştürerek karartmanın piksel bütçesini aşıyor",
  "raster stream size overflow": "görüntü akışının boyutu taştı",
  "compressed raster images exceed the memory budget":
    "sıkıştırılmış görüntüler bellek bütçesini aşıyor",
  "could not preserve raster output encryption: {e}":
    "görüntü tabanlı çıktının şifrelemesi korunamadı: {e}",
  "raster output exceeds the file size limit": "görüntü tabanlı çıktı dosya boyutu sınırını aşıyor",
  "PDFium reported a different raster output page count":
    "PDFium görüntü tabanlı çıktıda farklı bir sayfa sayısı bildirdi",
  "raster output page geometry or text layer is inconsistent":
    "görüntü tabanlı çıktının sayfa geometrisi ya da metin katmanı tutarsız",
  "raster verification exceeded its time limit":
    "görüntü tabanlı çıktının doğrulanması süre sınırını aştı",
  "PDFium found pixels of another colour than the fill inside a redacted region":
    "PDFium karartılan bir alanın içinde dolgu renginden farklı pikseller buldu",
  // redaction_fill.rs
  "Too many pages for the redaction fill": "Karartma dolgusu için çok fazla sayfa var",
  "The redaction fill addresses a missing page": "Karartma dolgusu olmayan bir sayfayı gösteriyor",
  "The redaction fill has an invalid rectangle": "Karartma dolgusunda geçersiz bir dikdörtgen var",
  "could not capture {source:?} for splitting: {e}": "bölmek için {source} alınamadı: {e}",
  "the original file changed during saving": "özgün dosya kaydetme sırasında değişti",
  // verify.rs
  "pages {pages}, and {more} more": "sayfa {pages} ve {more} sayfa daha",
  "no page": "hiçbir sayfa",
  "pages {first} and {last}": "sayfa {first} ve {last}",
  "{needle} is still in the file": "{needle} hâlâ dosyada",
  "{needle} is still in the file, on {pages}": "{needle} hâlâ dosyada; bulunduğu yer: {pages}",
  "{needle} is still in the file, carried by something more than one page references ({pages}), so which page it is on could not be established":
    "{needle} hâlâ dosyada, birden çok sayfanın başvurduğu bir öğenin içinde ({pages}); bu yüzden hangi sayfada olduğu belirlenemedi",
  "{needle} is still in the file, in something no page of it reaches, so which page it is on could not be established":
    "{needle} hâlâ dosyada, hiçbir sayfanın ulaşmadığı bir öğenin içinde; bu yüzden hangi sayfada olduğu belirlenemedi",
  "the file does not begin with a PDF header": "dosya bir PDF başlığıyla başlamıyor",
  "the file has no %%EOF marker": "dosyada %%EOF işareti yok",
  "the file has a %%EOF marker and none that ends a revision: none follows a startxref and its offset":
    "dosyada bir %%EOF işareti var ama hiçbiri bir sürümü bitirmiyor: hiçbiri startxref ve konum bilgisinin ardından gelmiyor",
  "the file has {many} %%EOF markers, so it holds more than one revision — a rewrite writes exactly one, and an earlier revision is content no parser will show and no scan can decode":
    "dosyada {many} %%EOF işareti var, yani birden çok sürüm içeriyor — yeniden yazım tam bir tane yazar; önceki sürüm, hiçbir çözümleyicinin göstermeyeceği ve hiçbir taramanın çözemeyeceği bir içeriktir",
  "{trailing} byte(s) follow the last %%EOF, which belong to no object and which nothing here put there":
    "son %%EOF işaretinden sonra {trailing} bayt var; bunlar hiçbir nesneye ait değil ve buraya tpdf koymadı",
  "the file has no startxref": "dosyada startxref yok",
  "the file's startxref has no offset after it":
    "dosyadaki startxref’in ardından konum bilgisi yok",
  "startxref points at byte {offset} of a {size}-byte file":
    "startxref, {size} baytlık dosyada {offset} numaralı baytı gösteriyor",
  "the file has {count} %%EOF markers, so earlier revisions exist that no parser will resolve and no scan can decode":
    "dosyada {count} %%EOF işareti var; yani hiçbir çözümleyicinin işlemeyeceği ve hiçbir taramanın çözemeyeceği eski sürümler bulunuyor",
  "the file could not be parsed, so nothing in it was accounted for: {why}":
    "dosya çözümlenemedi, bu yüzden içindeki hiçbir şey hesaba katılmadı: {why}",
  "the file is encrypted and no password opened it, so nothing in it was decoded and nothing it contains was checked":
    "dosya şifreli ve hiçbir parola onu açmadı; bu yüzden hiçbir şeyin kodu çözülmedi ve içeriği denetlenmedi",
  "some PDF objects needed repair or could not be read, so the original file could not be fully verified":
    "Bazı PDF nesneleri onarım gerektirdi veya okunamadı. Bu nedenle özgün dosya tam olarak doğrulanamadı.",
  "the file parsed to no objects at all, so nothing in it was accounted for":
    "dosyadan hiç nesne çıkmadı, bu yüzden içindeki hiçbir şey hesaba katılmadı",
  "object {object} is a {filter} image, so its encoded bytes were scanned and its picture was not read — text visible only as pixels needs OCR":
    "{object} numaralı nesne bir {filter} görüntüsü; kodlanmış baytları tarandı ama resmi okunmadı — yalnız piksel olarak görünen metin için OCR gerekir",
  "object {object} is {filter}, which this build cannot decode, so its contents are unknown":
    "{object} numaralı nesne {filter} kullanıyor; bu sürüm onun kodunu çözemediği için içeriği bilinmiyor",
  "object {object} uses {filter}, which nothing here recognises":
    "{object} numaralı nesne, tanınmayan bir süzgeç kullanıyor: {filter}",
  "object {object} could not be decoded, so its contents are unknown: {why}":
    "{object} numaralı nesnenin kodu çözülemedi, bu yüzden içeriği bilinmiyor: {why}",
  "object {object} names its filter in a form this build does not read, so its contents were not decoded":
    "{object} numaralı nesne süzgecini bu sürümün okuyamadığı bir biçimde belirtiyor; bu yüzden içeriğinin kodu çözülmedi",
  "object {object} is an image stored without compression, so its picture was not read; text visible only as pixels needs OCR":
    "{object} numaralı nesne sıkıştırılmadan saklanan bir görüntü; resmi okunmadı. Yalnız piksel olarak görünen metin için OCR gerekir",
  "object {object} draws a picture inside its own content (an inline image), so that picture was not read; text visible only as pixels needs OCR":
    "{object} numaralı nesne kendi içeriğinde bir resim çiziyor (satır içi resim); bu resim okunmadı. Yalnız piksel olarak görünen metin için OCR gerekir",
  "object {object} gives how to decode it (/DecodeParms) in a form this build does not read, so its contents were not decoded":
    "{object} numaralı nesne kodunun nasıl çözüleceğini (/DecodeParms) bu sürümün okuyamadığı bir biçimde veriyor; bu yüzden içeriğinin kodu çözülmedi",
  "object {object} stopped decoding part way, so whatever follows the point it stopped at was not read":
    "{object} numaralı nesnenin kodunun çözülmesi yarıda kesildi; durduğu noktadan sonrası okunmadı",
  "the file draws text through a composite (Type0) font, which stores glyph numbers rather than characters, so a copy of the words drawn through it cannot be found by reading its bytes":
    "dosya, karakter yerine karakter şekli numaraları saklayan bileşik (Type0) bir yazı tipiyle metin çiziyor; bu yüzden bu yazı tipiyle çizilen sözcüklerin bir kopyası baytlar okunarak bulunamaz",
  "the file draws text through a font whose own encoding (/Differences) writes some of the removed characters as other bytes, so a copy of the words drawn through it cannot be found by reading its bytes":
    "dosya, kendi kodlaması (/Differences) kaldırılan karakterlerin bazılarını başka baytlarla yazan bir yazı tipiyle metin çiziyor; bu yüzden bu yazı tipiyle çizilen sözcüklerin bir kopyası baytlar okunarak bulunamaz",
  "the file carries embedded files, which are documents of their own that nothing here reads, so a copy of the words inside one would not be found":
    "dosyada gömülü dosyalar var; bunlar burada hiç okunmayan ayrı belgeler olduğu için içlerindeki bir sözcük kopyası bulunamaz",
  "the file carries an application's private data (/PieceInfo), which nothing here reads, so a copy of the words inside it would not be found":
    "dosyada bir uygulamaya ait özel veriler (/PieceInfo) var; bunlar burada okunmadığı için içlerindeki bir sözcük kopyası bulunamaz",
  "{count} further images were not read, and are not listed individually":
    "{count} görüntü daha okunmadı; tek tek listelenmiyor",
  "{count} further objects could not be accounted for, and are not listed individually":
    "{count} nesne daha hesaba katılamadı; tek tek listelenmiyor",
  // save.rs
  "{reason} A print job is built from the file on disk, so the paper would carry that document with your edits placed on the pages of the one you opened.":
    "{reason} Yazdırma işi diskteki dosyadan oluşturulur; kâğıtta, düzenlemeleriniz açtığınız belgenin sayfalarına yerleştirilmiş olarak o diğer belge çıkardı.",
  "the print job needs somewhere to be built and {at:?} could not be created: {e}":
    "yazdırma işinin oluşturulacağı bir yer gerekiyor ve {at} oluşturulamadı: {e}",
  "could not find an unused temporary name in {dir:?} after {STAGING_ATTEMPTS} tries":
    "{dir} klasöründe {STAGING_ATTEMPTS} denemede kullanılmayan bir geçici ad bulunamadı",
  "tpdf cannot save over the document it is reading --- choose another name":
    "tpdf okuduğu belgenin üzerine kaydedemez — başka bir ad seçin",
  "Choose a different name for the image-only copy; the original must be kept":
    "Yalnız görüntüden oluşan kopya için farklı bir ad seçin; özgün dosya korunmalı",
  "The source could not be fingerprinted. Reopen it before redacting":
    "Kaynağın parmak izi alınamadı. Karartmadan önce yeniden açın",
  "The source changed since it was opened. Reopen it and mark the regions again":
    "Kaynak açıldıktan sonra değişti. Yeniden açın ve alanları yeniden işaretleyin",
  "The redaction output changed before its fill was written":
    "Karartma çıktısı, dolgusu yazılmadan önce değişti",
  "a split writes at least two files": "bölme en az iki dosya yazar",
  "{path} already exists, and a split would replace it --- choose another name":
    "{path} zaten var ve bölme işlemi onun yerine geçerdi — başka bir ad seçin",
  "{reason} ({written} of {total} written)": "{reason} (yazılan: {written} / {total})",
  "pages from a tagged PDF cannot be imported with their accessibility structure":
    "etiketli bir PDF’den sayfalar erişilebilirlik yapısıyla birlikte içe aktarılamaz",
  "pages from a layered PDF cannot be imported with their visibility settings":
    "katmanlı bir PDF’den sayfalar görünürlük ayarlarıyla birlikte içe aktarılamaz",
  "the images used by the selected pages could not be determined":
    "seçilen sayfaların kullandığı resimler belirlenemedi",
  "choose at least one document to merge in": "birleştirilecek en az bir belge seçin",
  "tpdf cannot write the merge over {name}, which is one of the documents going into it":
    "tpdf birleştirme sonucunu {name} üzerine yazamaz; bu, birleştirilen belgelerden biri",
  "choose at least one picture": "en az bir resim seçin",
  "tpdf cannot write the document over {name}, which is one of the pictures going into it":
    "tpdf belgeyi {name} üzerine yazamaz; bu, belgeye giren resimlerden biri",
  "the pictures come to {total} MB, and tpdf takes at most {limit} MB at once --- make the document in two passes and merge them":
    "resimlerin toplamı {total} MB; tpdf tek seferde en çok {limit} MB alır — belgeyi iki aşamada oluşturup birleştirin",
  "the document": "belge",
  "could not measure {source}: {e}": "{source} ölçülemedi: {e}",
  "the documents to merge come to at least {total} MB, and tpdf merges at most {limit} MB at once --- merge fewer files, or merge them in two passes":
    "birleştirilecek belgelerin toplamı en az {total} MB; tpdf tek seferde en çok {limit} MB birleştirir — daha az dosya birleştirin ya da iki aşamada birleştirin",
  "{label} is larger than this machine can map":
    "{label} bu bilgisayarın belleğe eşleyebileceğinden büyük",
  "the documents to merge are larger than this machine can map":
    "birleştirilecek belgeler bu bilgisayarın belleğe eşleyebileceğinden büyük",
  "tpdf could not record what this file looked like when it was opened, so it cannot tell whether saving over it is safe --- use Save a copy":
    "tpdf dosyanın açıldığı andaki durumunu kaydedemedi; bu yüzden üzerine kaydetmenin güvenli olup olmadığını bilemiyor — Kopyasını kaydet komutunu kullanın",
  "tpdf could not confirm what this file was when it read it --- use Save a copy":
    "tpdf dosyayı okurken onun hangi dosya olduğunu doğrulayamadı — Kopyasını kaydet komutunu kullanın",
  "tpdf did not record what {label} was when its pages were inserted, so it cannot tell whether they are still those pages --- undo the insert and insert them again":
    "{label}: sayfaları eklendiğindeki durumu kaydedilmedi, bu yüzden tpdf bunların hâlâ aynı sayfalar olup olmadığını bilemiyor — eklemeyi geri alıp yeniden ekleyin",
  "{label} has changed since its pages were inserted, so they may no longer be the pages you placed --- undo the insert and insert them again":
    "{label}: sayfaları eklendikten sonra değişti, bu yüzden artık yerleştirdiğiniz sayfalar olmayabilir — eklemeyi geri alıp yeniden ekleyin",
  "could not measure the staged file: {e}": "hazırlanan dosya ölçülemedi: {e}",
  "the rewritten document was reported as {wrote} bytes and the staged file is {landed} --- the save was not completed":
    "yeniden yazılan belge {wrote} bayt olarak bildirildi, hazırlanan dosya ise {landed} bayt — kaydetme tamamlanmadı",
  "could not open {source:?} to read it: {e}": "okumak için {source} açılamadı: {e}",
  "this document needs a full rewrite rather than an append":
    "bu belgenin sonuna ekleme yetmiyor, tümüyle yeniden yazılması gerekiyor",
  "these edits were built against {built} bytes and the file is {size} --- reopen it before saving":
    "bu düzenlemeler {built} baytlık dosyaya göre yapıldı, dosya ise şimdi {size} bayt — kaydetmeden önce yeniden açın",
  "This document is encrypted and tpdf could not unlock it, so it cannot be saved. Open it with its password first.":
    "Bu belge şifreli ve tpdf kilidini açamadı, bu yüzden kaydedilemiyor. Önce parolasıyla açın.",
  "the document on disk has {pages} page(s) and the edits were made against {baseline} --- it has changed since it was opened, so reopen it before saving":
    "diskteki belgenin sayfa sayısı {pages}, düzenlemeler ise {baseline} sayfalık belgeye göre yapıldı — açıldıktan sonra değişmiş; kaydetmeden önce yeniden açın",
  "a mark names page {page}, which this document does not have":
    "bir işaret {page}. sayfayı gösteriyor, bu belgede böyle bir sayfa yok",
  "a save that only adds marks cannot carry a page tpdf made":
    "yalnız işaret ekleyen bir kayıt, tpdf’in oluşturduğu bir sayfayı taşıyamaz",
  "a save that only adds marks cannot carry a page from another document":
    "yalnız işaret ekleyen bir kayıt, başka bir belgeden gelen sayfayı taşıyamaz",
  "could not bring this page's /Annots across: {e}": "bu sayfanın /Annots dizisi aktarılamadı: {e}",
  "could not bring this page across: {e}": "bu sayfa aktarılamadı: {e}",
  "could not build the update section: {e}": "güncelleme bölümü oluşturulamadı: {e}",
  "A print job is already running.": "Zaten çalışan bir yazdırma işi var.",
  "the print job could not be read back: {e}": "yazdırma işi geri okunamadı: {e}",
  "the rewritten document could not be written: {e}": "yeniden yazılan belge yazılamadı: {e}",
  "the print job could not be written: {e}": "yazdırma işi yazılamadı: {e}",
  "the merged document could not be written: {e}": "birleştirilen belge yazılamadı: {e}",
  "the document could not be written: {e}": "belge yazılamadı: {e}",
  "the attachment could not be written: {e}": "ek dosya yazılamadı: {e}",
  "this change has to rewrite object {object} of the document, and that object is marked as part of the file's own structure (/{kind}): the update would be written without it and look complete, so tpdf does not write one":
    "bu değişiklik belgenin {object} numaralı nesnesini yeniden yazmayı gerektiriyor ve o nesne dosyanın kendi yapısının parçası olarak işaretli (/{kind}): güncelleme onsuz yazılır ve eksiksiz görünürdü, bu yüzden tpdf yazmıyor",
  "this document describes one of its own objects, number {object}, as part of the file's layout (/{kind}): a copy would be written without it and look complete, so tpdf does not write one":
    "bu belge kendi nesnelerinden birini ({object} numaralı) dosya düzeninin parçası olarak tanımlıyor (/{kind}): kopya onsuz yazılır ve eksiksiz görünürdü, bu yüzden tpdf yazmıyor",
  "{why} --- nothing was written, so the file on disk is untouched. Your document has been closed and the edits you had made are gone.":
    "{why} — hiçbir şey yazılmadı, diskteki dosyaya dokunulmadı. Belgeniz kapatıldı ve yaptığınız düzenlemeler silindi.",
  "could not open {source:?} to save it: {e}": "kaydetmek için {source} açılamadı: {e}",
  "could not open {source:?} to read it back: {e}": "geri okumak için {source} açılamadı: {e}",
  "the proposed update could not be verified: {e} --- nothing was written":
    "önerilen güncelleme doğrulanamadı: {e} — hiçbir şey yazılmadı",
  "The PDF changed before the update could be saved. Nothing was written.":
    "Güncelleme kaydedilmeden önce PDF değişti. Hiçbir şey yazılmadı.",
  "The proposed PDF is too large to verify. Nothing was written.":
    "Oluşacak PDF doğrulanamayacak kadar büyük. Hiçbir şey yazılmadı.",
  "the proposed file has {pages} page(s) and should have {expected} --- nothing was written":
    "oluşacak dosyanın sayfa sayısı {pages}, olması gereken ise {expected} — hiçbir şey yazılmadı",
  "could not finish appending to {source:?}: {e}. The file may contain a partial update.":
    "{source} dosyasının sonuna ekleme tamamlanamadı: {e}. Dosyada yarım kalmış bir güncelleme olabilir.",
  "The saved PDF length could not be confirmed. Another program may have changed the file.":
    "Kaydedilen PDF’nin uzunluğu doğrulanamadı. Başka bir program dosyayı değiştirmiş olabilir.",
  "{target:?} is marked read-only, so tpdf cannot save over it --- nothing was changed. Use Save a copy, or clear the attribute and save again.":
    "{target} salt okunur olarak işaretli, bu yüzden tpdf üzerine kaydedemiyor — hiçbir şey değişmedi. Kopyasını kaydet komutunu kullanın ya da salt okunur özniteliğini kaldırıp yeniden kaydedin.",
  "tpdf cannot save over {target:?}: {e} --- nothing was changed. Use Save a copy, or close the program holding it and save again.":
    "tpdf {target} üzerine kaydedemiyor: {e} — hiçbir şey değişmedi. Kopyasını kaydet komutunu kullanın ya da dosyayı tutan programı kapatıp yeniden kaydedin.",
  "{source:?} stopped being the file it was while it was being opened to save --- nothing was written. Use Save a copy.":
    "{source} kaydetmek için açılırken başka bir dosya haline geldi — hiçbir şey yazılmadı. Kopyasını kaydet komutunu kullanın.",
  "tpdf could not tell which file {source:?} is, so it cannot promise a save would land there --- nothing was written. Use Save a copy.":
    "tpdf {source} yolunun hangi dosya olduğunu belirleyemedi; bu yüzden kaydın oraya gideceğine söz veremiyor — hiçbir şey yazılmadı. Kopyasını kaydet komutunu kullanın.",
  "{why} --- nothing was written, so the file on disk is untouched":
    "{why} — hiçbir şey yazılmadı, diskteki dosyaya dokunulmadı",
  "{source:?} stopped being the file it was while it was being saved --- something else renamed or removed it. The edits were written to the file that had that name when the save began, and nothing that has the name now was touched.":
    "{source} kaydedilirken başka bir dosya haline geldi — başka bir şey onu yeniden adlandırdı ya da sildi. Düzenlemeler, kaydetme başladığında bu adı taşıyan dosyaya yazıldı; şu anda bu adı taşıyan hiçbir şeye dokunulmadı.",
  "Image-only redaction requires the sandboxed rendering worker":
    "Yalnız görüntüden oluşan karartma, korumalı alanda çalışan görüntüleme işlemini gerektirir",
  "{label} is named as {length} bytes at {offset} in the merge, and only {handed} were handed over":
    "{label} birleştirmede {offset} konumunda {length} bayt olarak belirtildi, ama yalnız {handed} bayt verildi",
  "a merge was asked for with no documents to merge in":
    "birleştirme istendi ama birleştirilecek belge yok",
  "save this document before merging it --- it holds pages inserted from another document, and a merge cannot carry those yet":
    "birleştirmeden önce bu belgeyi kaydedin — başka bir belgeden eklenen sayfalar içeriyor ve birleştirme bunları henüz taşıyamıyor",
  "tpdf could not read back the document it just built: {e}":
    "tpdf az önce oluşturduğu belgeyi geri okuyamadı: {e}",
  "{label} is encrypted, and merging rewrites it --- which would silently remove that. Leave it out, or save an unencrypted copy of it first.":
    "{label} şifreli; birleştirme onu yeniden yazar — bu da şifrelemeyi sessizce kaldırırdı. Onu dışarıda bırakın ya da önce şifresiz bir kopyasını kaydedin.",
  "could not merge {label}: {why}": "{label} birleştirilemedi: {why}",
  "tpdf could not restore this document's encryption: {e}":
    "tpdf bu belgenin şifrelemesini geri yükleyemedi: {e}",
  "the merged document": "birleştirilen belge",
  "a document must keep at least one page": "belgede en az bir sayfa kalmalı",
  "This document is encrypted and tpdf could not unlock it, so it cannot be rewritten. Open it with its password first.":
    "Bu belge şifreli ve tpdf kilidini açamadı, bu yüzden yeniden yazılamıyor. Önce parolasıyla açın.",
  "the edits name page {page}, which this document does not have":
    "düzenlemeler {page}. sayfayı gösteriyor, bu belgede böyle bir sayfa yok",
  "the edits ask for a page {width} by {height} points, which is not a page this can write":
    "düzenlemeler {width} x {height} punto boyutunda bir sayfa istiyor; böyle bir sayfa yazılamaz",
  "the edits place a page from document {document}, which the save was not given":
    "düzenlemeler {document} numaralı belgeden bir sayfa yerleştiriyor, ama bu belge kayda verilmedi",
  "the edits place page {page} of a document with {has} page(s)":
    "düzenlemeler, {has} sayfalık bir belgenin {page}. sayfasını yerleştiriyor",
  "the edits place pages from another document, and that document was not handed to the save":
    "düzenlemeler başka bir belgeden sayfa yerleştiriyor, ama o belge kayda verilmedi",
  "the edits place pages from {count} other document(s), and the save was handed {handed}":
    "düzenlemeler başka belgelerden sayfa yerleştiriyor. Gereken belge sayısı: {count}, kayda verilen: {handed}",
  "{label} is encrypted, and inserting its pages would write them without that --- save an unencrypted copy of it and insert from that instead":
    "{label} şifreli; sayfalarını eklemek onları şifrelemesiz yazardı — şifresiz bir kopyasını kaydedin ve ondan ekleyin",
  "the edits change text in a document this save was not given":
    "düzenlemeler, bu kayda verilmeyen bir belgedeki metni değiştiriyor",
  "page {page} is named twice by the redaction plan":
    "karartma planında {page}. sayfa iki kez geçiyor",
  "a redaction names page {page} of a document that has {count}":
    "bir karartma {page}. sayfayı gösteriyor; belgedeki sayfa sayısı: {count}",
  "could not serialise {what}: {e}": "{what} yazıya dönüştürülemedi: {e}",
  "tpdf built {what} and then found it malformed, so nothing was written: {problems}":
    "tpdf oluşturduğu çıktıyı hatalı buldu, bu yüzden hiçbir şey yazılmadı. Çıktı: {what}. Sorunlar: {problems}",
  "pages {gone} and {shared} are the same page in this file, so page {again} cannot be removed on its own. Remove both, or keep both.":
    "{gone} ve {shared} numaralı sayfalar bu dosyada aynı sayfa; bu yüzden {again}. sayfa tek başına kaldırılamaz. İkisini de kaldırın ya da ikisini de tutun.",
  "page {page} of the edits was not imported": "düzenlemelerdeki {page}. sayfa içe aktarılmadı",
  "the edits change text on a page from document {file}, which the save was not given":
    "düzenlemeler {file} numaralı belgenin bir sayfasındaki metni değiştiriyor, ama bu belge kayda verilmedi",
  "the edits change text on page {page} of another document, which this save does not place":
    "düzenlemeler, başka bir belgenin bu kayıtta yerleştirilmeyen {page}. sayfasındaki metni değiştiriyor",
  "page {page} of another document is in this one {placed} times, and editing its text would change every one of them":
    "başka bir belgenin {page}. sayfası bu belgede {placed} kez var; metnini düzenlemek hepsini değiştirirdi",
  "could not insert the pages from another document: {why}":
    "diğer belgeden sayfalar eklenemedi: {why}",
  "pages {first} and {second} are the same page in this file, so they cannot be cropped differently. Crop them the same way, or leave both as they are.":
    "{first} ve {second} numaralı sayfalar bu dosyada aynı sayfa, bu yüzden farklı kırpılamaz. İkisini aynı şekilde kırpın ya da ikisini de olduğu gibi bırakın.",
  "{out:?} does not name a file to save to": "{out} kaydedilecek bir dosya adı belirtmiyor",
  "could not stage beside {out:?}: {e}": "{out} yanında geçici dosya hazırlanamadı: {e}",
  "could not flush {partial:?}: {e}": "{partial} diske yazılamadı: {e}",
  "could not find an unused temporary name beside {out:?} after {STAGING_ATTEMPTS} tries":
    "{out} yanında {STAGING_ATTEMPTS} denemede kullanılmayan bir geçici ad bulunamadı",
  "could not put {out:?} in place: {e}": "{out} yerine konamadı: {e}",
  // save/marks.rs
  "page {page} is the same page object as another page in this file, so a mark on it would appear on both. tpdf will not write it.":
    "{page}. sayfa bu dosyada başka bir sayfayla aynı sayfa nesnesi; bu yüzden üzerindeki bir işaret ikisinde de görünürdü. tpdf bunu yazmayacak.",
  "page {page:?} is not a dictionary: {e}": "sayfa {page} bir sözlük değil: {e}",
  "the comment being answered is not in this document any more: {e}":
    "yanıtlanan yorum artık bu belgede yok: {e}",
  "This comment is locked and cannot be deleted": "Bu yorum kilitli, silinemez",
  "The contents of this comment are locked": "Bu yorumun içeriği kilitli",
  "that comment is not an annotation": "bu yorum bir ek açıklama değil",
  "Invalid signature or picture raster in save plan":
    "Kayıt planındaki imza ya da resim görüntüsü geçersiz",
  "a mark on page {page} covers no area in that page's own space":
    "{page}. sayfadaki bir işaret o sayfanın kendi alanında yer kaplamıyor",
  "a form field in the save plan names no kind of field":
    "kayıt planındaki bir form alanı alan türü belirtmiyor",
  "The window reloaded while this document was opening.":
    "Bu belge açılırken pencere yeniden yüklendi.",
  "The link on page {page} points to a page outside this output.":
    "{page}. sayfadaki bağlantı bu çıktının dışındaki bir sayfayı gösteriyor.",
  "a link on page {page}: {why}": "{page}. sayfadaki bir bağlantı: {why}",
  "the comment being edited is not in this document any more: {e}":
    "düzenlenen yorum artık bu belgede yok: {e}",
  "the comment being deleted is not in this document any more: {e}":
    "silinen yorum artık bu belgede yok: {e}",
  "it goes to page {number}, and the document has {pages}":
    "{number}. sayfaya gidiyor, ama belgedeki sayfa sayısı: {pages}",
  "it goes nowhere: write a page number or a web address in its box":
    "hiçbir yere gitmiyor: kutusuna bir sayfa numarası ya da web adresi yazın",
  "a link goes to a page number, or to a web address starting with http://, https:// or mailto:":
    "bağlantı bir sayfa numarasına ya da http://, https:// veya mailto: ile başlayan bir adrese gider",
  "this page's /Annots is not an array: {e}": "bu sayfanın /Annots öğesi bir dizi değil: {e}",
  // save/signed.rs
  "the file on disk is not the one that was opened, so it was not signed --- reopen it to sign what is there now":
    "diskteki dosya açılan dosya değil, bu yüzden imzalanmadı — şimdiki halini imzalamak için yeniden açın",
  "the signed document is written as a new file --- choose a name other than the original's":
    "imzalı belge yeni bir dosya olarak yazılır — özgün addan farklı bir ad seçin",
  "could not write the signed document: {e}": "imzalı belge yazılamadı: {e}",
  // save_outside.rs: what the worker answered.
  "the worker checking the saved file did not answer within {seconds:.0} s, so the save could not be confirmed":
    "kaydedilen dosyayı denetleyen işlem {seconds} sn içinde yanıt vermedi, bu yüzden kayıt doğrulanamadı",
  "the worker could not take the document's password: {error}":
    "arka plan işlemi belgenin parolasını alamadı: {error}",
  "the worker answered the re-read with {reply}":
    "arka plan işlemi yeniden okumaya şu yanıtı verdi: {reply}",
  "no payload at all": "hiç veri yok",
  "the worker answered the validation data with {reply}":
    "arka plan işlemi doğrulama verisi isteğine şu yanıtı verdi: {reply}",
  "the worker answered the document timestamp with {reply}":
    "arka plan işlemi belge zaman damgası isteğine şu yanıtı verdi: {reply}",
  "the worker answered the survey of the signatures with {reply}":
    "arka plan işlemi imza incelemesine şu yanıtı verdi: {reply}",
  "the worker answered the signature check with {reply}":
    "arka plan işlemi imza denetimine şu yanıtı verdi: {reply}",
  "the worker answered the verification with {reply}":
    "arka plan işlemi doğrulamaya şu yanıtı verdi: {reply}",
  "the worker answered a password with {reply}":
    "arka plan işlemi parolaya şu yanıtı verdi: {reply}",
  "the worker abandoned the render": "arka plan işlemi görüntülemeden vazgeçti",
  "the worker holding this document is gone": "bu belgeyi tutan arka plan işlemi artık yok",
  "the worker reading the document did not answer within {seconds:.0} s":
    "belgeyi okuyan işlem {seconds} sn içinde yanıt vermedi",
  "worker returned {stated} tile bytes; expected {expected} within {capacity}":
    "arka plan işlemi {stated} karo baytı döndürdü; beklenen {expected}, sınır {capacity}",
  "the worker answered the print job's read-back with {reply}":
    "arka plan işlemi yazdırma işini geri okumaya şu yanıtı verdi: {reply}",
  "the worker reading the print job back did not answer within {seconds} s":
    "yazdırma işini geri okuyan işlem {seconds} sn içinde yanıt vermedi",
  "the worker answered the properties request with {reply}":
    "arka plan işlemi özellikler isteğine şu yanıtı verdi: {reply}",
  "the worker answered the image request with {reply}":
    "arka plan işlemi görüntü isteğine şu yanıtı verdi: {reply}",
  "the worker answered the signature request with {reply}":
    "arka plan işlemi imza isteğine şu yanıtı verdi: {reply}",
  "the worker answered with no payload at all": "arka plan işlemi hiç veri döndürmeden yanıt verdi",
  "Reopen the source before creating an image-only redaction":
    "Yalnız görüntüden oluşan karartma yapmadan önce kaynağı yeniden açın",
  "The source is too large or has changed since it was opened":
    "Kaynak çok büyük ya da açıldıktan sonra değişmiş",
  "The source changed. Reopen the document and try again":
    "Kaynak değişti. Belgeyi yeniden açıp tekrar deneyin",
  "the worker answered the pictures with {reply}":
    "arka plan işlemi resimler isteğine şu yanıtı verdi: {reply}",
  "the worker answered the picture with something else":
    "arka plan işlemi resim yerine başka bir şey döndürdü",
  "the worker stated a picture too large to hold":
    "arka plan işlemi tutulamayacak kadar büyük bir resim bildirdi",
  "the worker answered with a picture past its limits":
    "arka plan işlemi sınırlarını aşan bir resim döndürdü",
  "the worker answered the rewrite with {reply}":
    "arka plan işlemi yeniden yazmaya şu yanıtı verdi: {reply}",
  "the worker answered the merge with {reply}":
    "arka plan işlemi birleştirmeye şu yanıtı verdi: {reply}",
  "the worker answered the attachment with {reply}":
    "arka plan işlemi ek dosya isteğine şu yanıtı verdi: {reply}",
  "the worker answered the print job with {reply}":
    "arka plan işlemi yazdırma işine şu yanıtı verdi: {reply}",
  // save_order.rs
  "Apply or remove the pending redactions before saving this document in place.":
    "Bu belgeyi üzerine kaydetmeden önce bekleyen karartmaları uygulayın ya da kaldırın.",
  "there is nothing to save --- this document has no unsaved changes":
    "kaydedilecek bir şey yok — bu belgede kaydedilmemiş değişiklik yok",
  // redaction_steps.rs, commands/redact.rs
  "The fill did not run: {e}": "Dolgu işlemi çalışmadı: {e}",
  "Content removal finished, but the fill could not be saved: {why}":
    "İçerik kaldırma tamamlandı ama dolgu kaydedilemedi: {why}",
  "the redacted file could not be read back: {why}": "karartılan dosya geri okunamadı: {why}",
  "the redacted file could not be measured: {why}": "karartılan dosya ölçülemedi: {why}",
  "the redacted file is {len} bytes, which is more than fits here":
    "karartılan dosya {len} bayt; bu, buraya sığandan fazla",
  "nothing in this document is marked for removal":
    "bu belgede kaldırılmak üzere işaretlenmiş bir şey yok",
  "the form fields could not be read, so an answer under a marked area cannot be checked: {why}":
    "form alanları okunamadı, bu yüzden işaretli bir alanın altındaki yanıt denetlenemiyor: {why}",
  "the removed areas could not be checked, so the file cannot be shown clean: {e}":
    "kaldırılan alanlar denetlenemedi, bu yüzden dosyanın temiz olduğu gösterilemiyor: {e}",
  "The image-only copy did not run: {e}": "Yalnız görüntüden oluşan kopya işlemi çalışmadı: {e}",
  "the redaction did not run: {e}": "karartma çalışmadı: {e}",
  "the verification did not run: {e}": "doğrulama çalışmadı: {e}",
  "the file was written but could not be read back to check it: {why}":
    "dosya yazıldı ama denetlemek için geri okunamadı: {why}",
  "the redaction did not finish: {e}": "karartma tamamlanmadı: {e}",
  // commands/save.rs
  "the save did not run: {e}": "kaydetme çalışmadı: {e}",
  "the save did not finish: {e}": "kaydetme tamamlanmadı: {e}",
  "the extract did not run: {e}": "ayıklama çalışmadı: {e}",
  "the split did not run: {e}": "bölme çalışmadı: {e}",
  "the merge did not run: {e}": "birleştirme çalışmadı: {e}",
  "the document was not made: {e}": "belge oluşturulmadı: {e}",
  // pagetree.rs, merge.rs, sweep.rs
  "the page tree holds {count} pages and the renderer sees {page_count}":
    "sayfa ağacında {count} sayfa var, görüntüleyici ise {page_count} sayfa görüyor",
  "pages {first} and {second} are the same page in this file, so they cannot be turned differently. Turn them the same way, or leave both as they are.":
    "{first} ve {second} numaralı sayfalar bu dosyada aynı sayfa, bu yüzden farklı döndürülemez. İkisini aynı şekilde döndürün ya da ikisini de olduğu gibi bırakın.",
  "page {id:?}: the crop {want:?} is outside the page {media:?}":
    "sayfa {id}: {want} kırpması sayfanın ({media}) dışında",
  "no document catalog: {e}": "belge kataloğu yok: {e}",
  "no page tree: {e}": "sayfa ağacı yok: {e}",
  "the page tree root is not a dictionary: {e}": "sayfa ağacının kökü bir sözlük değil: {e}",
  "an object nests deeper than {limit} levels":
    "bir nesne {limit} düzeyden daha derine iç içe geçiyor",
  "it has no pages": "hiç sayfası yok",
  "no pages were asked for": "hiçbir sayfa istenmedi",
  "it has {count} pages, so there is no page {page}": "sayfa sayısı {count}; {page}. sayfa yok",
  "page {page} was asked for twice": "{page}. sayfa iki kez istendi",
  "object {object} cannot be renumbered past {by} without overflowing":
    "{object} numaralı nesne, taşma olmadan {by} değerinin ötesine yeniden numaralandırılamaz",
  "the page tree root has no kids: {e}": "sayfa ağacının kökünde alt öğe yok: {e}",
  // docgraph.rs
  "the document's bytes could not be read": "belgenin baytları okunamadı",
  // codes.rs and its reader in redaction_steps.rs: 2D codes in a redacted file.
  "QR code": "QR kodu",
  "Aztec code": "Aztec kodu",
  "Data Matrix code": "Data Matrix kodu",
  "PDF417 code": "PDF417 kodu",
  "two-dimensional code": "iki boyutlu kod",
  'page {n} has a {kind} that still carries "{first}", which the redaction removed; redact the code too':
    '{n}. sayfada, karartmayla kaldırılan "{first}" metnini hâlâ taşıyan bir kod var (türü: {kind}); kodu da karartın',
  'page {n} has a {kind} that still carries "{first}" and {others} more of what the redaction removed; redact the code too':
    '{n}. sayfada, karartmayla kaldırılan "{first}" metnini ve {others} öğeyi daha hâlâ taşıyan bir kod var (türü: {kind}); kodu da karartın',
  "page {n} has a {kind} whose content is not plain text, so whether it still carries what was removed could not be checked":
    "{n}. sayfada içeriği düz metin olmayan bir kod var (türü: {kind}); kaldırılanı hâlâ taşıyıp taşımadığı denetlenemedi",
  "page {n} has more than {MAX_CODES} codes, and the ones after those were not compared with what was removed":
    "{n}. sayfada {MAX_CODES} sınırından fazla kod var; sonrakiler kaldırılanla karşılaştırılmadı",
  "the codes on page {n} could not be read, so whether one still carries what was removed is not known: {e}":
    "{n}. sayfadaki kodlar okunamadı, bu yüzden birinin kaldırılanı hâlâ taşıyıp taşımadığı bilinmiyor: {e}",
  "a form field on page {number} still displays {needle}":
    "{number}. sayfadaki bir form alanı hâlâ {needle} gösteriyor",
  "a form field on page {number} is only partly covered by the redaction":
    "{number}. sayfadaki bir form alanı karartmanın yalnız bir bölümüyle kapatılmış",
  "a form field on page {number} could not be checked: {detail}":
    "{number}. sayfadaki bir form alanı denetlenemedi: {detail}",
  "a form widget could not be located on the saved page":
    "kaydedilen sayfada bir form bileşeni bulunamadı",
  "a form answer is partly clipped on the saved page":
    "kaydedilen sayfada bir form yanıtı kısmen kırpılmış",
  "a text match is partly clipped or could not be located on the saved page":
    "bir metin eşleşmesi kaydedilen sayfada kısmen kırpılmış ya da bulunamadı",
  "{needle} is also shown as text on {pages}, which no region marks; the image-only copy keeps it there as a picture":
    "{needle} hiçbir alanın işaretlemediği yerlerde de metin olarak görünüyor ({pages}); yalnız görüntüden oluşan kopya onu orada resim olarak tutar",
  "page {n} could not be searched for what was removed, so whether it still shows it is not known: {e}":
    "{n}. sayfada kaldırılan metin aranamadı, bu yüzden onu hâlâ gösterip göstermediği bilinmiyor: {e}",
  "the pages no region marks could not be searched for what was removed: {e}":
    "hiçbir alanın işaretlemediği sayfalarda kaldırılan metin aranamadı: {e}",
  "the codes on the page could not be read: {e}": "sayfadaki kodlar okunamadı: {e}",
  "the codes in the written file could not be checked, so the file cannot be shown clean: {e}":
    "yazılan dosyadaki kodlar denetlenemedi, bu yüzden dosyanın temiz olduğu gösterilemiyor: {e}",
  "no QR code or other 2D code was read in the file; if a page shows one, it was not compared with what was removed":
    "dosyada hiçbir QR kodu ya da başka 2D kod okunmadı; bir sayfada görünüyorsa kaldırılanla karşılaştırılmadı",
  "2D codes read in the file and compared with what was removed: {codes}; if the pages show more, the others were not compared":
    "dosyada okunup kaldırılanla karşılaştırılan 2D kodlar: {codes}; sayfalarda daha fazlası görünüyorsa diğerleri karşılaştırılmadı",
  "the page image is {got} values for {width} x {height}":
    "sayfa görüntüsü {width} x {height} için {got} değer içeriyor",
  "the written file could not be reopened to read the codes on its pages, so it cannot be shown clean: {reason}":
    "yazılan dosya, sayfalarındaki kodları okumak için yeniden açılamadı; bu yüzden temiz olduğu gösterilemiyor: {reason}",
} satisfies Record<string, Wording>;
