/** Signing, certificates and long-term validation data: `sign_prepare.rs`
 * (and its `appearance.rs`), `sign_cms.rs`, `sign_dss.rs`, `pkcs11.rs`,
 * `pkcs12.rs`, `pin_prompt.rs`, `longterm.rs` (and `existing.rs`), `tsa.rs`,
 * `keystore.rs`, `certfiles.rs`, `signature_store.rs`, `docinfo.rs`,
 * `words.rs`, `sign_finish.rs`, `validation_data.rs`, `commands/sign.rs` and
 * `commands/validation.rs`.
 *
 * Several sentences take a phrase another sentence made, and German declines
 * it where English does not; the helpers below put a nominative phrase into
 * the case the sentence around it needs. A phrase they do not know is left as
 * it is.
 */

import type { Wording } from "../de";

/** `whose` as Rust passes it, as a Turkish genitive. */
const OWNER: Record<string, string> = {
  "the signer's": "imzalayanın",
  "the authority's": "zaman damgası sunucusunun",
  "the timestamp authority's": "zaman damgası sunucusunun",
};
const owner = (whose: string): string => OWNER[whose] ?? whose;

/** `words::computer`, plain and locative. */
const COMPUTER: Record<string, [string, string]> = {
  "this Mac": ["bu Mac", "bu Mac’te"],
  "this PC": ["bu PC", "bu PC’de"],
  "this computer": ["bu bilgisayar", "bu bilgisayarda"],
};
const computer = (name: string, which: 0 | 1): string => COMPUTER[name]?.[which] ?? name;

/** The notes a signature carries (`sign_prepare.rs`, `appearance.rs`). */
const NOTE: Record<string, string> = {
  contact: "iletişim bilgisi",
  reason: "gerekçe",
  location: "konum",
};
const note = (what: string): string => NOTE[what] ?? what;

/** `words::verdict_briefly`, which the window passes on in English. */
const READS: Record<string, string> = {
  intact: "sağlam",
  sağlam: "sağlam",
  altered: "değiştirilmiş",
  broken: "bozuk",
  "not checked": "doğrulanmadı",
  "unchanged under SHA-1 only": "yalnız SHA-1 ile değişmemiş",
};

/** `sign_cms::purposes_named`, joined with " and ". */
const PURPOSE: Record<string, string> = {
  "web servers": "web sunucuları",
  "logging in": "oturum açma",
  "code signing": "kod imzalama",
  timestamping: "zaman damgası",
  "revocation responses": "iptal yanıtları",
  "other purposes": "başka amaçlar",
};

/** `words::after_long_term`'s list of fields: "X imzası ve Y zaman damgası". */
function listed(text: string): string {
  return text
    .split(/ and (?=the timestamps? )/)
    .map((part) =>
      part
        .replace(/^the signatures (.*)$/, "$1 imzaları")
        .replace(/^the signature (.*)$/, "$1 imzası")
        .replace(/^the timestamps (.*)$/, "$1 zaman damgaları")
        .replace(/^the timestamp (.*)$/, "$1 zaman damgası"),
    )
    .join(" ve ");
}

const EACH: Record<string, string> = {
  "that signature is": "bu imza",
  "that timestamp is": "bu zaman damgası",
  "each of them is": "her biri",
};

