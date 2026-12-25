/** Editing text already on a page, and adding text: `textedit.rs` and
 * `textedit/`, `addedtext.rs`, `textlayer.rs`, `text.rs` and `textview.rs`.
 *
 * Most of these say why a run of text cannot be edited. They name PDF
 * operators, font formats and dictionary keys as they are written in the
 * file, so those stay as tokens. */

import type { Wording } from "../de";

/** The tagged structure's parts, as `keys` in `tagging.rs` names them. */
const CONTEXT = "etiketli yapı";

export default {
  // textedit.rs
  "invalid text resources": "metin kaynakları geçersiz",
  "text resource inheritance exceeds its limit":
    "metin kaynaklarının kalıtım zinciri sınırını aşıyor",
  "unsupported optional content": "desteklenmeyen isteğe bağlı içerik",
  "unsupported placed-artwork marked content":
    "yerleştirilmiş çizimde desteklenmeyen işaretli içerik",
  "text editing requires a standard font or a supported embedded font":
    "metin düzenlemek için standart bir yazı tipi ya da desteklenen bir gömülü yazı tipi gerekiyor",
  "custom font metrics or character mappings are not editable yet":
    "özel yazı tipi ölçüleri ya da karakter eşlemeleri henüz düzenlenemiyor",
  "unsupported standard font encoding": "standart yazı tipi kodlaması desteklenmiyor",
  "invalid text position or size": "metnin konumu ya da boyutu geçersiz",
  "text position or size exceeds its limit": "metnin konumu ya da boyutu sınırını aşıyor",
  "text editing currently supports printable Latin-1, WinAnsi punctuation and minus only":
    "metin düzenleme şimdilik yalnız yazdırılabilir Latin-1, WinAnsi noktalama işaretleri ve eksi işaretini destekliyor",
  "text editing currently supports printable Latin-1 only":
    "metin düzenleme şimdilik yalnız yazdırılabilir Latin-1 destekliyor",
  "too many page content streams": "sayfada çok fazla içerik akışı var",
  "page content exceeds its limit": "sayfa içeriği sınırını aşıyor",
  "text position exceeds its limit": "metnin konumu sınırını aşıyor",
  "composed text transform exceeds its limit": "birleşik metin dönüşümü sınırını aşıyor",
  "unsupported kerning array shape or size":
    "aralık ayarı (kerning) dizisinin biçimi ya da boyutu desteklenmiyor",
  "kerning array text exceeds its limit":
    "aralık ayarı (kerning) dizisindeki metin sınırını aşıyor",
  "kerning position exceeds its limit": "aralık ayarı (kerning) konumu sınırını aşıyor",
  "text page is not in this document": "metin sayfası bu belgede değil",
  "a repeated page object is not editable": "yinelenen bir sayfa nesnesi düzenlenemez",
  "text operator count exceeds its limit": "metin işleci sayısı sınırını aşıyor",
  "unterminated ActualText marked content": "ActualText işaretli içeriği kapatılmamış",
  "unterminated optional-content layer": "isteğe bağlı içerik katmanı kapatılmamış",
  "unterminated placed-artwork marked content":
    "yerleştirilmiş çizimin işaretli içeriği kapatılmamış",
  "unterminated Fill & Sign marked content": "Fill & Sign işaretli içeriği kapatılmamış",
  "unterminated text block": "metin bloğu kapatılmamış",
  "unterminated graphics-state save": "grafik durumu kaydı kapatılmamış",
  "page contains only read-only text": "sayfada yalnız salt okunur metin var",
  "page annotations are not an array": "sayfanın ek açıklamaları bir dizi değil",
  "page annotation count exceeds its limit": "sayfanın ek açıklama sayısı sınırını aşıyor",
  "page annotation is not a dictionary": "sayfadaki bir ek açıklama sözlük değil",
  "page annotation has no rectangle": "sayfadaki bir ek açıklamanın dikdörtgeni yok",
  "page annotation rectangle is not an array":
    "sayfadaki bir ek açıklamanın dikdörtgeni dizi değil",
  "page annotation rectangle is not four numbers":
    "sayfadaki bir ek açıklamanın dikdörtgeni dört sayıdan oluşmuyor",
  "page annotation rectangle exceeds its limit":
    "sayfadaki bir ek açıklamanın dikdörtgeni sınırını aşıyor",
  "cannot preserve following text at PDF number precision":
    "sonraki metin PDF sayı hassasiyetinde korunamıyor",
  "duplicate text replacement": "aynı metin iki kez değiştirilmiş",
  "invalid or oversized replacement text": "yeni metin geçersiz ya da çok büyük",
  "text replacement is unchanged": "yeni metin eskisiyle aynı",
  "missing text page": "metin sayfası eksik",
  "ActualText editing currently requires a single line":
    "ActualText düzenlemesi şimdilik tek satır gerektiriyor",
  "missing link annotation": "bağlantı ek açıklaması eksik",
  "text run no longer exists": "metin parçası artık yok",
  "text changed since this run was inspected": "metin, bu parça incelendikten sonra değişti",
  "missing text font": "metnin yazı tipi eksik",
  "missing text spacing": "metin aralığı bilgisi eksik",
  "missing text ink bounds": "metnin mürekkep sınırları eksik",
  "replacement would exceed the original text advance":
    "yeni metin, özgün metnin ilerleme genişliğini aşardı",
  "replacement ink would exceed the original text bounds":
    "yeni metnin çizimi özgün metnin sınırlarını aşardı",
  "Text edits would exceed the page's 32-font limit":
    "Metin düzenlemeleri sayfanın 32 yazı tipi sınırını aşardı",
  // addedtext.rs
  "the text contains a soft hyphen. Remove it or use an ordinary hyphen":
    "metinde yumuşak tire var. Kaldırın ya da normal tire kullanın",
  "the resources for added text on page {page} could not be read: {e}":
    "{page}. sayfada eklenen metnin kaynakları okunamadı: {e}",
  "the {key} resources on page {page} could not be read: {e}":
    "{page}. sayfadaki {key} kaynakları okunamadı: {e}",
  "the text to add is empty": "eklenecek metin boş",
  "the text to add is longer than {MAX_CHARS} characters":
    "eklenecek metin {MAX_CHARS} karakterden uzun",
  "the text {text:?} has a control character in it": "{text} metninde denetim karakteri var",
  "the text {text:?} has characters tpdf has no font for: it writes Latin, Greek, Cyrillic, Chinese, Japanese and Korean, and not scripts that join or reorder their letters, such as Arabic, Hebrew, Hindi or Thai":
    "{text} metninde tpdf’in yazı tipi bulunmayan karakterler var: tpdf Latin, Yunan, Kiril, Çin, Japon ve Kore yazılarını yazar; Arapça, İbranice, Hintçe ya da Tayca gibi harfleri birleşen ya da yer değiştiren yazıları yazamaz",
  "the text {text:?} opens a field with `{{` and does not close it":
    "{text} metni `{` ile bir alan açıyor ama kapatmıyor",
  "the text {text:?} names the field {field}, and the fields are {page} and {pages}":
    "{text} metni {field} adlı bir alan kullanıyor; kullanılabilen alanlar: {page}, {pages}",
  "a font size of {size} points is outside {low} to {high}":
    "{size} punto yazı boyutu, {low} ile {high} aralığının dışında",
  "a colour is red, green and blue, each from 0 to 1":
    "renk kırmızı, yeşil ve maviden oluşur; her biri 0 ile 1 arasındadır",
  "does not read {line:?} on page {page}": "{page}. sayfadaki {line} okunamıyor",
  "the staged copy has a different number of pages": "hazırlanan kopyanın sayfa sayısı farklı",
  "the opacity is more than 0 and at most 1": "opaklık 0’dan büyük, en çok 1 olur",
  "the angle is in degrees, from -360 to 360":
    "açı derece cinsindendir ve -360 ile 360 arasında olur",
  "the margin is from 0 to {MAX_MARGIN} points":
    "kenar boşluğu 0 ile {MAX_MARGIN} punto arasında olur",
  "the first number is at most {MAX_FIRST}": "ilk sayı en çok {MAX_FIRST} olabilir",
  "{count} lines of text to add, and one write takes {MAX_LINES}":
    "eklenecek {count} metin satırı var; tek yazımda en çok {MAX_LINES} satır eklenir",
  "the text is to go on page {page}, and the document has {count}":
    "metin {page}. sayfaya yazılacak, ama belgedeki sayfa sayısı: {count}",
  "pages {first} and {second} are one page in this file, listed twice, so a line cannot be written on each":
    "{first} ve {second} numaralı sayfalar bu dosyada iki kez listelenmiş tek bir sayfa, bu yüzden her birine ayrı satır yazılamaz",
  "added text on page {page}: {why}": "{page}. sayfada eklenen metin: {why}",
  "the line lies entirely outside the visible page":
    "satır görünen sayfanın tümüyle dışında kalıyor",
  "the page did not finish rendering for the crop":
    "kırpma için sayfanın görüntülenmesi tamamlanmadı",
  "the page has an invalid user unit": "sayfanın kullanıcı birimi geçersiz",
  "no font was made for a line of text": "bir metin satırı için yazı tipi oluşturulmadı",
  // textlayer.rs
  "the OCR page geometry could not be read": "OCR sayfa geometrisi okunamadı",
  "the OCR page resources could not be read: {e}": "OCR sayfa kaynakları okunamadı: {e}",
  "the OCR page font resources could not be read: {e}":
    "OCR sayfa yazı tipi kaynakları okunamadı: {e}",
  "the OCR page shares its page object with another page":
    "OCR sayfası, sayfa nesnesini başka bir sayfayla paylaşıyor",
  "too many distinct characters for the OCR font":
    "OCR yazı tipi için çok fazla farklı karakter var",
  "the text layer names page {page}, and the document has {count}":
    "metin katmanı {page}. sayfayı belirtiyor, ama belgedeki sayfa sayısı: {count}",
  "the text layer names page {page} twice": "metin katmanında {page}. sayfa iki kez geçiyor",
  "the text layer for page {page} has {count} words, over the limit of {MAX_WORDS}":
    "{page}. sayfanın metin katmanında {count} sözcük var; bu, {MAX_WORDS} sınırını aşıyor",
  "a word in the text layer is {count} characters long, over the limit of {MAX_UNITS}":
    "metin katmanındaki bir sözcük {count} karakter uzunluğunda; bu, {MAX_UNITS} sınırını aşıyor",
  // text.rs
  "could not load the page's text": "sayfanın metni yüklenemedi",
  // textedit/actual.rs
  "Deleting this text would lose its position when the document is reopened.":
    "Bu metni silmek, belge yeniden açıldığında metnin konumunu kaybettirirdi.",
  "unsupported ActualText marked-content sequence":
    "ActualText işaretli içerik dizisi desteklenmiyor",
  "read-only ActualText requires validated glyph outlines":
    "salt okunur ActualText için doğrulanmış karakter şekilleri gerekiyor",
  // textedit/centred.rs
  'a centred line needs a text layout to stay centred; in an edit plan, name a "font"':
    'ortalanmış bir satırın ortada kalması için metin yerleşimi gerekir; düzenleme planında bir "font" belirtin',
  // textedit/clipping.rs
  "partly clipped text is not editable yet": "bir bölümü kırpılmış metin henüz düzenlenemiyor",
  "compound clip coordinates exceed their limit": "birleşik kırpma koordinatları sınırını aşıyor",
  "too many compound clip rectangles": "çok fazla birleşik kırpma dikdörtgeni var",
  "clip coordinates exceed their limit": "kırpma koordinatları sınırını aşıyor",
  "only complete unpainted rectangular clips are editable":
    "yalnız tam ve boyanmayan dikdörtgen kırpmalar düzenlenebilir",
  "empty text clipping intersection": "metin kırpma kesişimi boş",
  "invalid rectangle paint operands": "dikdörtgen boyama işlenenleri geçersiz",
  "invalid rectangle operands": "dikdörtgen işlenenleri geçersiz",
  "empty rectangle is not editable": "boş dikdörtgen düzenlenemez",
  "rectangle coordinates exceed their limit": "dikdörtgen koordinatları sınırını aşıyor",
  "only complete bounded painted paths are editable":
    "yalnız tam, sınırlı ve boyanmış yollar düzenlenebilir",
  "path coordinates exceed their limit": "yol koordinatları sınırını aşıyor",
  "invalid painted path": "boyanmış yol geçersiz",
  "negative line width is not editable": "eksi çizgi kalınlığı düzenlenemez",
  // textedit/colors.rs
  "unsupported text rendering intent": "metin renk amacı (rendering intent) desteklenmiyor",
  "default colour-space substitution is not editable yet":
    "varsayılan renk uzayının yerine geçirme henüz düzenlenemiyor",
  "unsupported text colour space or ICC profile header":
    "metin renk uzayı ya da ICC profil başlığı desteklenmiyor",
  "wrong text colour component count": "metin renginin bileşen sayısı yanlış",
  "text colour component is out of range": "metin renginin bir bileşeni aralık dışında",
  // textedit/filters.rs
  "external or parameterised content streams are not editable yet":
    "harici ya da parametreli içerik akışları henüz düzenlenemiyor",
  "encoded page content exceeds its limit": "kodlanmış sayfa içeriği sınırını aşıyor",
  "unsupported content stream filter": "içerik akışı süzgeci desteklenmiyor",
  "invalid Flate content: {e}": "Flate içeriği geçersiz: {e}",
  "incomplete or oversized Flate content": "Flate içeriği eksik ya da çok büyük",
  "ASCII85 output exceeds its limit": "ASCII85 çıktısı sınırını aşıyor",
  "invalid ASCII85 end marker or partial group": "ASCII85 bitiş işareti ya da yarım grup geçersiz",
  "ASCII85 group out of range": "ASCII85 grubu aralık dışında",
  "invalid ASCII85 character or zero group": "ASCII85 karakteri ya da sıfır grubu geçersiz",
  "ASCII85 content is missing its end marker": "ASCII85 içeriğinin bitiş işareti eksik",
  // textedit/fonts.rs
  "invalid Type1 font descriptor": "Type1 yazı tipi tanımlayıcısı geçersiz",
  "Type1 font has conflicting embedded font programs":
    "Type1 yazı tipinde birbiriyle çelişen gömülü yazı tipi programları var",
  "invalid embedded program in Type1 font": "Type1 yazı tipindeki gömülü program geçersiz",
  "FontFile2 is not supported in Type1 fonts": "Type1 yazı tiplerinde FontFile2 desteklenmiyor",
  "OpenType programs in Type1 fonts are not editable yet":
    "Type1 yazı tiplerindeki OpenType programları henüz düzenlenemiyor",
  "unsupported embedded program subtype in Type1 font":
    "Type1 yazı tipindeki gömülü programın alt türü desteklenmiyor",
  "This font shows spaces as gaps between words; use single spaces between words":
    "Bu yazı tipi boşlukları sözcükler arasında açıklık olarak gösteriyor; sözcükler arasında tek boşluk kullanın",
  "embedded font does not permit this editable use":
    "gömülü yazı tipi bu tür düzenlemeye izin vermiyor",
  "invalid or oversized two-byte text": "iki baytlık metin geçersiz ya da çok büyük",
  "text contains an unmapped font code": "metinde eşlenmemiş bir yazı tipi kodu var",
  "expanded two-byte text exceeds its limit": "açılmış iki baytlık metin sınırını aşıyor",
  "mapped text exceeds its limit": "eşlenmiş metin sınırını aşıyor",
  "expanded text exceeds its limit": "açılmış metin sınırını aşıyor",
  "the font has no validated glyph for this character":
    "yazı tipinde bu karakter için doğrulanmış bir karakter şekli yok",
  "character spacing exceeds a quarter of the font size":
    "karakter aralığı yazı boyutunun dörtte birini aşıyor",
  "word spacing exceeds editable limits": "sözcük aralığı düzenlenebilir sınırları aşıyor",
  "backtracking character spacing is not editable yet":
    "geriye giden karakter aralığı henüz düzenlenemiyor",
  "spaced text advance exceeds its limit": "aralıklı metnin ilerleme genişliği sınırını aşıyor",
  "unsupported unembedded font": "gömülü olmayan yazı tipi desteklenmiyor",
  "unsupported embedded TrueType font or character mapping":
    "gömülü TrueType yazı tipi ya da karakter eşlemesi desteklenmiyor",
  "embedded font widths disagree with its glyph metrics":
    "gömülü yazı tipinin genişlikleri karakter ölçüleriyle uyuşmuyor",
  "unsupported embedded TrueType program": "gömülü TrueType programı desteklenmiyor",
  "unsupported installed OpenType program": "kurulu OpenType programı desteklenmiyor",
  // textedit/forms.rs
  "unsupported preserved Form XObject": "korunan Form XObject desteklenmiyor",
  // textedit/graphics.rs
  "unsupported line stroke state": "çizgi stili durumu desteklenmiyor",
  "unsupported rendering tolerance": "görüntüleme toleransı desteklenmiyor",
  "unsupported external text graphics state": "harici metin grafik durumu desteklenmiyor",
  // textedit/images.rs
  "unsupported image on an editable page": "düzenlenebilir sayfada desteklenmeyen resim var",
  "decoded images exceed the editable page budget":
    "açılmış resimler düzenlenebilir sayfa sınırını aşıyor",
  "image samples do not match dimensions and colour components":
    "resim örnekleri boyutlarla ve renk bileşenleriyle uyuşmuyor",
  // textedit/inspect.rs
  "text graphics-state stack exceeds its limit": "metin grafik durumu yığını sınırını aşıyor",
  "unmatched graphics-state restore": "karşılığı olmayan grafik durumu geri yükleme",
  "non-diagonal clips are not editable yet": "köşegen olmayan kırpmalar henüz düzenlenemiyor",
  "too many compound clipping intersections": "çok fazla birleşik kırpma kesişimi var",
  "unsupported text size": "yazı boyutu desteklenmiyor",
  "nested ActualText marked content is not editable yet":
    "iç içe ActualText işaretli içeriği henüz düzenlenemiyor",
  "marked content inside optional content is not editable yet":
    "isteğe bağlı içerik içindeki işaretli içerik henüz düzenlenemiyor",
  "marked content inside placed artwork is not editable yet":
    "yerleştirilmiş çizim içindeki işaretli içerik henüz düzenlenemiyor",
  "marked content inside a Fill & Sign addition is not editable yet":
    "Fill & Sign eklemesi içindeki işaretli içerik henüz düzenlenemiyor",
  "too many ActualText spans": "çok fazla ActualText aralığı var",
  "too many external text graphics states": "çok fazla harici metin grafik durumu var",
  "too many text colour spaces": "çok fazla metin renk uzayı var",
  "too many fonts on an editable page": "düzenlenebilir sayfada çok fazla yazı tipi var",
  "too many images on an editable page": "düzenlenebilir sayfada çok fazla resim var",
  "text has no explicit font": "metnin açıkça belirtilmiş bir yazı tipi yok",
  "text has no preceding position": "metnin öncesinde bir konum yok",
  "continued text advance exceeds its limit":
    "devam eden metnin ilerleme genişliği sınırını aşıyor",
  "text bounds exceed the display range": "metin sınırları görüntüleme aralığını aşıyor",
  "read-only text requires validated glyph outlines":
    "salt okunur metin için doğrulanmış karakter şekilleri gerekiyor",
  "clipped text requires validated embedded glyph outlines":
    "kırpılmış metin için doğrulanmış gömülü karakter şekilleri gerekiyor",
  // textedit/layout.rs
  "missing text line origin": "metin satırının başlangıç noktası eksik",
  "Cannot preserve the following line origin precisely":
    "Sonraki satırın başlangıç noktası tam olarak korunamıyor",
  "The table states its bounds, and this text would leave them. Reduce the box or font size to keep the text inside.":
    "Tablo kendi sınırlarını belirtiyor ve bu metin onların dışına taşardı. Metnin içeride kalması için kutuyu ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: other text follows it. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: ardından başka metin geliyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: the text after it cannot be moved. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: ardından gelen metin kaydırılamıyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: a picture or a drawing follows it. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: ardından bir resim ya da çizim geliyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: it reaches the edge of the page. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: satır sayfanın kenarına ulaşıyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: the document clips the space after it. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: belge, satırdan sonraki alanı kırpıyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: the table states its bounds, and the text would leave them. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: tablo kendi sınırlarını belirtiyor ve metin onların dışına taşardı. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line: it reaches the next column. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok: satır yandaki sütuna ulaşıyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "Cannot move the following text at PDF number precision":
    "Sonraki metin PDF sayı hassasiyetinde kaydırılamıyor",
  "missing text layout context": "metin yerleşimi bilgisi eksik",
  "invalid text patch": "metin yaması geçersiz",
  "Text exceeds 128 lines": "Metin 128 satırı aşıyor",
  "A centred line cannot be wrapped yet. Keep the text on one line.":
    "Ortalanmış bir satır henüz alt satıra kaydırılamıyor. Metni tek satırda tutun.",
  "There is no room to keep this line centred. Shorten the text or reduce the font size.":
    "Bu satırı ortada tutacak yer yok. Metni kısaltın ya da yazı boyutunu küçültün.",
  "This text's font does not permit editing. Choose automatic fallback or a Noto font.":
    "Bu metnin yazı tipi düzenlemeye izin vermiyor. Otomatik yedek yazı tipini ya da bir Noto yazı tipini seçin.",
  "missing text layout": "metin yerleşimi eksik",
  "Use a font size from 1 to 512 pt and a box from 0.1 to 14400 pt":
    "1 ile 512 punto arasında bir yazı boyutu ve 0,1 ile 14400 punto arasında bir kutu kullanın",
  "Text transformation exceeds its limit": "Metin dönüşümü sınırını aşıyor",
  "Original font": "Özgün yazı tipi",
  "too many replacement font resources": "çok fazla yeni yazı tipi kaynağı var",
  "{font} (the document's font does not permit editing)":
    "{font} (belgenin yazı tipi düzenlemeye izin vermiyor)",
  "Text exceeds the box width. Widen the box, reduce the font size, or enable wrapping.":
    "Metin kutunun genişliğini aşıyor. Kutuyu genişletin, yazı boyutunu küçültün ya da satır kaydırmayı açın.",
  "Text ink exceeds the box. Increase its width or choose another font.":
    "Metnin çizimi kutuyu aşıyor. Kutunun genişliğini artırın ya da başka bir yazı tipi seçin.",
  "The editing box extends beyond the page": "Düzenleme kutusu sayfanın dışına taşıyor",
  "Text exceeds the box height. Enlarge the box or reduce the font size.":
    "Metin kutunun yüksekliğini aşıyor. Kutuyu büyütün ya da yazı boyutunu küçültün.",
  "The document clips this area. Reduce the box or font size to keep the text visible.":
    "Belge bu alanı kırpıyor. Metnin görünür kalması için kutuyu ya da yazı boyutunu küçültün.",
  "Text would overlap another line. Reduce the font size or change the box dimensions.":
    "Metin başka bir satırın üstüne binerdi. Yazı boyutunu küçültün ya da kutunun boyutlarını değiştirin.",
  "Cannot preserve the following text position precisely":
    "Sonraki metnin konumu tam olarak korunamıyor",
  // textedit/patterns.rs
  "unsupported shading pattern on editable page":
    "düzenlenebilir sayfada desteklenmeyen gölgeleme deseni var",
  "too many shading patterns": "çok fazla gölgeleme deseni var",
  "painting with an unselected shading pattern": "seçilmemiş bir gölgeleme deseniyle boyama",
  // textedit/refusal.rs
  "inline {name} marked content is not editable yet":
    "satır içi {name} işaretli içeriği henüz düzenlenemiyor",
  "nested text blocks are not editable": "iç içe metin blokları düzenlenemiyor",
  "text block ends without a matching beginning":
    "metin bloğu, karşılığı olan bir başlangıç olmadan bitiyor",
  "text appears outside a text block": "bir metin bloğunun dışında metin var",
  "text has no explicit initial position": "metnin açıkça belirtilmiş bir başlangıç konumu yok",
  "text-show operands have an unsupported shape":
    "metin gösterme işlenenlerinin biçimi desteklenmiyor",
  "text positioning shorthand {name} is not editable yet":
    "metin konumlandırma kısaltması henüz düzenlenemiyor: {name}",
  "text rise must be zero for editing": "düzenlemek için metin yükseltmesi sıfır olmalı",
  "text horizontal scaling must be 100 percent for editing":
    "düzenlemek için metnin yatay ölçeği yüzde 100 olmalı",
  "text that adds to the clipping path is not editable": "kırpma yoluna eklenen metin düzenlenemez",
  "graphics operation {name} inside a text block is not editable yet":
    "metin bloğu içindeki grafik işlemi henüz düzenlenemiyor: {name}",
  "text setup operation {name} outside a text block is not editable yet":
    "metin bloğu dışındaki metin ayarı işlemi henüz düzenlenemiyor: {name}",
  "unsupported operands for {name} (count: {count})":
    "işlenenler desteklenmiyor. İşlem: {name}, işlenen sayısı: {count}",
  "path operation {name} is outside a supported complete path":
    "yol işlemi, desteklenen tam bir yolun dışında: {name}",
  "shading patterns are not editable yet": "gölgeleme desenleri henüz düzenlenemiyor",
  "inline images are not editable yet": "satır içi resimler henüz düzenlenemiyor",
  "content operation {name} is not editable yet": "içerik işlemi henüz düzenlenemiyor: {name}",
  "unrecognized content operator is not editable yet":
    "tanınmayan içerik işleci henüz düzenlenemiyor",
  // textedit/spacers.rs
  "unsupported inline spacing sequence": "satır içi aralık dizisi desteklenmiyor",
  "inline BDC marked content is not editable yet":
    "satır içi BDC işaretli içeriği henüz düzenlenemiyor",
  // textedit/streams.rs
  "cannot preserve text stream tokens": "metin akışındaki belirteçler korunamıyor",
  "edited page exceeds the text operator limit": "düzenlenen sayfa metin işleci sınırını aşıyor",
  "missing operator start": "işlecin başlangıcı eksik",
  "text operator boundaries disagree": "metin işleçlerinin sınırları uyuşmuyor",
  "untouched text operator changed": "dokunulmaması gereken bir metin işleci değişti",
  "text page content exceeds its limit": "sayfadaki metin içeriği sınırını aşıyor",
  // textedit/tagging.rs
  "unsupported or inconsistent tagged text structure":
    "etiketli metin yapısı desteklenmiyor ya da tutarsız",
  "unsupported {feature} metadata in tagged {context}": (a) =>
    a.feature === "unrecognized"
      ? `${CONTEXT} içinde tanınmayan üstveri (${a.context})`
      : `${CONTEXT} içinde desteklenmeyen ${a.feature} üstverisi (${a.context})`,
  "parent tree": "üst ağaç",
  "tagged parent tree must contain one entry per page":
    "etiketli üst ağaçta her sayfa için bir girdi olmalı",
  element: "öğe",
  "unsupported NS metadata in tagged element": "etiketli öğede desteklenmeyen NS üstverisi",
  "field attributes": "alan öznitelikleri",
  "bounded attributes": "sınırlı öznitelikler",
  "list attributes": "liste öznitelikleri",
  "layout attributes": "yerleşim öznitelikleri",
  "unsupported BBox metadata in tagged layout attributes":
    "etiketli yerleşim özniteliklerinde desteklenmeyen BBox üstverisi",
  "object reference": "nesne başvurusu",
  "tagged annotation and parent tree disagree on ownership":
    "etiketli ek açıklama ile üst ağaç sahiplik konusunda uyuşmuyor",
  "structure root": "yapı kökü",
  namespace: "ad alanı",
  "unsupported tagged namespace": "etiket ad alanı desteklenmiyor",
  "tagged RoleMap contains unsupported or conflicting roles":
    "etiket RoleMap sözlüğünde desteklenmeyen ya da çelişen roller var",
  "tagged parent content is empty or exceeds its limit":
    "etiketli üst içerik boş ya da sınırını aşıyor",
  "tagged element role is not editable yet": "etiketli öğenin rolü henüz düzenlenemiyor",
  "tagged grouping frontier exceeds its limit": "etiketli gruplama sınırı aşıldı",
  "tagged list frontier exceeds its limit": "etiketli liste sınırı aşıldı",
  "tagged sublist frontier exceeds its limit": "etiketli alt liste sınırı aşıldı",
  "content reference": "içerik başvurusu",
  "tagged content and parent tree disagree on ownership":
    "etiketli içerik ile üst ağaç sahiplik konusunda uyuşmuyor",
  "tagged parent tree has annotation entries no element claims":
    "etiketli üst ağaçta hiçbir öğenin sahiplenmediği ek açıklama girdileri var",
  "unsupported artifact properties": "artifact özellikleri desteklenmiyor",
  "marked content has no supported structure tree":
    "işaretli içeriğin desteklenen bir yapı ağacı yok",
  "nested marked content is not editable yet": "iç içe işaretli içerik henüz düzenlenemiyor",
  "marked-content properties": "işaretli içerik özellikleri",
  "marked content repeats or disagrees with its structure tag":
    "işaretli içerik yineleniyor ya da yapı etiketiyle uyuşmuyor",
  "marked content without MCID must be an Artifact": "MCID olmayan işaretli içerik Artifact olmalı",
  "unmatched marked-content end": "karşılığı olmayan işaretli içerik sonu",
  "text outside a tagged table cell is not editable":
    "etiketli bir tablo hücresinin dışındaki metin düzenlenemez",
  // textedit/tagging/tables.rs
  "unsupported IDTree metadata in tagged structure root":
    "etiketli yapı kökünde desteklenmeyen IDTree üstverisi",
  "tagged header and IDTree disagree on ownership":
    "etiketli başlık ile IDTree sahiplik konusunda uyuşmuyor",
  "table cell layout attributes": "tablo hücresi yerleşim öznitelikleri",
  "table cell attributes": "tablo hücresi öznitelikleri",
  "tagged cell references an unknown or foreign header":
    "etiketli hücre, bilinmeyen ya da yabancı bir başlığa başvuruyor",
  "IDTree node": "IDTree düğümü",
  // textedit/fonts/added.rs
  "the bundled font cannot write U+{code:04X}":
    "tpdf ile gelen yazı tipi U+{code} karakterini yazamıyor",
  "no bundled font has a glyph for U+{code:04X}":
    "tpdf ile gelen yazı tiplerinin hiçbirinde U+{code} için karakter şekli yok",
  "a character no bundled font has":
    "tpdf ile gelen yazı tiplerinin hiçbirinde bulunmayan bir karakter",
  "a line's character is in no subset made for the write":
    "bir satırdaki karakter, yazım için hazırlanan yazı tipi alt kümelerinin hiçbirinde yok",
  // textedit/fonts/cff.rs
  "unsupported embedded CFF font": "gömülü CFF yazı tipi desteklenmiyor",
  "unsupported CFF glyph name": "CFF karakter şekli adı desteklenmiyor",
  "CFF font widths disagree with its glyph metrics":
    "CFF yazı tipinin genişlikleri karakter ölçüleriyle uyuşmuyor",
  "ambiguous duplicate CFF glyph encoding": "belirsiz, yinelenen CFF karakter şekli kodlaması",
  // textedit/fonts/composite.rs
  "unsupported composite font or character mapping":
    "bileşik yazı tipi ya da karakter eşlemesi desteklenmiyor",
  "composite font widths disagree with its glyph metrics":
    "bileşik yazı tipinin genişlikleri karakter ölçüleriyle uyuşmuyor",
  // textedit/fonts/fallback.rs
  "Bundled font: {e}": "tpdf ile gelen yazı tipi: {e}",
  "Bundled font subset: {e}": "tpdf ile gelen yazı tipinin alt kümesi: {e}",
  "invalid installed font rights": "kurulu yazı tipinin kullanım hakları geçersiz",
  "missing installed CFF program": "kurulu CFF programı eksik",
  "unreadable installed CFF glyph": "kurulu CFF karakter şekli okunamıyor",
  "installed CFF widths disagree with its metrics": "kurulu CFF genişlikleri ölçüleriyle uyuşmuyor",
  "too many replacement characters": "çok fazla yeni karakter var",
  "The selected fallback font does not contain a required character":
    "Seçilen yedek yazı tipinde gereken bir karakter yok",
  "missing fallback glyph width": "yedek karakter şeklinin genişliği eksik",
  // textedit/fonts/fallback_subset.rs
  "Could not subset the bundled editing font":
    "tpdf ile gelen düzenleme yazı tipinin alt kümesi oluşturulamadı",
  "Missing bundled font embedding rights": "tpdf ile gelen yazı tipinin gömme hakkı bilgisi eksik",
  "The replacement needs too many font outlines; shorten the text":
    "Yeni metin çok fazla yazı tipi şekli gerektiriyor; metni kısaltın",
  "Missing subset glyph": "Alt kümede karakter şekli eksik",
  "Invalid bundled font subset": "tpdf ile gelen yazı tipinin alt kümesi geçersiz",
  // textedit/fonts/installed.rs
  "the installed {name} could not be read": "kurulu yazı tipi okunamadı: {name}",
  "the installed {name} has CFF2 outlines, which cannot be embedded":
    "kurulu yazı tipinin şekilleri CFF2 biçiminde ve gömülemiyor: {name}",
  "the installed {name} is a variable or colour font":
    "kurulu yazı tipi değişken ya da renkli: {name}",
  "the installed {name} does not permit editing":
    "kurulu yazı tipi düzenlemeye izin vermiyor: {name}",
  "the installed {name} differs from the document's copy":
    "kurulu yazı tipi belgedeki kopyadan farklı: {name}",
  "the installed {name} lacks a character": "kurulu yazı tipinde bir karakter eksik: {name}",
  "the installed {name} draws two of the characters with one glyph":
    "kurulu yazı tipi karakterlerden ikisini aynı şekille çiziyor: {name}",
  "{font} (installed)": "{font} (kurulu)",
  // textedit/fonts/mapping.rs
  "unsupported or ambiguous Unicode character map":
    "Unicode karakter eşlemi desteklenmiyor ya da belirsiz",
  "inherited character maps are not editable yet":
    "devralınan karakter eşlemleri henüz düzenlenemiyor",
  "unsupported or ambiguous character map": "karakter eşlemi desteklenmiyor ya da belirsiz",
  "unsupported or ambiguous single-byte character map":
    "tek baytlık karakter eşlemi desteklenmiyor ya da belirsiz",
  "named TrueType ToUnicode disagrees with its ASCII encoding":
    "adlandırılmış TrueType ToUnicode eşlemi ASCII kodlamasıyla uyuşmuyor",
  "unsupported or ambiguous two-byte character map":
    "iki baytlık karakter eşlemi desteklenmiyor ya da belirsiz",
  // textedit/fonts/outlines.rs
  "invalid CFF glyph outline": "CFF karakter şekli geçersiz",
  // textedit/fonts/type1.rs
  "unsupported embedded Type 1 font": "gömülü Type 1 yazı tipi desteklenmiyor",
  "unsupported or ambiguous Type 1 encoding": "Type 1 kodlaması desteklenmiyor ya da belirsiz",
  "ambiguous duplicate Type 1 glyph encoding":
    "belirsiz, yinelenen Type 1 karakter şekli kodlaması",
  // textedit/fonts/type3.rs
  "unsupported or inconsistent Type3 outline font":
    "Type3 çizgisel yazı tipi desteklenmiyor ya da tutarsız",
  "invalid Type3 glyph header": "Type3 karakter şekli başlığı geçersiz",
  "Type3 glyph must start with d1": "Type3 karakter şekli d1 ile başlamalı",
  "cannot parse Type3 glyph program": "Type3 karakter şekli programı çözümlenemiyor",
  "unsupported Type3 glyph stream dictionary": "Type3 karakter şekli akış sözlüğü desteklenmiyor",
  "Type3 outline operations exceed their limit": "Type3 çizgi işlemleri sınırını aşıyor",
  "invalid Type3 d1 metrics": "Type3 d1 ölçüleri geçersiz",
  "Type3 glyph uses unsupported painting operations":
    "Type3 karakter şekli desteklenmeyen boyama işlemleri kullanıyor",
  "unsupported Type3 font matrix": "Type3 yazı tipi matrisi desteklenmiyor",
  "Type3 width disagrees with glyph program":
    "Type3 genişliği karakter şekli programıyla uyuşmuyor",
  "Type3 glyph bounds exceed editable limits":
    "Type3 karakter şekli sınırları düzenlenebilir sınırları aşıyor",
  // textedit/fonts/unicode.rs
  "missing composite glyph mapping": "bileşik karakter şekli eşlemesi eksik",
  "invalid composite glyph index": "bileşik karakter şekli numarası geçersiz",
  "missing glyph advance": "karakter şeklinin ilerleme genişliği eksik",
  "invalid replacement text": "yeni metin geçersiz",
  "the font has several glyphs for this character and cannot choose one":
    "yazı tipinde bu karakter için birden çok şekil var ve biri seçilemiyor",
  "invalid single-byte glyph code": "tek baytlık karakter kodu geçersiz",
  "invalid or oversized encoded text": "kodlanmış metin geçersiz ya da çok büyük",
  "unmapped font code": "eşlenmemiş yazı tipi kodu",
  "text spacing exceeds editable limits": "metin aralığı düzenlenebilir sınırları aşıyor",
  // textedit/fonts/cff/
  "unsupported CID-keyed CFF program": "CID anahtarlı CFF programı desteklenmiyor",
  "unsupported CFF built-in encoding": "CFF yerleşik kodlaması desteklenmiyor",
  "unsupported or ambiguous CFF encoding": "CFF kodlaması desteklenmiyor ya da belirsiz",
  "CFF ToUnicode disagrees with its glyph encoding":
    "CFF ToUnicode eşlemi karakter şekli kodlamasıyla uyuşmuyor",
  "unsupported CFF program metadata": "CFF programının üstverisi desteklenmiyor",
  "unsupported CFF program for an installed font":
    "kurulu yazı tipi için CFF programı desteklenmiyor",
  // textedit/fonts/type1/program.rs
  "unsupported embedded Type 1 font program": "gömülü Type 1 yazı tipi programı desteklenmiyor",
  "hexadecimal Type 1 private data is not editable yet":
    "on altılık biçimdeki Type 1 özel verisi henüz düzenlenemiyor",
  // textedit/images/
  "incomplete or unsupported JPEG framing": "JPEG yapısı eksik ya da desteklenmiyor",
  "too many JPEG scans": "çok fazla JPEG taraması var",
  "incomplete or unsupported JPEG image": "JPEG resmi eksik ya da desteklenmiyor",
  "JPEG dimensions or components disagree with the image dictionary":
    "JPEG boyutları ya da bileşenleri resim sözlüğüyle uyuşmuyor",
  "unsupported stencil mask on an editable page":
    "düzenlenebilir sayfada desteklenmeyen şablon maskesi var",
  "incomplete or unsupported CCITT image": "CCITT resmi eksik ya da desteklenmiyor",
  // textedit/layout/wrap.rs
  "There is no room for more text on this line, and this paragraph cannot wrap: its lines would move onto what is below it. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok ve bu paragraf alt satıra kaydırılamıyor: satırları altındaki içeriğin üstüne binerdi. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line, and this paragraph cannot wrap: part of it below cannot be moved. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok ve bu paragraf alt satıra kaydırılamıyor: alttaki bölümünün bir kısmı kaydırılamıyor. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line, and this paragraph cannot wrap: its lines would move out of line with the text beside them. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok ve bu paragraf alt satıra kaydırılamıyor: satırları yanındaki metinle hizasını kaybederdi. Metni kısaltın ya da yazı boyutunu küçültün.",
  "There is no room for more text on this line, and this paragraph cannot wrap: a drawing or an annotation is placed over the lines that would move. Shorten the text or reduce the font size.":
    "Bu satırda daha fazla metne yer yok ve bu paragraf alt satıra kaydırılamıyor: kayacak satırların üstünde bir çizim ya da ek açıklama var. Metni kısaltın ya da yazı boyutunu küçültün.",
  "One edit in this paragraph wraps onto a new line and moves text that another pending edit changes. Save first, then make the second edit again.":
    "Bu paragraftaki bir düzenleme yeni satıra taşıyor ve bekleyen başka bir düzenlemenin değiştirdiği metni kaydırıyor. Önce kaydedin, sonra ikinci düzenlemeyi yeniden yapın.",
  "painted path no longer exists": "boyanmış yol artık yok",
  "painted path cannot be moved": "boyanmış yol taşınamıyor",
  "it is not in text that can be edited": "Eşleşme, düzenlenebilen bir metinde değil",
  "it runs over more than one line": "Eşleşme birden çok satıra yayılıyor",
  "only part of a letter matched": "Bir harfin yalnız bir parçası eşleşiyor",
  "a regular expression cannot be replaced": "Düzenli ifadeyle değiştirme yapılamaz",
} satisfies Record<string, Wording>;
