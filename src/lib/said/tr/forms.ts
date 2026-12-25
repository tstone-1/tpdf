/** Forms, fields, marks and the edit model: `forms.rs`, `formfields.rs`,
 * `formedit.rs`, `edits.rs`, `docmodel.rs`, and the picture, region,
 * attachment and image-page commands beside them. */

import type { Wording } from "../de";

/** The kinds `formfields::placed` names, in Turkish. */
const KIND: Record<string, string> = {
  checkbox: "onay kutusu",
  "radio button": "seçenek düğmesi",
  "signature field": "imza alanı",
  "text field": "metin alanı",
};

export default {
  "the {format} colour profile does not match its samples":
    "{format} renk profili örnek verileriyle uyuşmuyor",
  "the {format} colour profile could not be read: {e}": "{format} renk profili okunamadı: {e}",
  "the {format} colour profile could not be applied: {e}":
    "{format} renk profili uygulanamadı: {e}",
  "the PNG colour calibration is invalid": "PNG renk kalibrasyonu geçersiz",
  "the JPEG colour profile is incomplete": "JPEG renk profili eksik",
  // formfields.rs
  "`{name}`: a text size is {least} to {most} points, and is left out for one that follows the field":
    "`{name}`: yazı boyutu {least} ile {most} punto arasındadır; alana göre ayarlanacaksa belirtilmez",
  "`{name}`: a signature field has no text to size":
    "`{name}`: imza alanında boyutlandırılacak metin yok",
  "`{name}`: a box or a button has no text to size":
    "`{name}`: kutuda ya da düğmede boyutlandırılacak metin yok",
  "`{name}`: only a text field has a default value":
    "`{name}`: yalnız metin alanının varsayılan değeri olur",
  "`{name}` takes one line, and its default value has several":
    "`{name}` tek satır alır, varsayılan değeri ise birden çok satır",
  "`{name}`: the default value has {holds} characters, which is more than the field takes":
    "`{name}`: varsayılan değerde {holds} karakter var; alan bu kadarını almaz",
  "`{name}`: its default value: {why}": "`{name}`: varsayılan değer: {why}",
  "`{name}`: only a text field has a most characters":
    "`{name}`: karakter sınırı yalnız metin alanında olur",
  "`{name}`: the most characters is a number from 1 to 16384":
    "`{name}`: karakter sınırı 1 ile 16384 arasında bir sayıdır",
  "`{name}`: a box or a button has no text to align":
    "`{name}`: kutuda ya da düğmede hizalanacak metin yok",
  "`{name}`: a signature field has no text to align":
    "`{name}`: imza alanında hizalanacak metin yok",
  "`{name}`: a signature field that is read-only could not be signed":
    "`{name}`: salt okunur bir imza alanı imzalanamazdı",
  "`{name}`: a radio button has one value": "`{name}`: seçenek düğmesinin tek bir değeri olur",
  "`{name}`: `Off` is what a group holds when nothing is chosen, so no button can have it as its value":
    "`{name}`: `Off`, hiçbir şey seçilmediğinde grubun tuttuğu değerdir; bu yüzden hiçbir düğmenin değeri olamaz",
  "`{name}`: only a dropdown has choices": "`{name}`: yalnız açılır listenin seçenekleri olur",
  "`{name}`: a dropdown needs at least one choice":
    "`{name}`: açılır listede en az bir seçenek olmalı",
  "`{name}`: {count} choices is more than the {MAX_OPTIONS} a dropdown offers":
    "`{name}`: {count} seçenek, açılır listenin {MAX_OPTIONS} seçenek sınırını aşıyor",
  "`{name}`: a choice cannot be empty": "`{name}`: seçenek boş olamaz",
  "`{name}`: the choice `{option}` begins or ends with a space":
    "`{name}`: `{option}` seçeneği boşlukla başlıyor ya da bitiyor",
  "`{name}`: a choice cannot contain a control character":
    "`{name}`: seçenekte denetim karakteri olamaz",
  "`{name}`: a choice is at most {MAX_OPTION} characters":
    "`{name}`: bir seçenek en çok {MAX_OPTION} karakter olabilir",
  "`{name}`: the choice `{option}` is there twice":
    "`{name}`: `{option}` seçeneği iki kez yazılmış",
  "a field needs a name": "alanın bir adı olmalı",
  "the name `{name}` begins or ends with a space": "`{name}` adı boşlukla başlıyor ya da bitiyor",
  "the name `{name}` contains a period, which a form uses to separate a field from the group it is in":
    "`{name}` adında nokta var; formlarda nokta, alanı bulunduğu gruptan ayırır",
  "a field's name cannot contain a control character": "alan adında denetim karakteri olamaz",
  "a field's name is at most {MAX_NAME} characters": "alan adı en çok {MAX_NAME} karakter olabilir",
  "`{name}`: its rectangle is not four numbers": "`{name}`: dikdörtgeni dört sayıdan oluşmuyor",
  "`{name}`: {width} by {height} points is too small --- a {kind} needs at least {least} by {least_high}":
    (a) =>
      `\`${a.name}\`: ${a.width} x ${a.height} punto çok küçük — ${KIND[a.kind!] ?? a.kind} için en az ${a.least} x ${a.least_high} gerekir`,
  "`{name}`: its rectangle is not inside page {page}, which is {width} by {height} points":
    "`{name}`: dikdörtgeni sayfanın içinde değil. Sayfa: {page}, boyutu {width} x {height} punto",
  "{count} fields is more than the {MAX_NEW} one call adds":
    "{count} alan, tek seferde eklenebilecek {MAX_NEW} alan sınırını aşıyor",
  "`{name}`: the form already has a field of this name":
    "`{name}`: formda bu adda bir alan zaten var",
  "`{name}` is named more than once": "`{name}` adı birden çok kez verilmiş",
  "`{name}`: the group already has a button with the value `{value}`":
    "`{name}`: grupta değeri `{value}` olan bir düğme zaten var",
  "`{name}`: a radio button takes no characters, so it has no most":
    "`{name}`: seçenek düğmesine karakter yazılmaz, bu yüzden karakter sınırı olmaz",
  "`{name}`: a checkbox takes no characters, so it has no most":
    "`{name}`: onay kutusuna karakter yazılmaz, bu yüzden karakter sınırı olmaz",
  "`{name}`: a signature field takes no characters, so it has no most":
    "`{name}`: imza alanına karakter yazılmaz, bu yüzden karakter sınırı olmaz",
  "`{name}`: a dropdown takes one of its choices, so it has no most characters":
    "`{name}`: açılır liste seçeneklerinden birini alır, bu yüzden karakter sınırı olmaz",
  "This text matches an option code. Select the option from the list.":
    "Bu metin bir seçenek koduyla eşleşiyor. Seçeneği listeden seçin.",
  "`{name}`: there is no page {page}; the document has {count}":
    "`{name}`: {page}. sayfa yok; belgedeki sayfa sayısı: {count}",
  "the document's form is not a dictionary": "belgenin formu bir sözlük değil",
  "/{key} is not a list": "/{key} bir liste değil",
  "`{name}`: a field of this kind needs at least {least} by {least_high} points":
    "`{name}`: bu türde bir alan için en az {least} x {least_high} punto gerekir",
  "a signature field's rectangle is not four numbers":
    "imza alanının dikdörtgeni dört sayıdan oluşmuyor",
  // forms.rs
  "A choice option is not a text string": "Bir seçenek metin dizesi değil",
  "This form contains an oversized option": "Bu formda aşırı büyük bir seçenek var",
  "Invalid choice options": "Seçenekler geçersiz",
  "This form exceeds the option limit": "Bu form seçenek sınırını aşıyor",
  "Invalid choice export/label pair": "Seçenek değeri/etiket çifti geçersiz",
  "This form exceeds the option text limit": "Bu form seçenek metni sınırını aşıyor",
  "This form exceeds the selection limit": "Bu form seçim sınırını aşıyor",
  "A choice with duplicate export values has no valid selection indices":
    "Değerleri yinelenen bir seçim listesinin geçerli seçim sıra numaraları yok",
  "The saved choice is absent from its options": "Kayıtlı seçim, seçenekler arasında yok",
  "A radio button has no appearance states": "Bir seçenek düğmesinin görünüm durumu yok",
  "The radio group's export values do not match its widgets":
    "Seçenek grubunun değerleri bileşenleriyle uyuşmuyor",
  "A radio button has ambiguous appearance states":
    "Bir seçenek düğmesinin görünüm durumları belirsiz",
  "A radio button is missing an appearance": "Bir seçenek düğmesinin görünümü eksik",
  "A radio button appearance is not a stream": "Bir seçenek düğmesinin görünümü akış nesnesi değil",
  "Could not read the document catalog: {e}": "Belge kataloğu okunamadı: {e}",
  "the form field tree could not be read": "form alanı ağacı okunamadı",
  "Could not read the form dictionary: {e}": "Form sözlüğü okunamadı: {e}",
  "XFA forms are not supported": "XFA formları desteklenmiyor",
  "This form exceeds the field-tree limit": "Bu form alan ağacı sınırını aşıyor",
  "This form exceeds the annotation limit": "Bu form ek açıklama sınırını aşıyor",
  "A widget has no field": "Bir form bileşeninin alanı yok",
  "A widget is outside the form field tree": "Bir form bileşeni form alanı ağacının dışında",
  "This form contains an oversized answer": "Bu formda aşırı büyük bir yanıt var",
  "A form widget has no rectangle": "Bir form bileşeninin dikdörtgeni yok",
  "Invalid form widget rectangle": "Form bileşeninin dikdörtgeni geçersiz",
  "Invalid form widget coordinate": "Form bileşeninin koordinatı geçersiz",
  "Invalid form widget bounds": "Form bileşeninin sınırları geçersiz",
  "Cyclic form field ancestry": "Form alanlarının üst öğe zinciri döngü içeriyor",
  "Unreadable form field": "Form alanı okunamıyor",
  "This form contains an oversized field name": "Bu formda aşırı uzun bir alan adı var",
  "This form exceeds the text limit": "Bu form metin sınırını aşıyor",
  "This signature field contains an unreadable value": "Bu imza alanında okunamayan bir değer var",
  "This field type is not supported yet": "Bu alan türü henüz desteklenmiyor",
  "This field is read-only": "Bu alan salt okunur",
  "Password fields are not supported yet": "Parola alanları henüz desteklenmiyor",
  "File-select fields are not supported yet": "Dosya seçme alanları henüz desteklenmiyor",
  "Comb fields are not supported yet": "Tarak (comb) alanları henüz desteklenmiyor",
  "Rich-text fields are not supported yet": "Zengin metin alanları henüz desteklenmiyor",
  "This field is hidden": "Bu alan gizli",
  "This form exceeds the widget limit": "Bu form bileşen sınırını aşıyor",
  "Another program saved this group with its answer drawn in, so it can be read and not changed":
    "Başka bir program bu grubu yanıtı içine çizilmiş olarak kaydetmiş; bu yüzden okunabilir ama değiştirilemez",
  "Choose one available radio button": "Kullanılabilir seçenek düğmelerinden birini seçin",
  "Choose available options without duplicates": "Kullanılabilir seçeneklerden, yinelemeden seçin",
  "This option uses characters that cannot be saved visibly":
    "Bu seçenekteki karakterler görünür biçimde kaydedilemiyor",
  "The answer does not match the field type": "Yanıt alanın türüne uymuyor",
  "A form answer is limited to 16 KB": "Form yanıtı en çok 16 KB olabilir",
  "This answer exceeds the field's maximum length": "Bu yanıt alanın en fazla uzunluğunu aşıyor",
  "This field supports Western European characters only":
    "Bu alan yalnız Batı Avrupa karakterlerini destekliyor",
  "This field accepts one line only": "Bu alan tek satır kabul ediyor",
  "The options do not fit visibly in this field": "Seçenekler bu alana görünür biçimde sığmıyor",
  "This list uses characters that cannot be saved visibly":
    "Bu listedeki karakterler görünür biçimde kaydedilemiyor",
  "The answer does not fit visibly in this field": "Yanıt bu alana görünür biçimde sığmıyor",
  "An empty option prevents clearing this inherited choice":
    "Boş bir seçenek, devralınan bu seçimin temizlenmesini engelliyor",
  "Duplicate form answer": "Aynı form yanıtı iki kez verilmiş",
  "The form field is no longer in this document": "Form alanı artık bu belgede değil",
  "Shared checkboxes have incompatible on states":
    "Ortak onay kutularının işaretli durumları uyumsuz",
  // formedit.rs
  "`{name}`: a tooltip is at most {MAX_TOOLTIP} characters":
    "`{name}`: araç ipucu en çok {MAX_TOOLTIP} karakter olabilir",
  "`{name}`: a tooltip cannot contain a control character":
    "`{name}`: araç ipucunda denetim karakteri olamaz",
  "`{name}`: the most characters is a number up to {MAX_LENGTH}":
    "`{name}`: karakter sınırı en çok {MAX_LENGTH} olabilir",
  "`{name}`: a text size is {least} to {most} points, or nought for one that follows the field":
    "`{name}`: yazı boyutu {least} ile {most} punto arasındadır; alana göre ayarlanacaksa sıfır girilir",
  "`{name}`: a default value is at most {MAX_LENGTH} characters":
    "`{name}`: varsayılan değer en çok {MAX_LENGTH} karakter olabilir",
  "`{name}`: a default value cannot contain a control character":
    "`{name}`: varsayılan değerde denetim karakteri olamaz",
  "`{name}`: only a radio button has a value it gives its group":
    "`{name}`: yalnız seçenek düğmesinin grubuna verdiği bir değer olur",
  "`{name}`: this group lists what its buttons export, so tpdf cannot change its button list":
    "`{name}`: bu grup, düğmelerinin dışa aktardığı değerleri listeliyor; bu yüzden tpdf düğme listesini değiştiremez",
  "`{name}` keeps its value: {reason}": "`{name}` değerini koruyor: {reason}",
  "`{name}` keeps its value: the group lists what its buttons export, which tpdf does not rewrite":
    "`{name}` değerini koruyor: grup, düğmelerinin dışa aktardığı değerleri listeliyor ve tpdf bu listeyi yeniden yazmıyor",
  "a radio button is not among its group's states":
    "bir seçenek düğmesi, grubunun durumları arasında yok",
  "`{name}` keeps its value: another button of the group has the same one, and they are chosen together":
    "`{name}` değerini koruyor: gruptaki başka bir düğmenin değeri de aynı ve ikisi birlikte seçiliyor",
  "`{name}`: a field of this kind is at least {least} by {least_high} points":
    "`{name}`: bu türde bir alan en az {least} x {least_high} punto olmalı",
  "`{name}`: its page is no longer in this document": "`{name}`: sayfası artık bu belgede değil",
  "the field's page is no longer in this document": "alanın sayfası artık bu belgede değil",
  "the field's page lists no annotations": "alanın sayfasında ek açıklama listesi yok",
  "the page's annotations could not be changed": "sayfanın ek açıklamaları değiştirilemedi",
  "the field lists no widgets": "alanın bileşen listesi yok",
  "the field's widgets could not be changed": "alanın bileşenleri değiştirilemedi",
  "the form's field list could not be found": "formun alan listesi bulunamadı",
  "the form's field list could not be changed": "formun alan listesi değiştirilemedi",
  "`{name}` holds {holds} characters, which is more than the {most} it would take":
    "`{name}` alanında {holds} karakter var; yeni sınır olan {most} karakteri aşıyor",
  "`{name}`: only a text field or a field of choices has text to align":
    "`{name}`: yalnız metin alanında ya da seçim listesinde hizalanacak metin olur",
  "The character limit is inherited and cannot be cleared on this field":
    "Karakter sınırı devralınmış; bu alanda kaldırılamaz",
  "`{name}`: the default value is longer than the new character limit":
    "`{name}`: varsayılan değer yeni karakter sınırından uzun",
  "The existing choices have repeated labels, so their export values cannot be matched safely":
    "Mevcut seçeneklerde yinelenen etiketler var, bu yüzden değerleri güvenle eşleştirilemiyor",
  "`{name}`: only a field of choices has choices":
    "`{name}`: yalnız seçim listesinin seçenekleri olur",
  "`{name}`: only a text field or a field of choices has a text size":
    "`{name}`: yalnız metin alanının ya da seçim listesinin yazı boyutu olur",
  "`{name}` keeps its alignment, text size, default value and choices: {reason}, so tpdf cannot redraw it":
    "`{name}` alanının hizalaması, yazı boyutu, varsayılan değeri ve seçenekleri korunuyor: {reason}; bu yüzden tpdf alanı yeniden çizemiyor",
  "{count} field changes is more than the {MAX_EDITS} one save makes":
    "{count} alan değişikliği, tek kayıtta yapılabilecek {MAX_EDITS} değişiklik sınırını aşıyor",
  "a form field is changed twice": "bir form alanı iki kez değiştirilmiş",
  "`{name}` is a signed signature field, which tpdf does not move, rename or remove":
    "`{name}` imzalanmış bir imza alanı; tpdf böyle bir alanı taşımaz, yeniden adlandırmaz ve kaldırmaz",
  "`{name}` is given two sets of properties": "`{name}` için iki ayrı özellik kümesi verilmiş",
  "`{name}` is given two names": "`{name}` için iki ad verilmiş",
  "`{name}` can be moved and not resized: {reason}, so tpdf cannot redraw it":
    "`{name}` taşınabilir ama yeniden boyutlandırılamaz: {reason}; bu yüzden tpdf alanı yeniden çizemiyor",
  "Invalid widget pages for a shared field change":
    "Ortak bir alan değişikliği için bileşen sayfaları geçersiz",
  "Could not check every field name in this form": "Bu formdaki alan adlarının tümü denetlenemedi",
  "`{name}`: another field has this name": "`{name}`: başka bir alan bu adı taşıyor",
  // edits.rs
  "a page cannot be {bad} points": "sayfa {bad} punto olamaz",
  "the file chosen for that insert is no longer open ({pending})":
    "bu ekleme için seçilen dosya artık açık değil ({pending})",
  "a mark is four numbers per rectangle, and this has {count}":
    "işarette her dikdörtgen dört sayıdan oluşur; buradaki sayı adedi: {count}",
  "a stroke is two numbers per point, and one of these has {count}":
    "çizimde her nokta iki sayıdan oluşur; çizgilerden birindeki sayı adedi: {count}",
  "a mark cannot have a corner at {bad}": "işaretin köşesi {bad} konumunda olamaz",
  "The picture is empty, invalid or too large": "Resim boş, geçersiz ya da çok büyük",
  "The signature image is empty, invalid or too large": "İmza resmi boş, geçersiz ya da çok büyük",
  "a redaction cannot have a corner at {bad}": "karartmanın köşesi {bad} konumunda olamaz",
  "stroke {past} of a drawing that has {held}, so this gesture was aimed at something else":
    "{held} çizgisi olan bir çizimde {past} numaralı çizgi istendi; demek ki bu hareket başka bir şeye yönelikti",
  "that comment has no object to write over": "bu yorumun üzerine yazılacak bir nesnesi yok",
  "that comment has no object to remove": "bu yorumun kaldırılacak bir nesnesi yok",
  "the fields are already to be tabbed through in reading order":
    "alanlarda zaten okuma sırasıyla sekme yapılacak",
  "that is not a form field placed in this document":
    "bu, bu belgeye yerleştirilmiş bir form alanı değil",
  "that changes nothing about the field": "bu işlem alanda hiçbir şeyi değiştirmiyor",
  "a mark cannot be moved by ({dx}, {dy})": "işaret ({dx}, {dy}) kadar taşınamaz",
  "nothing was selected to arrange": "düzenlenecek hiçbir şey seçilmedi",
  "{count} marks is more than the {MAX_ARRANGED} one arrangement moves":
    "{count} işaret, tek düzenlemede taşınabilecek {MAX_ARRANGED} işaret sınırını aşıyor",
  "an arrangement is one gesture and this one has no name":
    "düzenleme tek bir harekettir ve bunun adı yok",
  "mark {mark} is placed twice": "{mark} numaralı işaret iki kez yerleştirilmiş",
  "mark {mark} is not a picture": "{mark} numaralı işaret resim değil",
  "no field was named to change": "değiştirilecek alan belirtilmedi",
  "{count} fields is more than the {MAX_ARRANGED} one change moves":
    "{count} alan, tek değişiklikte taşınabilecek {MAX_ARRANGED} alan sınırını aşıyor",
  "a change to several fields is one gesture and this one has no name":
    "birden çok alanda yapılan değişiklik tek bir harekettir ve bunun adı yok",
  "that field has no object to change": "bu alanın değiştirilecek bir nesnesi yok",
  "that rectangle covers nothing": "bu dikdörtgen hiçbir şeyi kapsamıyor",
  "no pages were named": "sayfa belirtilmedi",
  "this document has {count} pages": "bu belgede {count} sayfa var",
  "page {page} was named twice": "{page}. sayfa iki kez belirtildi",
  "the pages are not in document order": "sayfalar belge sırasında değil",
  "`{name}`: another field placed here has this name":
    "`{name}`: buraya yerleştirilen başka bir alan bu adı taşıyor",
  "`{name}`: another button of this group has the value `{value}`":
    "`{name}`: bu gruptaki başka bir düğmenin değeri `{value}`",
  "save or undo redactions before editing text":
    "metni düzenlemeden önce karartmaları kaydedin ya da geri alın",
  "save or undo text edits before redacting":
    "karartmadan önce metin düzenlemelerini kaydedin ya da geri alın",
  "text changed since it was selected": "metin seçildikten sonra değişti",
  "text edit history is full": "metin düzenleme geçmişi dolu",
  "text edit history is full; save and reopen before continuing":
    "metin düzenleme geçmişi dolu; devam etmeden önce kaydedip yeniden açın",
  "text no longer belongs to this page": "metin artık bu sayfaya ait değil",
  "text replacement exceeds its limit": "metin değiştirme sınırını aşıyor",
  "too many text replacements": "çok fazla metin değiştirme var",
  "no such page": "böyle bir sayfa yok",
  "that page has been deleted": "bu sayfa silinmiş",
  "a page cannot be moved after itself": "sayfa kendisinden sonraya taşınamaz",
  "a document of one page has no order to reverse":
    "tek sayfalık belgede tersine çevrilecek bir sıra yok",
  "that crop encloses no area": "bu kırpma alan içermiyor",
  "a page must have a width and a height": "sayfanın bir genişliği ve yüksekliği olmalı",
  "a blank page has nothing to crop to": "boş sayfada kırpılacak bir şey yok",
  "a blank page has nothing to remove": "boş sayfada kaldırılacak bir şey yok",
  "choose at least one page to insert": "eklemek için en az bir sayfa seçin",
  "that document has {pages} pages, so there is no page {number}":
    "o belgede {pages} sayfa var; {number}. sayfa yok",
  "page {number} was chosen twice --- insert it once, then insert it again":
    "{number}. sayfa iki kez seçildi — bir kez ekleyin, sonra yeniden ekleyin",
  "no such inserted pages": "böyle eklenmiş sayfalar yok",
  "that page of the other document is in this one twice, and an edit would appear in both --- delete one of them, then edit the other":
    "diğer belgenin o sayfası bu belgede iki kez var ve bir düzenleme ikisinde de görünürdü — birini silin, sonra ötekini düzenleyin",
  "page {number} of that document already has edited text in this one, and inserting it again would show the edit twice --- undo the edit, or insert a different page":
    "o belgenin {number}. sayfasındaki metin bu belgede zaten düzenlenmiş; sayfayı yeniden eklemek düzenlemeyi iki kez gösterirdi — düzenlemeyi geri alın ya da başka bir sayfa ekleyin",
  "Comments from an inserted document cannot be edited here. Save and reopen the combined document first.":
    "Eklenen bir belgeden gelen yorumlar burada düzenlenemez. Önce birleştirilmiş belgeyi kaydedip yeniden açın.",
  "that page came from another document, and tpdf can only remove content from the pages of the file you opened --- save this document, reopen it, and redact there":
    "bu sayfa başka bir belgeden geldi; tpdf yalnız açtığınız dosyanın sayfalarından içerik kaldırabilir — bu belgeyi kaydedin, yeniden açın ve karartmayı orada yapın",
  "no such mark": "böyle bir işaret yok",
  "that mark has already been removed": "bu işaret zaten kaldırılmış",
  "that mark covers nothing": "bu işaret hiçbir şeyi kapsamıyor",
  "a {kind:?} mark cannot carry the strokes it was sent with":
    "{kind} türündeki bir işaret, birlikte gönderilen çizgileri taşıyamaz",
  "a {kind:?} mark cannot carry the stamp name it was sent with":
    "{kind} türündeki bir işaret, birlikte gönderilen damga adını taşıyamaz",
  "a {kind:?} mark cannot carry the form field kind it was sent with":
    "{kind} türündeki bir işaret, birlikte gönderilen form alanı türünü taşıyamaz",
  "a {kind:?} mark cannot answer a comment": "{kind} türündeki bir işaret bir yoruma yanıt veremez",
  "delete your reply to that comment first, then the comment":
    "önce o yoruma verdiğiniz yanıtı, sonra yorumu silin",
  "no such redaction": "böyle bir karartma yok",
  "that redaction has already been removed": "bu karartma zaten kaldırılmış",
  "that region covers nothing": "bu alan hiçbir şeyi kapsamıyor",
  "that note is {chars} characters, and a note holds at most {most}":
    "bu not {chars} karakter; bir not en çok {most} karakter alır",
  "this comment contains a character that cannot be formatted":
    "bu yorumda biçimlendirilemeyen bir karakter var",
  "the formatting selection is outside the comment or invalid":
    "biçimlendirme seçimi yorumun dışında ya da geçersiz",
  "no open document {doc}": "şu kimlikle açık belge yok: {doc}",
  // commands/edit.rs, taborder.rs
  "a picture is sent as bytes": "resim bayt olarak gönderilir",
  "clipboard marks are sent as bytes": "panodaki işaretler bayt olarak gönderilir",
  "invalid clipboard mark data": "panodaki işaret verisi geçersiz",
  "the pasted pictures exceed the document's picture limit":
    "yapıştırılan resimler belgenin resim sınırını aşıyor",
  "the picture could not be read: {e}": "resim okunamadı: {e}",
  "the picture was not read: {e}": "resim okunmadı: {e}",
  "The picture was not saved: {why}": "Resim kaydedilmedi: {why}",
  "The region was not copied: {why}": "Alan kopyalanmadı: {why}",
  "the picture could not be read": "resim okunamadı",
  "the main thread did not answer.": "ana iş parçacığı yanıt vermedi.",
  "The region is copied by the web view on this platform.":
    "Bu platformda alanı web görünümü kopyalar.",
  "The graphic was not saved: {why}": "Grafik kaydedilmedi: {why}",
  "The graphic was not saved: no format was chosen.": "Grafik kaydedilmedi: biçim seçilmedi.",
  "The graphic was not copied: {why}": "Grafik kopyalanmadı: {why}",
  "The graphic is copied by the web view on this platform.":
    "Bu platformda grafiği web görünümü kopyalar.",
  "The attachment was not saved: {e}": "Ek dosya kaydedilmedi: {e}",
  "its render was abandoned.": "görüntüleme işleminden vazgeçildi.",
  // commands/edit.rs, pagecopy.rs: Copy page for PowerPoint
  "Save your changes before copying this page for PowerPoint.":
    "Bu sayfayı PowerPoint için kopyalamadan önce değişikliklerinizi kaydedin.",
  "The page was not copied: {why}": "Sayfa kopyalanmadı: {why}",
  "Windows could not read the picture.": "Windows resmi okuyamadı.",
  "another program is holding the clipboard.": "panoyu başka bir program tutuyor.",
  "the clipboard refused it.": "pano bunu kabul etmedi.",
  "A page is copied for PowerPoint on Windows only.":
    "Sayfa PowerPoint için yalnız Windows’ta kopyalanır.",
  "a page is copied for PowerPoint on Windows only":
    "sayfa PowerPoint için yalnız Windows’ta kopyalanır",
  "the PDF engine is not loaded in this process": "PDF motoru bu işlemde yüklü değil",
  "the PDF engine cannot draw a metafile": "PDF motoru metafile çizemiyor",
  "the PDF engine refused to draw a metafile": "PDF motoru metafile çizmeyi reddetti",
  "the picture dimensions cannot be represented in a Windows metafile":
    "resmin boyutları bir Windows metafile içinde gösterilemiyor",
  "Windows would not start a picture": "Windows resim oluşturmayı başlatmadı",
  "Windows would not finish the picture": "Windows resmi tamamlamadı",
  "Windows could not draw the page picture": "Windows sayfa resmini çizemedi",
  "Windows could not draw the page text": "Windows sayfa metnini çizemedi",
  "could not inspect the page text for copying": "kopyalamak için sayfa metni incelenemedi",
  "Windows would not read the picture back": "Windows resmi geri okumadı",
  "the page is too detailed to copy as a picture":
    "sayfa, resim olarak kopyalanamayacak kadar ayrıntılı",
  "the worker claimed more bytes than its mapping holds":
    "arka plan işlemi, eşlemesinin alabileceğinden fazla bayt bildirdi",
  "the document has no bytes to open again": "belgenin yeniden açılacak baytları yok",
  "the picture was not used: {why}": "resim kullanılmadı: {why}",
  "the page lists no annotations": "sayfada ek açıklama listesi yok",
  // attachments.rs
  "external attachment streams are unsupported": "harici ek dosya akışları desteklenmiyor",
  "invalid attachment filters": "ek dosya süzgeçleri geçersiz",
  "invalid attachment filter parameters": "ek dosya süzgeç parametreleri geçersiz",
  "attachment exceeds its size limit": "ek dosya boyut sınırını aşıyor",
  "invalid LZW EarlyChange": "LZW EarlyChange değeri geçersiz",
  "incomplete ASCIIHex attachment": "ASCIIHex ek dosyası eksik",
  "incomplete RunLength attachment": "RunLength ek dosyası eksik",
  "unsupported attachment filter": "ek dosya süzgeci desteklenmiyor",
  "invalid attachment predictor dimensions": "ek dosyanın predictor boyutları geçersiz",
  "invalid attachment predictor rows": "ek dosyanın predictor satırları geçersiz",
  "incomplete or invalid LZW attachment": "LZW ek dosyası eksik ya da geçersiz",
  "Attachment {number} is outside the incomplete attachment list.":
    "{number} numaralı ek dosya, eksik ek dosya listesinde yok.",
  "The document has no attachment {number} (it has {count}).":
    "Belgede {number} numaralı ek dosya yok (ek dosya sayısı: {count}).",
  "{name} holds no file to save.": "{name} kaydedilecek bir dosya içermiyor.",
  "{name} could not be decoded within {mib} MiB: {why}":
    "{name} {mib} MiB sınırı içinde çözülemedi: {why}",
  "The attachment was not saved: that is the document it comes from.":
    "Ek dosya kaydedilmedi: hedef, ek dosyanın geldiği belgenin kendisi.",
  "The attachment was not saved: {path} names no file.":
    "Ek dosya kaydedilmedi: {path} bir dosya adı belirtmiyor.",
  "the document is too large to read": "belge okunamayacak kadar büyük",
  "the worker said {count} bytes and the file holds {held}":
    "arka plan işlemi {count} bayt bildirdi, dosyada ise {held} bayt var",
  "Reopen the document before saving an attachment":
    "Ek dosyayı kaydetmeden önce belgeyi yeniden açın",
  "The attachment was not saved to {path}: {why}": "Ek dosya şuraya kaydedilmedi: {path}: {why}",
  // imagepages.rs: each `it ...` is the reason after "{label} cannot be used:"
  "a resolution of {dpi} DPI is outside {least:.0} to {most:.0}":
    "{dpi} DPI çözünürlük, {least} ile {most} aralığının dışında",
  "it has no pixels": "hiç pikseli yok",
  "it is {width} x {height} pixels, and tpdf takes pictures up to {megapixels} megapixels and {MAX_SIDE} pixels a side":
    "boyutu {width} x {height} piksel; tpdf en çok {megapixels} megapiksel ve kenar başına {MAX_SIDE} piksel olan resimleri alır",
  "it is not a complete JPEG image": "tam bir JPEG resmi değil",
  "it is a JPEG with more than eight bits a sample":
    "örnek başına sekiz bitten fazlasını kullanan bir JPEG",
  "it is a lossless or arithmetic-coded JPEG, which PDF readers do not display":
    "kayıpsız ya da aritmetik kodlamalı bir JPEG; PDF okuyucular bunu göstermez",
  "it is a CMYK JPEG, which tpdf does not place yet; save it as RGB":
    "CMYK bir JPEG; tpdf bunu henüz yerleştiremiyor. RGB olarak kaydedin",
  "it is a JPEG with {other} colour components": "{other} renk bileşenli bir JPEG",
  "it does not decode: {e}": "kodu çözülemiyor: {e}",
  "its header and its picture disagree about its size": "başlığı ile resmin boyutu uyuşmuyor",
  "its pixels could not be compressed: {e}": "pikselleri sıkıştırılamadı: {e}",
  "it is not a complete PNG image": "tam bir PNG resmi değil",
  "it is larger than its header says": "başlığında yazandan büyük",
  "it could not be read as eight-bit samples": "sekiz bitlik örnekler olarak okunamadı",
  "its palette could not be expanded": "renk paleti açılamadı",
  "it is not the size its header says": "boyutu başlığında yazanla aynı değil",
  "it is not a PNG or JPEG image": "PNG ya da JPEG resmi değil",
  "{chosen} pictures were chosen, and tpdf makes a document from at most {MAX_IMAGES} at once":
    "{chosen} resim seçildi; tpdf tek seferde en çok {MAX_IMAGES} resimden belge oluşturur",
  "{label} cannot be used: {why}": "{label} kullanılamıyor: {why}",
  // picture.rs
  "not a picture upload: {why}": "resim yüklemesi değil: {why}",
  "too short": "çok kısa",
  "the header length is out of range": "başlık uzunluğu aralık dışında",
  "the mark is not a picture": "bu işaret resim değil",
  "the pixels came twice": "pikseller iki kez geldi",
  "the pixel count does not match the size": "piksel sayısı boyutla uyuşmuyor",
  // graphic.rs: Copy a graphic, Save a graphic
  "no picture or drawing lies wholly inside the region; drag around all of it":
    "alanın tümüyle içinde kalan bir resim ya da çizim yok; tamamını kapsayacak şekilde sürükleyin",
  "it holds text, which the SVG cannot draw yet; save it as PNG":
    "içinde metin var ve SVG bunu henüz çizemiyor; PNG olarak kaydedin",
  "it holds a gradient, which the SVG cannot draw yet; save it as PNG":
    "içinde renk geçişi var ve SVG bunu henüz çizemiyor; PNG olarak kaydedin",
  "SVG export cannot preserve this clipping path; save as PNG":
    "SVG dışa aktarma bu kırpma yolunu koruyamıyor; PNG olarak kaydedin",
  "SVG export cannot preserve this transparency or blend mode; save as PNG":
    "SVG dışa aktarma bu saydamlığı ya da karışım kipini koruyamıyor; PNG olarak kaydedin",
  "SVG export cannot preserve this stroke; save as PNG":
    "SVG dışa aktarma bu çizgiyi koruyamıyor; PNG olarak kaydedin",
  "save layered artwork as PNG to preserve visibility":
    "görünürlüğü korumak için katmanlı çizimi PNG olarak kaydedin",
  "SVG export cannot rule out patterned paint; save as PNG":
    "SVG dışa aktarma desenli boya olmadığından emin olamıyor; PNG olarak kaydedin",
  "the region holds more than one picture, or a drawing":
    "alanda birden çok resim ya da bir çizim var",
  "could not resolve a local link destination": "yerel bir bağlantının hedefi çözümlenemedi",
  "could not isolate the selected artwork": "seçilen çizim ayrılamadı",
  "the picture has no size": "resmin boyutu yok",
  "the selected graphic is no longer on the page": "seçilen grafik artık sayfada değil",
  "the picture came back in a form tpdf does not read":
    "resim, tpdf’in okuyamadığı bir biçimde geri geldi",
  "the picture's data could not be read": "resmin verisi okunamadı",
  "a {width} x {height} picture could not be made":
    "{width} x {height} boyutunda resim oluşturulamadı",
  // region.rs
  "The picture was not saved: {path} does not end in .{ending}.":
    "Resim kaydedilmedi: {path} .{ending} ile bitmiyor.",
  "The picture was not saved: the stored picture is not a JPEG.":
    "Resim kaydedilmedi: saklanan resim JPEG değil.",
  "The picture was not saved: the drawing did not come back as an SVG.":
    "Resim kaydedilmedi: çizim SVG olarak geri gelmedi.",
  "The picture was not saved: the render did not come back as a PNG.":
    "Resim kaydedilmedi: görüntü PNG olarak geri gelmedi.",
  "The picture was not saved: {path} names no file.":
    "Resim kaydedilmedi: {path} bir dosya adı belirtmiyor.",
  "The picture was not saved to {path}: {why}": "Resim şuraya kaydedilmedi: {path}: {why}",
} satisfies Record<string, Wording>;