export default {
  // sign_dss.rs
  "this document is encrypted, and tpdf adds long-term validation data only to a document that is not":
    "bu belge şifreli; tpdf uzun süreli doğrulama verisini yalnız şifresiz belgelere ekler",
  "this document could not be parsed: {e}": "bu belge çözümlenemedi: {e}",
  "this document could not be read: {why}": "bu belge okunamadı: {why}",
  "this document's signatures and the certificates it already carries are {bytes} bytes together, more than the {bound} tpdf reads to add validation data":
    "bu belgenin imzaları ve zaten taşıdığı sertifikalar toplam {bytes} bayt; bu, tpdf’in doğrulama verisi eklemek için okuduğu {bound} bayt sınırını aşıyor",
  "this document's /DSS is not a dictionary": "bu belgenin /DSS öğesi bir sözlük değil",
  "this document's /DSS /{key} is not an array": "bu belgenin /DSS /{key} öğesi bir dizi değil",
  "there is no revocation data to add": "eklenecek iptal verisi yok",
  "the validation data is {bytes} bytes, more than the {MAX_BYTES} tpdf adds":
    "doğrulama verisi {bytes} bayt; bu, tpdf’in eklediği {MAX_BYTES} bayt sınırını aşıyor",
  "the signed document could not be parsed: {e}": "imzalı belge çözümlenemedi: {e}",
  "an encrypted document is not signed by tpdf, and gets no /DSS":
    "tpdf şifreli bir belgeyi imzalamaz; böyle bir belgeye /DSS de eklenmez",
  "the document's catalog is not an object of its own": "belgenin kataloğu ayrı bir nesne değil",
  "the document's catalog is not a dictionary": "belgenin kataloğu bir sözlük değil",
  "could not build the validation data's revision: {e}":
    "doğrulama verisi sürümü oluşturulamadı: {e}",
  // pkcs12.rs
  "The password is not the one this certificate file was saved with.":
    "Parola, bu sertifika dosyasının kaydedildiği parola değil.",
  "This certificate file holds an RSA key, and tpdf signs from a file only with an ECDSA key. A smart card or token with this certificate can sign.":
    "Bu sertifika dosyasında bir RSA anahtarı var; tpdf dosyadan yalnız ECDSA anahtarıyla imzalar. Bu sertifikayı taşıyan bir akıllı kart ya da USB imza aygıtı imzalayabilir.",
  "This certificate file has no private key for its certificate, so it cannot sign.":
    "Bu sertifika dosyasında sertifikasına ait özel anahtar yok, bu yüzden imzalayamaz.",
  "This certificate file uses {what}, which tpdf does not read.":
    "Bu sertifika dosyası tpdf’in okumadığı bir şey kullanıyor: {what}.",
  "This is not a certificate file tpdf can read: {why}.":
    "Bu, tpdf’in okuyabileceği bir sertifika dosyası değil: {why}.",
  "the key did not sign: {e}": "anahtar imzalamadı: {e}",
  "encrypted contents with no content": "içeriği olmayan şifreli bölüm",
  "contents of type {other}": "türü {other} olan içerik",
  "outer contents of type {kind}": "türü {kind} olan dış içerik",
  "a password with characters outside the Basic Multilingual Plane":
    "Temel Çok Dilli Düzlem dışında karakterler içeren bir parola",
  "This certificate file holds several private keys. Export the signing identity in its own file.":
    "Bu sertifika dosyasında birden çok özel anahtar var. İmza kimliğini ayrı bir dosya olarak dışa aktarın.",
  "a MAC key of no length": "uzunluğu sıfır olan bir MAC anahtarı",
  "a PBMAC1 integrity check": "PBMAC1 bütünlük denetimi",
  "an integrity check with the hash {other}": "{other} özetiyle yapılan bütünlük denetimi",
  "the encryption scheme it names ({e})": "adı verilen şifreleme yöntemi ({e})",
  "an encryption scheme with no parameters": "parametresiz bir şifreleme yöntemi",
  "a triple-DES key of the wrong length": "uzunluğu yanlış bir üçlü DES anahtarı",
  "an RC2 IV of the wrong length": "uzunluğu yanlış bir RC2 IV",
  "RC4 encryption": "RC4 şifrelemesi",
  "the encryption scheme {other}": "{other} şifreleme yöntemi",
  "a key of type {other}": "{other} türünde bir anahtar",
  "an EC private key that is not a valid scalar": "geçerli bir skaler olmayan bir EC özel anahtarı",
  "the curve {other}": "{other} eğrisi",
  "an EC private key that names no curve": "eğrisini belirtmeyen bir EC özel anahtarı",
  // pkcs11.rs, pin_prompt.rs
  "the PIN for the token {token:?} is not correct, and nothing was signed. A token locks itself after a few wrong PINs.":
    "{token} imza aygıtının PIN kodu doğru değil ve hiçbir şey imzalanmadı. Aygıt birkaç yanlış PIN’den sonra kendini kilitler.",
  "the token {token:?} is locked after too many wrong PINs, and nothing was signed. Its unblocking code (PUK) or its issuer can unlock it.":
    "{token} imza aygıtı çok fazla yanlış PIN yüzünden kilitlenmiş ve hiçbir şey imzalanmadı. Kilit, kilit açma koduyla (PUK) ya da aygıtı veren kurum tarafından açılabilir.",
  "the PIN has the wrong number of characters for the token {token:?}, and nothing was signed":
    "PIN’deki karakter sayısı {token} imza aygıtına uymuyor ve hiçbir şey imzalanmadı",
  "the token {token:?} did not accept the PIN: {other}":
    "{token} imza aygıtı PIN’i kabul etmedi: {other}",
  "the token {token:?} needs its PIN, and nothing here can ask for it":
    "{token} imza aygıtının PIN kodu gerekiyor ve burada onu soracak bir şey yok",
  "the certificate file {file:?} needs its password, and nothing here can ask for it":
    "{file} sertifika dosyasının parolası gerekiyor ve burada onu soracak bir şey yok",
  "signing with a smart card or token needs p11-kit (the package p11-kit-modules on Ubuntu and Debian), and it could not be loaded: {tried}":
    "akıllı kart ya da USB imza aygıtıyla imzalamak için p11-kit gerekir (Ubuntu ve Debian’da p11-kit-modules paketi) ve yüklenemedi: {tried}",
  "listing smart cards and tokens: {e}": "akıllı kartlar ve USB imza aygıtları listelenirken: {e}",
  "opening the token {token:?}: {e}": "{token} imza aygıtı açılırken: {e}",
  "reading the token {token:?}: {e}": "{token} imza aygıtı okunurken: {e}",
  "signing was cancelled": "imzalamadan vazgeçildi",
  "finding the key on {token:?}: {e}": "{token} üzerinde anahtar aranırken: {e}",
  "the token {token:?} has this certificate but no key for it":
    "{token} imza aygıtında bu sertifika var ama anahtarı yok",
  "the token did not sign: {e}": "imza aygıtı imzalamadı: {e}",
  "the PIN dialog could not be shown: {e}": "PIN penceresi gösterilemedi: {e}",
  "the PIN dialog closed without an answer": "PIN penceresi yanıt verilmeden kapandı",
  // tsa.rs
  "the timestamp authority": "zaman damgası sunucusu",
  "the timestamp authority at {host}": "{host} adresindeki zaman damgası sunucusu",
  "tpdf does not ask {why}": "tpdf şuna istek göndermiyor: {why}",
  "tpdf could not reach {at}: {why}": "tpdf bağlantı kuramadı ({at}): {why}",
  "{at} did not answer within {secs} seconds": "{at} {secs} saniye içinde yanıt vermedi",
  "{at} answered with HTTP status {code}": "{at} HTTP {code} durum koduyla yanıt verdi",
  "{at} answered with more than {kib} KiB, which no timestamp needs":
    "{at} {kib} KiB sınırından büyük bir yanıt verdi; hiçbir zaman damgası bu kadar yer tutmaz",
  "{at} answered with something that is not a timestamp":
    "{at} zaman damgası olmayan bir şeyle yanıt verdi",
  "{at} declined: {why}": "{at} isteği reddetti: {why}",
  "{at} said it granted a timestamp and sent none":
    "{at} zaman damgası verdiğini bildirdi ama göndermedi",
  "{at} sent a timestamp that does not check out ({why})":
    "{at} denetimden geçmeyen bir zaman damgası gönderdi ({why})",
  "{at} sent a timestamp that is not of this signature as it was asked for (SHA-256)":
    "{at} bu imza için istenen biçimde (SHA-256) olmayan bir zaman damgası gönderdi",
  "{at} sent a timestamp that does not answer this request (its nonce is not the one sent)":
    "{at} bu isteğe karşılık gelmeyen bir zaman damgası gönderdi (nonce değeri gönderilenle aynı değil)",
  "the timestamp from {at} could not be added: {why}":
    "zaman damgası eklenemedi (kaynak: {at}): {why}",
  intact: "sağlam",
  "it rests on {digest}": "{digest} özetine dayanıyor",
  "it is of something other than this signature": "bu imzadan başka bir şeye ait",
  "its own signature fails": "kendi imzası doğrulanmıyor",
  "it could not be checked: {why}": "denetlenemedi: {why}",
  "no reason": "neden belirtilmedi",
  "`{text}` for a timestamp: it is not a URL, nor one of {servers}":
    "zaman damgası için `{text}`: ne bir URL ne de şunlardan biri: {servers}",
  "a timestamp authority over `{scheme}:` --- only http and https":
    "`{scheme}:` üzerinden bir zaman damgası sunucusu — yalnız http ve https",
  "`{text}` for a timestamp: it names no server":
    "zaman damgası için `{text}`: bir sunucu adı içermiyor",
  "a timestamp authority with a user name or password in its address":
    "adresinde kullanıcı adı ya da parola bulunan bir zaman damgası sunucusu",
  "the system's random source failed": "sistemin rastgele sayı kaynağı başarısız oldu",
  // keystore.rs, certfiles.rs, signature_store.rs
  "that certificate is no longer in your keychain or certificate store":
    "bu sertifika artık anahtar zincirinizde ya da sertifika deponuzda değil",
  "the keychain could not be searched: {error}": "anahtar zincirinde arama yapılamadı: {error}",
  "the keychain would not give access to this key: {e}":
    "anahtar zinciri bu anahtara erişim vermedi: {e}",
  "macOS did not sign: {e}": "macOS imzalamadı: {e}",
  "the certificate store could not be opened: {e}": "sertifika deposu açılamadı: {e}",
  "Windows would not give access to this certificate's key (only keys held through CNG can sign): {e}":
    "Windows bu sertifikanın anahtarına erişim vermedi (yalnız CNG üzerinden tutulan anahtarlar imzalayabilir): {e}",
  "this certificate's key is held by a provider tpdf does not use":
    "bu sertifikanın anahtarı, tpdf’in kullanmadığı bir sağlayıcıda tutuluyor",
  "Windows did not sign (0x{status:08X})": "Windows imzalamadı (0x{status})",
  "the certificate file holds a {held} key, and the signature asked for {asked}":
    "sertifika dosyasındaki anahtarın türü {held}, imza ise {asked} istedi",
  "The list of certificate files {path} could not be read: {e}.":
    "Sertifika dosyaları listesi okunamadı: {path}: {e}.",
  "The list of certificate files {path} is damaged ({e}).":
    "Sertifika dosyaları listesi bozuk: {path} ({e}).",
  "{why} Nothing was added; move it aside to start a new list.":
    "{why} Hiçbir şey eklenmedi; yeni bir liste başlatmak için onu başka yere taşıyın.",
  "The certificate file could not be read: {e}.": "Sertifika dosyası okunamadı: {e}.",
  "The list of certificate files could not be saved: {e}.":
    "Sertifika dosyaları listesi kaydedilemedi: {e}.",
  "The certificate file {path} could not be read: {e}.": "{path} sertifika dosyası okunamadı: {e}.",
  "The certificate file {path} now holds a different certificate from the one added; add it again.":
    "{path} sertifika dosyasında artık eklenenden farklı bir sertifika var; dosyayı yeniden ekleyin.",
  "invalid signature pixels": "imza pikselleri geçersiz",
  "invalid saved signature size": "kayıtlı imzanın boyutu geçersiz",
  "invalid saved signature pixels": "kayıtlı imzanın pikselleri geçersiz",
  "Keychain could not read the saved signature: {error}":
    "Anahtar Zinciri kayıtlı imzayı okuyamadı: {error}",
  "Keychain could not save the signature: {e}": "Anahtar Zinciri imzayı kaydedemedi: {e}",
  "Keychain could not remove the signature: {error}": "Anahtar Zinciri imzayı kaldıramadı: {error}",
  "Windows could not protect or unlock the signature: {e}":
    "Windows imzayı koruyamadı ya da kilidini açamadı: {e}",
  "invalid protected signature size": "korunan imzanın boyutu geçersiz",
  "saved signature exceeds its size limit": "kayıtlı imza boyut sınırını aşıyor",
  "missing signature directory": "imza klasörü yok",
  "tpdf does not keep a signature on Linux yet; draw it or import it each time":
    "tpdf Linux’ta henüz imza saklamıyor; her seferinde çizin ya da içe aktarın",
  // docinfo.rs
  "An earlier signature has a field lock that tpdf cannot read.":
    "Önceki bir imzada tpdf’in okuyamadığı bir alan kilidi var.",
  "An earlier signature locked the field {name}.": "Önceki bir imza {name} alanını kilitlemiş.",
  "this form has more fields, or groups nested deeper, than tpdf reads, so it cannot tell whether a signature locked the document":
    "bu formda tpdf’in okuyabildiğinden fazla alan ya da daha derin iç içe grup var; bu yüzden bir imzanın belgeyi kilitleyip kilitlemediğini belirleyemiyor",
  // sign_prepare.rs
  "the {what} is longer than the {MAX_NOTE_CHARS} characters a signature carries": (a) =>
    `${note(a.what!)} imzanın taşıdığı ${a.MAX_NOTE_CHARS} karakter sınırını aşıyor`,
  "the {what} has a control character in it, which a signature does not carry": (a) =>
    `${note(a.what!)} bir denetim karakteri içeriyor; imza bunu taşıyamaz`,
  "this document's form could not be read: {why}": "bu belgenin formu okunamadı: {why}",
  "The selected signature field has no name.": "Seçilen imza alanının adı yok.",
  "The signature would be outside the form fields tpdf can verify.":
    "İmza, tpdf’in doğrulayabildiği form alanlarının dışında kalırdı.",
  "this document has no field called `{name}`": "bu belgede `{name}` adlı bir alan yok",
  "`{name}` is shown in {count} places, and a signature goes in one":
    "`{name}` {count} yerde gösteriliyor; bir imza tek yere konur",
  "`{name}` already holds a signature": "`{name}` alanında zaten bir imza var",
  "`{name}` is not a signature field": "`{name}` bir imza alanı değil",
  "`{name}` is read-only, so it cannot be signed": "`{name}` salt okunur, bu yüzden imzalanamaz",
  "the page the signature field is on is not in this document":
    "imza alanının bulunduğu sayfa bu belgede değil",
  "`{name}` asks its signer to lock fields of the form in a way tpdf cannot read, so it does not sign this field":
    "`{name}` imzalayandan form alanlarını tpdf’in okuyamadığı bir biçimde kilitlemesini istiyor, bu yüzden tpdf bu alanı imzalamaz",
  "This document is certified, and its signature field asks for a lock beside the certification. No reader has been measured on the two together, so tpdf does not sign this field.":
    "Bu belge onaylanmış (certified) ve imza alanı onayın yanında ayrıca bir kilit istiyor. İkisinin birlikte nasıl okunduğu hiçbir okuyucuda ölçülmedi, bu yüzden tpdf bu alanı imzalamaz.",
  "`{name}` sets requirements its signature has to meet, which tpdf does not check, so it does not sign this field":
    "`{name}` imzasının karşılaması gereken koşullar koyuyor; tpdf bunları denetlemiyor, bu yüzden bu alanı imzalamaz",
  "a signature preview is between {least} and {PREVIEW_MAX_SIDE} points a side":
    "imza önizlemesinin her kenarı {least} ile {PREVIEW_MAX_SIDE} punto arasında olmalı",
  "could not build the preview's page: {e}": "önizleme sayfası oluşturulamadı: {e}",
  "tpdf cannot sign an encrypted document yet: the signature's value would be encrypted with the document, and no reader could check it.":
    "tpdf henüz şifreli bir belgeyi imzalayamıyor: imzanın değeri belgeyle birlikte şifrelenirdi ve hiçbir okuyucu onu denetleyemezdi.",
  "This document is certified with no changes permitted, so a further signature would break its certification.":
    "Bu belge hiçbir değişikliğe izin vermeyecek biçimde onaylanmış; yeni bir imza onayı bozar.",
  "A signature locked this document with no changes permitted, so a further signature would break that lock.":
    "Bir imza bu belgeyi hiçbir değişikliğe izin vermeyecek biçimde kilitlemiş; yeni bir imza bu kilidi bozar.",
  "This document is certified, and its certification already says which changes are permitted. tpdf does not add a second statement beside it: sign it without locking.":
    "Bu belge onaylanmış ve onayı hangi değişikliklere izin verildiğini zaten belirtiyor. tpdf yanına ikinci bir beyan eklemez: kilitlemeden imzalayın.",
  "This document is certified, and tpdf draws no visible signature on a certified document: one added as a new field is read by at least one widely used validator as a change the certification does not permit, and whether one drawn in a field the document already has is read the same way has not been measured. Sign the field without a visible appearance.":
    "Bu belge onaylanmış ve tpdf onaylı bir belgeye görünür imza çizmez: yeni alan olarak eklenen bir imzayı yaygın kullanılan en az bir doğrulayıcı, onayın izin vermediği bir değişiklik olarak okuyor. Belgede zaten bulunan bir alana çizilen imzanın da böyle okunup okunmadığı ölçülmedi. Alanı görünür görünüm olmadan imzalayın.",
  "This document is certified, and a visible signature added after a certification is read by at least one widely used validator as a change the certification does not permit. Sign it without a visible appearance --- an invisible signature is accepted.":
    "Bu belge onaylanmış ve onaydan sonra eklenen görünür bir imzayı yaygın kullanılan en az bir doğrulayıcı, onayın izin vermediği bir değişiklik olarak okuyor. Görünür görünüm olmadan imzalayın — görünmez imza kabul edilir.",
  "this document has no page to put a signature on": "bu belgede imzanın konacağı bir sayfa yok",
  "the field is {width} by {height} points, smaller than the {least} a side a visible signature is drawn in --- sign it without an appearance":
    "alan {width} x {height} punto; görünür bir imzanın çizildiği en küçük kenar olan {least} puntodan küçük — görünüm olmadan imzalayın",
  "the signature page has an invalid physical scale": "imza sayfasının fiziksel ölçeği geçersiz",
  "the page chosen for the signature is not in this document":
    "imza için seçilen sayfa bu belgede değil",
  "this document's catalog is not an object of its own":
    "bu belgenin kataloğu ayrı bir nesne değil",
  "could not bring the signature field across: {e}": "imza alanı aktarılamadı: {e}",
  "could not build the signature's revision: {e}": "imza sürümü oluşturulamadı: {e}",
  "{why}, and a new signature field needs a name none has":
    "{why}; yeni bir imza alanı ise hiçbirinde olmayan bir ad gerektiriyor",
  "the page the signature goes on is not a dictionary": "imzanın konacağı sayfa bir sözlük değil",
  "the annotation list of the page the signature goes on":
    "imzanın konacağı sayfanın ek açıklama listesi",
  "this document's catalog is not a dictionary": "bu belgenin kataloğu bir sözlük değil",
  "this document's form is not a dictionary": "bu belgenin formu bir sözlük değil",
  "this document's list of form fields": "bu belgenin form alanları listesi",
  "{what} is not an array": "{what} bir dizi değil",
  "could not bring the signature's page across: {e}": "imzanın sayfası aktarılamadı: {e}",
  "could not bring the field list across: {e}": "alan listesi aktarılamadı: {e}",
  "could not bring the form across: {e}": "form aktarılamadı: {e}",
  "tpdf could not find the signature's {what} exactly once in the revision it built, so it will not guess where to sign":
    (a) =>
      `tpdf, oluşturduğu sürümde imzanın ${a.what === "byte range" ? "bayt aralığını" : a.what === "value" ? "değerini" : a.what} tam olarak bir kez bulamadı; bu yüzden nereye imza atılacağını tahmin etmeyecek`,
  "this document is too large for tpdf to sign": "bu belge tpdf’in imzalayamayacağı kadar büyük",
  // sign_prepare/appearance.rs
  "the text has a `}}` that closes nothing in `{line}` --- write `}}}}` for a brace":
    "metinde `{line}` satırında hiçbir şeyi kapatmayan bir `}` var — ayraç yazmak için `}}` kullanın",
  "the text has a `{{` that is never closed in `{line}` --- write `{{{{` for a brace":
    "metinde `{line}` satırında hiç kapatılmayan bir `{` var — ayraç yazmak için `{{` kullanın",
  "the {what} is longer than the {MAX_NOTE_CHARS} characters a visible signature draws": (a) =>
    `${note(a.what!)} görünür bir imzanın çizdiği ${a.MAX_NOTE_CHARS} karakter sınırını aşıyor`,
  "the reason, {text}, has characters tpdf cannot draw in a visible signature yet (it draws Latin-1 only), and drawing others would put different words on the page --- change the reason, or leave it empty":
    "gerekçede ({text}) tpdf’in görünür imzada henüz çizemediği karakterler var (yalnız Latin-1 çizer); başka karakter çizmek sayfaya farklı sözcükler koyardı — gerekçeyi değiştirin ya da boş bırakın",
  "the location, {text}, has characters tpdf cannot draw in a visible signature yet (it draws Latin-1 only), and drawing others would put different words on the page --- change the location, or leave it empty":
    "konumda ({text}) tpdf’in görünür imzada henüz çizemediği karakterler var (yalnız Latin-1 çizer); başka karakter çizmek sayfaya farklı sözcükler koyardı — konumu değiştirin ya da boş bırakın",
  "the date format is longer than the {MAX_FORMAT_CHARS} characters a visible signature draws":
    "tarih biçimi, görünür bir imzanın çizdiği {MAX_FORMAT_CHARS} karakter sınırını aşıyor",
  "the date format, {format}, has characters tpdf cannot draw in a visible signature yet (it draws Latin-1 only)":
    "tarih biçiminde ({format}) tpdf’in görünür imzada henüz çizemediği karakterler var (yalnız Latin-1 çizer)",
  "the text has more than the {MAX_TEXT_LINES} lines a visible signature draws":
    "metin, görünür bir imzanın çizdiği {MAX_TEXT_LINES} satır sınırını aşıyor",
  "a line of the text is longer than the {MAX_NOTE_CHARS} characters a visible signature draws":
    "metnin bir satırı, görünür bir imzanın çizdiği {MAX_NOTE_CHARS} karakter sınırını aşıyor",
  "the text, {line}, has characters tpdf cannot draw in a visible signature yet (it draws Latin-1 only), and drawing others would put different words on the page --- change the text":
    "metinde ({line}) tpdf’in görünür imzada henüz çizemediği karakterler var (yalnız Latin-1 çizer); başka karakter çizmek sayfaya farklı sözcükler koyardı — metni değiştirin",
  "the text has no words in it, so there is nothing to draw":
    "metinde hiç sözcük yok, bu yüzden çizilecek bir şey yok",
  "a visible signature has to show something --- choose an image or at least one line of text":
    "görünür bir imza bir şey göstermeli — bir resim ya da en az bir satır metin seçin",
  "the certificate names nobody, so there is no name to draw":
    "sertifikada kimsenin adı yok, bu yüzden çizilecek bir ad yok",
  "the certificate's name is longer than the {MAX_NAME_CHARS} characters a visible signature draws --- sign without a visible appearance":
    "sertifikadaki ad, görünür bir imzanın çizdiği {MAX_NAME_CHARS} karakter sınırını aşıyor — görünür görünüm olmadan imzalayın",
  "the certificate's name, {name}, has characters tpdf cannot draw in a visible signature yet (it draws Latin-1 only), and drawing others would put a different name on the page --- turn the name line off, or sign without a visible appearance":
    "sertifikadaki adda ({name}) tpdf’in görünür imzada henüz çizemediği karakterler var (yalnız Latin-1 çizer); başka karakter çizmek sayfaya farklı bir ad koyardı — ad satırını kapatın ya da görünür görünüm olmadan imzalayın",
  "the saved signature image is damaged": "kayıtlı imza resmi bozuk",
  "the rectangle chosen for the signature is not on its page":
    "imza için seçilen dikdörtgen sayfasının üzerinde değil",
  "the rectangle chosen for the signature is smaller than {MIN_SIDE} points a side, too small to read --- sign again and drag a larger one":
    "imza için seçilen dikdörtgenin kenarları {MIN_SIDE} puntodan küçük; okunamayacak kadar küçük — yeniden imzalayıp daha büyük bir dikdörtgen sürükleyin",
  // sign_cms.rs
  "(a certificate with no readable name)": "(okunabilir adı olmayan bir sertifika)",
  "Save your changes first: a signature covers the file as it is on disk, and this document has edits that are not in it yet.":
    "Önce değişikliklerinizi kaydedin: imza dosyanın diskteki halini kapsar ve bu belgede henüz dosyada olmayan düzenlemeler var.",
  "This document is {mb} MB, and tpdf signs documents of up to {most} MB.":
    "Bu belge {mb} MB; tpdf en çok {most} MB belgeleri imzalar.",
  "its RSA key could not be read": "RSA anahtarı okunamadı",
  "its RSA key has {bits} bits, and tpdf signs only with {MIN_RSA_BITS} to {max} bits":
    "RSA anahtarı {bits} bit; tpdf yalnız {MIN_RSA_BITS} ile {max} bit arasıyla imzalar",
  "its key is on an elliptic curve tpdf does not sign with":
    "anahtarı, tpdf’in imzalamada kullanmadığı bir eliptik eğri üzerinde",
  "its key is of a kind tpdf does not sign with (only RSA and ECDSA)":
    "anahtarı, tpdf’in imzalamada kullanmadığı bir türde (yalnız RSA ve ECDSA)",
  "it could not be read": "okunamadı",
  "it is not valid yet": "henüz geçerli değil",
  "it has expired": "süresi dolmuş",
  "it is not issued for signing": "imzalama için verilmemiş",
  "it is issued for {purposes}, not for signing documents": (a) =>
    `şu amaçlar için verilmiş, belge imzalamak için değil: ${a
      .purposes!.split(" and ")
      .map((p) => PURPOSE[p] ?? p)
      .join(", ")}`,
  "its extended key usage could not be read": "genişletilmiş anahtar kullanımı okunamadı",
  "its key usage could not be read": "anahtar kullanımı okunamadı",
  "the signing certificate could not be read: {e}": "imzalama sertifikası okunamadı: {e}",
  "this certificate cannot sign: {why}": "bu sertifika imzalayamaz: {why}",
  "the signer could not be described: {e}": "imzalayan tanımlanamadı: {e}",
  "the signing certificate could not be named: {e}":
    "imzalama sertifikasının adı belirlenemedi: {e}",
  "the digest could not be named: {e}": "özet algoritmasının adı belirlenemedi: {e}",
  "the certificate could not be included: {e}": "sertifika eklenemedi: {e}",
  "certificate {number} of the chain could not be read: {e}":
    "zincirin {number} numaralı sertifikası okunamadı: {e}",
  "the chain could not be included: {e}": "zincir eklenemedi: {e}",
  "the signature could not be made: {e}": "imza oluşturulamadı: {e}",
  "the signature could not be assembled: {e}": "imza bir araya getirilemedi: {e}",
  "the signature could not be encoded: {e}": "imza kodlanamadı: {e}",
  "an ECDSA signature of {bytes} bytes has no halves":
    "{bytes} baytlık bir ECDSA imzası iki yarıya ayrılamaz",
  "the prepared signature {what}, so it was not built for the file on disk --- reopen the document and sign again":
    "hazırlanan imza diskteki dosya için oluşturulmamış ({what}) — belgeyi yeniden açıp tekrar imzalayın",
  "was built against {built} bytes and the file has {was}":
    "{built} bayta göre oluşturulmuş, dosya ise {was} bayt",
  "covers a range that does not frame its own value":
    "kendi değerini çevrelemeyen bir aralığı kapsıyor",
  "has something other than an empty value in its hole":
    "boşluğunda boş değerden başka bir şey var",
  "states a digest that is not the one of its own bytes":
    "kendi baytlarına ait olmayan bir özet belirtiyor",
  "the signature and its certificates take {bytes} bytes, and tpdf keeps signatures to {STEP_TWO_LIMIT} so a timestamp can be added later":
    "imza ve sertifikaları {bytes} bayt tutuyor; sonradan zaman damgası eklenebilsin diye tpdf imzaları {STEP_TWO_LIMIT} bayt ile sınırlar",
  "the document timestamp's revision was built against {built_against} bytes, and the document is {len}":
    "belge zaman damgasının sürümü {built_against} bayta göre oluşturulmuş, belge ise {len} bayt",
  "the document timestamp's revision covers a range that does not frame its own value":
    "belge zaman damgasının sürümü kendi değerini çevrelemeyen bir aralığı kapsıyor",
  "the document timestamp takes {bytes} bytes, and the space set aside for it holds {RESERVED}":
    "belge zaman damgası {bytes} bayt tutuyor, ona ayrılan yer ise {RESERVED} bayt",
  "tpdf's own check of the document timestamp it wrote did not call it intact ({verdict:?})":
    "tpdf, yazdığı belge zaman damgasını kendi denetiminde sağlam bulmadı ({verdict})",
  "tpdf will not sign with this certificate: {why}": "tpdf bu sertifikayla imzalamayacak: {why}",
  "the signature just made does not have one signer":
    "az önce yapılan imzada tek bir imzalayan yok",
  "the timestamp is not one DER value: {e}": "zaman damgası tek bir DER değeri değil: {e}",
  "the timestamped signature could not be encoded: {e}": "zaman damgalı imza kodlanamadı: {e}",
  "the signature with its timestamp takes {bytes} bytes, and the space this document set aside for it holds {RESERVED}":
    "zaman damgasıyla birlikte imza {bytes} bayt tutuyor, bu belgenin ona ayırdığı yer ise {RESERVED} bayt",
  "tpdf's own check of the signature it just made did not find it intact ({verdict:?}, {why:?}), so nothing was written":
    "tpdf az önce yaptığı imzayı kendi denetiminde sağlam bulmadı ({verdict}, {why}), bu yüzden hiçbir şey yazılmadı",
  "tpdf's own check of the signature it just made did not find it intact ({verdict:?}), so nothing was written":
    "tpdf az önce yaptığı imzayı kendi denetiminde sağlam bulmadı ({verdict}), bu yüzden hiçbir şey yazılmadı",
  "tpdf's own check of the timestamp in the signature it just made did not find it intact ({verdict:?}, {why:?}), so nothing was written":
    "tpdf az önce yaptığı imzadaki zaman damgasını kendi denetiminde sağlam bulmadı ({verdict}, {why}), bu yüzden hiçbir şey yazılmadı",
  "tpdf's own check of the timestamp in the signature it just made did not find it intact ({verdict:?}), so nothing was written":
    "tpdf az önce yaptığı imzadaki zaman damgasını kendi denetiminde sağlam bulmadı ({verdict}), bu yüzden hiçbir şey yazılmadı",
  "the signature just made does not decode: {e}": "az önce yapılan imzanın kodu çözülemiyor: {e}",
  // longterm.rs
  "the signer's certificate ({cn})": "imzalayanın sertifikası ({cn})",
  "the certificate above the signer's ({cn})":
    "imzalayanın sertifikasının üstündeki sertifika ({cn})",
  "the timestamp authority's certificate ({cn})": "zaman damgası sunucusunun sertifikası ({cn})",
  "the certificate above the timestamp authority's ({cn})":
    "zaman damgası sunucusunun sertifikasının üstündeki sertifika ({cn})",
  "the signer's certificate": "imzalayanın sertifikası",
  "the timestamp authority's certificate": "zaman damgası sunucusunun sertifikası",
  "the signature just made could not be read to gather its data: {why}":
    "az önce yapılan imza, verilerini toplamak için okunamadı: {why}",
  "long-term validation data needs a timestamp: choose a timestamp authority too":
    "uzun süreli doğrulama verisi için zaman damgası gerekir: bir zaman damgası sunucusu da seçin",
  "{name} does not say where its revocation data is published, so tpdf cannot add long-term validation data for it: that needs a certificate from a certificate authority that publishes revocation data (an OCSP responder or a revocation list over http or https). A timestamp alone works with this certificate":
    "{name} iptal verisinin nerede yayımlandığını belirtmiyor; bu yüzden tpdf onun için uzun süreli doğrulama verisi ekleyemiyor. Bunun için iptal verisi yayımlayan (http ya da https üzerinden bir OCSP sunucusu veya iptal listesi) bir sertifika kuruluşundan alınmış sertifika gerekir. Bu sertifikayla yalnız zaman damgası kullanılabilir",
  "tpdf could not find the certificate that issued {name}, so it cannot ask about its revocation":
    "tpdf, {name} için sertifikayı veren sertifikayı bulamadı; bu yüzden iptal durumunu soramıyor",
  "the timestamp authority {name} is not trusted by this computer: {why}":
    "bu bilgisayar {name} adlı zaman damgası sunucusuna güvenmiyor: {why}",
  "the timestamp authority {name} is not trusted by this computer, so tpdf will not fetch revocation data for it: {why}":
    "bu bilgisayar {name} adlı zaman damgası sunucusuna güvenmiyor, bu yüzden tpdf onun için iptal verisi indirmeyecek: {why}",
  "tpdf could not get revocation data for {name}: {attempts}":
    "tpdf iptal verisini alamadı ({name}): {attempts}",
  "the OCSP responder at {host} says it does not know {name}, so there is no revocation data to keep for it":
    "{host} adresindeki OCSP sunucusu {name} sertifikasını tanımadığını söylüyor; saklanacak bir iptal verisi yok",
  "{name} has been revoked according to {by}. tpdf will not write a signature made with a revoked certificate":
    "{name} iptal edilmiş (kaynak: {by}). tpdf iptal edilmiş bir sertifikayla yapılan imzayı yazmaz",
  "{name} has been revoked since {at} according to {by}. tpdf will not write a signature made with a revoked certificate":
    "{name} {at} tarihinden beri iptal edilmiş (kaynak: {by}). tpdf iptal edilmiş bir sertifikayla yapılan imzayı yazmaz",
  "{by} about {name} does not check out: {why}":
    "{name} hakkındaki bilgi doğrulanamıyor (kaynak: {by}): {why}",
  "the long-term validation data {why}": "uzun süreli doğrulama verisi: {why}",
  "tpdf's own check of the signed document with its long-term validation data did not pass: {why}":
    "tpdf, uzun süreli doğrulama verisi eklenmiş imzalı belgeyi kendi denetiminde geçiremedi: {why}",
  "the archive timestamp, which keeps the signature checkable after the timestamp authority's own certificate expires, could not be added: {why}":
    "zaman damgası sunucusunun sertifikasının süresi dolduktan sonra da imzanın denetlenebilmesini sağlayan arşiv zaman damgası eklenemedi: {why}",
  "its certificate is not in force now": "sertifikası şu anda geçerli değil",
  "whose certificate is not identified": "sertifikası tanımlanmamış",
  "its certificate is not identified": "sertifikası tanımlanmamış",
  "the timestamp's certificate is not identified": "zaman damgasının sertifikası tanımlanmamış",
  "the certificate chain exceeded the hashing budget":
    "sertifika zinciri özet hesaplama bütçesini aştı",
  "would follow a chain of certificates that loops back on itself, which no verifier can end at a root":
    "kendi üzerine dönen bir sertifika zincirini izlemek gerekirdi; hiçbir doğrulayıcı böyle bir zinciri bir kökte bitiremez",
  "would cover more than {MAX_SUBJECTS} certificates, more than any real chain has":
    "{MAX_SUBJECTS} sertifikadan fazlasını kapsaması gerekirdi; hiçbir gerçek zincirde bu kadar yoktur",
  "the OCSP responder at {host} could not be reached ({why})":
    "{host} adresindeki OCSP sunucusuna erişilemedi ({why})",
  "the revocation list at {host} could not be reached ({why})":
    "{host} adresindeki iptal listesine erişilemedi ({why})",
  "the OCSP responder at {host} did not answer within {secs} seconds":
    "{host} adresindeki OCSP sunucusu {secs} saniye içinde yanıt vermedi",
  "the revocation list at {host} did not answer within {secs} seconds":
    "{host} adresindeki iptal listesi {secs} saniye içinde yanıt vermedi",
  "the OCSP responder at {host} answered with HTTP status {code}":
    "{host} adresindeki OCSP sunucusu HTTP {code} durum koduyla yanıt verdi",
  "the revocation list at {host} answered with HTTP status {code}":
    "{host} adresindeki iptal listesi HTTP {code} durum koduyla yanıt verdi",
  "the OCSP responder at {host} answered with more than {kib} KiB":
    "{host} adresindeki OCSP sunucusu {kib} KiB sınırından büyük bir yanıt verdi",
  "the revocation list at {host} answered with more than {kib} KiB":
    "{host} adresindeki iptal listesi {kib} KiB sınırından büyük bir yanıt verdi",
  "would take more than {MAX_REQUESTS} requests":
    "{MAX_REQUESTS} istek sınırından fazlasını gerektirirdi",
  "took longer than {secs} seconds to gather": "toplanması {secs} saniyeden uzun sürdü",
  "would be more than {mib} MiB, more than tpdf adds to a document":
    "{mib} MiB sınırını aşardı; tpdf belgeye bundan fazlasını eklemez",
  "the OCSP responder at {host} answered {status}":
    "{host} adresindeki OCSP sunucusunun yanıtı: {status}",
  "the OCSP responder at {host} answered with something that is not an OCSP response":
    "{host} adresindeki OCSP sunucusu OCSP yanıtı olmayan bir şeyle yanıt verdi",
  "the OCSP response from {host}": "{host} sunucusundan gelen OCSP yanıtı",
  "the revocation list from {host}": "{host} sunucusundan gelen iptal listesi",
  "the new signature is not in it": "yeni imza onun içinde yok",
  "cannot be checked before it is written: the document's signatures together cover more data than tpdf checks at once, so the new signature was not checked again with the data added":
    "yazılmadan önce denetlenemiyor: belgenin imzaları toplamda tpdf’in tek seferde denetlediğinden fazla veri kapsıyor; bu yüzden yeni imza, veri eklendikten sonra yeniden denetlenmedi",
  "the new signature does not read as intact": "yeni imza sağlam okunmuyor",
  "the new signature's timestamp is not in it": "yeni imzanın zaman damgası onun içinde yok",
  "the new signature's timestamp does not read as intact":
    "yeni imzanın zaman damgası sağlam okunmuyor",
  "no revocation answer for {whose}": "iptal yanıtı yok: {whose}",
  "the revocation list in the document": "belgedeki iptal listesi",
  "the OCSP response in the document": "belgedeki OCSP yanıtı",
  "no revocation answer for a chain": "bir zincir için iptal yanıtı yok",
  "the chain above {above} certificate is longer than tpdf judges": (a) =>
    `${owner(a.above!)} sertifikasının üstündeki zincir, tpdf’in değerlendirdiğinden uzun`,
  "the worker built its revision against {built} bytes, and the signed document is {len}":
    "arka plan işlemi sürümünü {built} bayta göre oluşturdu, imzalı belge ise {len} bayt",
  "the archive timestamp's revision states a range outside itself":
    "arşiv zaman damgasının sürümü kendi dışında kalan bir aralık belirtiyor",
  // longterm/existing.rs
  "tpdf could not read this document's signatures: {why}":
    "tpdf bu belgenin imzalarını okuyamadı: {why}",
  "this document has no signature, so there is nothing to add long-term validation data for":
    "bu belgede imza yok, bu yüzden uzun süreli doğrulama verisi eklenecek bir şey yok",
  "this document already holds a signature or a timestamp, so there is no first timestamp to add: tpdf long-term adds validation data and an archive timestamp to it instead":
    "bu belgede zaten bir imza ya da zaman damgası var, bu yüzden eklenecek bir ilk zaman damgası yok: tpdf bunun yerine belgeye uzun süreli doğrulama verisi ve arşiv zaman damgası ekler",
  "this document is encrypted, and tpdf adds a document timestamp only to a document that is not":
    "bu belge şifreli; tpdf belge zaman damgasını yalnız şifresiz belgelere ekler",
  "the document should hold one timestamp and holds {signed} signatures and timestamps":
    "belgede tek bir zaman damgası olmalıydı, ama {signed} imza ve zaman damgası var",
  "tpdf could not read every signature in this document, so it cannot say that the data would cover them all":
    "tpdf bu belgedeki her imzayı okuyamadı, bu yüzden verinin hepsini kapsayacağını söyleyemiyor",
  "the signature {field} certifies this document with no changes permitted, and tpdf appends nothing to such a document: how readers judge validation data and a timestamp added after that certification has not been measured":
    "{field} imzası bu belgeyi hiçbir değişikliğe izin vermeyecek biçimde onaylıyor ve tpdf böyle bir belgeye hiçbir şey eklemez: onaydan sonra eklenen doğrulama verisini ve zaman damgasını okuyucuların nasıl değerlendirdiği ölçülmedi",
  "this document is certified with no changes permitted, and tpdf appends nothing to such a document: how readers judge validation data and a timestamp added after that certification has not been measured":
    "bu belge hiçbir değişikliğe izin vermeyecek biçimde onaylanmış ve tpdf böyle bir belgeye hiçbir şey eklemez: onaydan sonra eklenen doğrulama verisini ve zaman damgasını okuyucuların nasıl değerlendirdiği ölçülmedi",
  "the timestamp of the signature {field} does not verify (it reads {reads}), and long-term validation data cannot make it verify":
    (a) =>
      `${a.field} imzasının zaman damgası doğrulanmıyor (okunan durum: ${READS[a.reads!] ?? a.reads}); uzun süreli doğrulama verisi bunu değiştiremez`,
  "the signature {field} does not verify (it reads {reads}), and long-term validation data cannot make it verify":
    (a) =>
      `${a.field} imzası doğrulanmıyor (okunan durum: ${READS[a.reads!] ?? a.reads}); uzun süreli doğrulama verisi bunu değiştiremez`,
  "this document's signatures together cover more data than tpdf checks at once, so it could not check the result before writing it":
    "bu belgenin imzaları toplamda tpdf’in tek seferde denetlediğinden fazla veri kapsıyor; bu yüzden sonucu yazmadan önce denetleyemedi",
  "the signer of {field} ({name}) is not trusted by this computer, so tpdf will not fetch revocation data for it: {why}":
    "bu bilgisayar {field} alanını imzalayana ({name}) güvenmiyor, bu yüzden tpdf onun için iptal verisi indirmeyecek: {why}",
  "this document's signatures name more than {MAX_SUBJECTS} certificates to ask about, more than tpdf asks about in one run":
    "bu belgenin imzaları, sorulacak {MAX_SUBJECTS} sertifikadan fazlasını belirtiyor; tpdf tek çalıştırmada bu kadarını sormaz",
  "this document already carries as much validation data as tpdf reads, so tpdf could not read back what it would add":
    "bu belge zaten tpdf’in okuyabildiği kadar doğrulama verisi taşıyor; bu yüzden tpdf ekleyeceğini geri okuyamazdı",
  "adding the archive timestamp would exceed the limit of {limit} signature fields":
    "arşiv zaman damgasını eklemek {limit} imza alanı sınırını aşardı",
  "{certificate} for signature field {field}": "{certificate} (imza alanı: {field})",
  "{certificate} for signature fields {fields}": "{certificate} (imza alanları: {fields})",
  "for the signature {field}: {why}": "{field} imzası için: {why}",
  "tpdf's own check of the document with the data added did not pass: the signature {field} {what}":
    "tpdf veri eklenmiş belgeyi kendi denetiminden geçiremedi: {field} imzası {what}",
  "tpdf's own check of the document with the data added did not pass: {why}":
    "tpdf veri eklenmiş belgeyi kendi denetiminden geçiremedi: {why}",
  "its value could not be read to find its certificates: {why}":
    "sertifikalarını bulmak için değeri okunamadı: {why}",
  "{name} does not say where its revocation data is published (an OCSP responder or a revocation list over http or https), so there is none to add for it":
    "{name} iptal verisinin nerede yayımlandığını (http ya da https üzerinden bir OCSP sunucusu veya iptal listesi) belirtmiyor; bu yüzden onun için eklenecek veri yok",
  "{name} has been revoked according to {by}, and tpdf adds long-term validation data only for certificates that are not revoked":
    "{name} iptal edilmiş (kaynak: {by}); tpdf uzun süreli doğrulama verisini yalnız iptal edilmemiş sertifikalar için ekler",
  "{name} has been revoked since {at} according to {by}, and tpdf adds long-term validation data only for certificates that are not revoked":
    "{name} {at} tarihinden beri iptal edilmiş (kaynak: {by}); tpdf uzun süreli doğrulama verisini yalnız iptal edilmemiş sertifikalar için ekler",
  "the worker's answer holds more signatures or certificates than a worker's may":
    "arka plan işleminin yanıtında, izin verilenden fazla imza ya da sertifika var",
  "its timestamp's certificate is not identified": "zaman damgasının sertifikası tanımlanmamış",
  "is not in it where it was": "eski yerinde değil",
  "does not read as intact": "sağlam okunmuyor",
  "is followed by a revision tpdf could not read": "tpdf’in okuyamadığı bir sürümle devam ediyor",
  "reads as followed by a change to a page":
    "sayfada yapılmış bir değişiklikle devam ediyor görünüyor",
  "has a timestamp that does not read as intact": "sağlam okunmayan bir zaman damgası içeriyor",
  "no longer carries its timestamp": "artık zaman damgasını taşımıyor",
  "could not identify the private PDF snapshot": "PDF’nin özel anlık kopyası belirlenemedi",
  "too many existing validation streams to compare":
    "karşılaştırılacak çok fazla mevcut doğrulama akışı var",
  "an existing validation stream could not be read within its size limit":
    "mevcut bir doğrulama akışı boyut sınırı içinde okunamadı",
  "the archive timestamp exceeded the read-back hashing budget":
    "arşiv zaman damgası geri okuma sırasında özet hesaplama bütçesini aştı",
  "expected {count} bytes in the written file and found {held}":
    "yazılan dosyada {count} bayt bekleniyordu, {held} bayt bulundu",
  "the archive timestamp is not in it": "arşiv zaman damgası onun içinde yok",
  "the archive timestamp does not cover the whole file":
    "arşiv zaman damgası dosyanın tamamını kapsamıyor",
  "the archive timestamp does not read as intact": "arşiv zaman damgası sağlam okunmuyor",
  "the worker built its revision against {built} bytes, and the document is {len}":
    "arka plan işlemi sürümünü {built} bayta göre oluşturdu, belge ise {len} bayt",
  "the timestamp authority {name} is not trusted by this computer, so its timestamp would not keep the document checkable here: {why}":
    "bu bilgisayar {name} adlı zaman damgası sunucusuna güvenmiyor; bu yüzden onun zaman damgası belgenin burada denetlenebilir kalmasını sağlamaz: {why}",
  // words.rs
  "a certificate between {whose} and a root is in neither the signature nor on {computer}, and tpdf does not look it up":
    (a) =>
      `${owner(a.whose!)} sertifikası ile bir kök sertifika arasındaki bir sertifika ne imzada ne de ${computer(a.computer!, 1)} var; tpdf onu aramaz`,
  "its chain ends at a root {computer} does not trust. A certificate somebody issued to themselves reads this way, and so does one whose root only Adobe's trust list carries":
    (a) =>
      `sertifika zinciri, ${computer(a.computer!, 0)} tarafından güvenilmeyen bir kökte bitiyor. Birinin kendi kendine verdiği sertifika böyle okunur; kökü yalnız Adobe’nin güven listesinde bulunan sertifika da öyle`,
  "a certificate above {whose} is outside its dates": (a) =>
    `${owner(a.whose!)} sertifikasının üstündeki bir sertifika geçerlilik tarihleri dışında`,
  "the signer's certificate was issued for something other than signing documents":
    "imzalayanın sertifikası belge imzalamaktan başka bir amaç için verilmiş",
  "the authority's certificate was not issued for timestamping":
    "sunucunun sertifikası zaman damgası vermek için verilmemiş",
  "{whose} certificate was not in force then": (a) =>
    `${owner(a.whose!)} sertifikası o sırada geçerli değildi`,
  "{computer} refused its chain": (a) =>
    `sertifika zinciri reddedildi (${computer(a.computer!, 0)} tarafından)`,
  "the signature's certificates could not be prepared for the check":
    "imzanın sertifikaları denetim için hazırlanamadı",
  "the operating system's trust check could not be run":
    "işletim sisteminin güven denetimi çalıştırılamadı",
  "Added long-term validation data for {listed}, then the archive timestamp {archive} over the whole, and saved the result to {name}. Read back after writing: {each} intact, every certificate asked about reads as not revoked from the document's own data, and the archive timestamp covers the whole file.":
    (a) =>
      `Uzun süreli doğrulama verisi eklendi (${listed(a.listed!)}), ardından tümünün üzerine arşiv zaman damgası (${a.archive}) kondu ve sonuç şu dosyaya kaydedildi: ${a.name}. Yazdıktan sonra geri okundu: ${EACH[a.each!] ?? a.each} sağlam, sorulan her sertifika belgenin kendi verisine göre iptal edilmemiş görünüyor ve arşiv zaman damgası dosyanın tamamını kapsıyor.`,
  // commands/sign.rs, sign_finish.rs
  "the page chosen for the signature is not a page of the file on disk --- save the document and sign again":
    "imza için seçilen sayfa diskteki dosyanın bir sayfası değil — belgeyi kaydedip yeniden imzalayın",
  "the page chosen for the signature is no longer in the document":
    "imza için seçilen sayfa artık belgede değil",
  "this signature is no longer held --- sign the document again":
    "bu imza artık bellekte tutulmuyor — belgeyi yeniden imzalayın",
  "reading it back did not find the timestamp of the new signature {field} intact":
    "geri okunduğunda {field} adlı yeni imzanın zaman damgası sağlam bulunmadı",
  "reading it back did not find the new signature {field} locking the document":
    "geri okunduğunda {field} adlı yeni imzanın belgeyi kilitlediği görülmedi",
  "{name} was written, but {what}. Do not rely on that copy.":
    "{name} yazıldı, ama {what}. Bu kopyaya güvenmeyin.",
  "the signed file was written and could not be reopened: {e}":
    "imzalı dosya yazıldı ama yeniden açılamadı: {e}",
  "the signed file was written and could not be checked: {e}":
    "imzalı dosya yazıldı ama denetlenemedi: {e}",
  "{why} --- nothing was written": "{why} — hiçbir şey yazılmadı",
  "the certificate search did not run: {e}": "sertifika araması çalışmadı: {e}",
  "There is no home folder to keep the list of certificate files in.":
    "Sertifika dosyaları listesinin tutulacağı bir ana klasör yok.",
  "{subject} can sign now: choose it when you sign a document.":
    "{subject} artık imzalayabilir: belge imzalarken onu seçin.",
  "Certificate file added. It cannot sign: {why}":
    "Sertifika dosyası eklendi. İmzalayamıyor: {why}",
  "adding the certificate file did not run: {e}":
    "sertifika dosyasını ekleme işlemi çalışmadı: {e}",
  "Certificate files are added to tpdf on Linux; on macOS and Windows, import the file into your keychain or certificate store, and tpdf finds it there.":
    "Sertifika dosyaları tpdf’e Linux’ta eklenir; macOS ve Windows’ta dosyayı anahtar zincirine ya da sertifika deposuna aktarın, tpdf onu orada bulur.",
  "tpdf could not record what this file looked like when it was opened, so it cannot tell that what it signs is that file --- reopen it and sign again":
    "tpdf dosyanın açıldığı andaki durumunu kaydedemedi; bu yüzden imzaladığının o dosya olduğunu bilemiyor — yeniden açıp tekrar imzalayın",
  "the signing did not run: {e}": "imzalama çalışmadı: {e}",
  // commands/validation.rs, validation_data.rs
  "{name} was written, but reading it back did not find what was added: {why}. Do not rely on that copy.":
    "{name} yazıldı, ama geri okunduğunda eklenen bulunamadı: {why}. Bu kopyaya güvenmeyin.",
  "the copy was written and could not be reopened: {e}": "kopya yazıldı ama yeniden açılamadı: {e}",
  "the copy was written and could not be checked: {e}": "kopya yazıldı ama denetlenemedi: {e}",
  "This document is {mb} MB, and tpdf adds validation data to documents of up to {most} MB.":
    "Bu belge {mb} MB; tpdf en çok {most} MB belgelere doğrulama verisi ekler.",
  "Save your changes first: validation data is added to the file as it is on disk, and this document has edits that are not in it yet.":
    "Önce değişikliklerinizi kaydedin: doğrulama verisi dosyanın diskteki haline eklenir ve bu belgede henüz dosyada olmayan düzenlemeler var.",
  "The document with the data added is written as a new file --- choose a name other than the original's.":
    "Veri eklenmiş belge yeni bir dosya olarak yazılır — özgün addan farklı bir ad seçin.",
  "tpdf could not record what this file looked like when it was opened, so it cannot tell that what it adds to is that file --- reopen it and try again":
    "tpdf dosyanın açıldığı andaki durumunu kaydedemedi; bu yüzden veriyi o dosyaya eklediğini bilemiyor — yeniden açıp tekrar deneyin",
  "the file on disk is not the one that was opened, so nothing was added to it --- reopen it and try again":
    "diskteki dosya açılan dosya değil, bu yüzden ona bir şey eklenmedi — yeniden açıp tekrar deneyin",
  "adding the validation data did not run: {e}": "doğrulama verisini ekleme işlemi çalışmadı: {e}",
  // commands/read.rs
  "tpdf could not record what this file looked like when it was opened, so its signatures were not read again":
    "tpdf dosyanın açıldığı andaki durumunu kaydedemedi, bu yüzden imzaları yeniden okunmadı",
  "the signatures could not be read again: {why}": "imzalar yeniden okunamadı: {why}",
  "the file on disk is not the one that was opened, so its signatures were not read again":
    "diskteki dosya açılan dosya değil, bu yüzden imzaları yeniden okunmadı",
  "asking Windows for the root did not run: {e}":
    "Windows’tan kök sertifika isteme işlemi çalışmadı: {e}",
} satisfies Record<string, Wording>;
