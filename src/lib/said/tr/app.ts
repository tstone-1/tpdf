/** The application around the documents: opening and revealing files, the
 * session, the command-line tool, Explorer's handlers, the default PDF app,
 * the menu, passwords, smaller copies, SyncTeX, the file check before a save,
 * and the check for text the pages do not show (`hidden/survey.rs`). */

import type { Wording } from "../de";

/** "3 pages" or "1 page" in Turkish, with a leading "; " left where it is. */
const sayfa = (text: string): string => text.replace(/(\d+) pages?\b/, "$1 sayfa");

/** `compare.rs` names the two sides "first" and "second". */
const SIDE: Record<string, string> = { first: "birinci", second: "ikinci" };

export default {
  // commands/document.rs
  "The file no longer exists at this location": "Dosya artık bu konumda değil",
  "The document has no folder": "Belge bir klasörde değil",
  "Could not read the folder: {error}": "Klasör okunamadı: {error}",
  "The file path is not valid Unicode": "Dosya yolu geçerli Unicode değil",
  "The file path is invalid": "Dosya yolu geçersiz",
  "Could not show the file in Explorer: {error}": "Dosya Explorer’da gösterilemedi: {error}",
  "Could not show the file in Finder: {error}": "Dosya Finder’da gösterilemedi: {error}",
  "Finder could not show the file": "Finder dosyayı gösteremedi",
  "The file is in no folder": "Dosya herhangi bir klasörde değil",
  "No file manager answered, and the folder could not be opened: {error}":
    "Hiçbir dosya yöneticisi yanıt vermedi ve klasör açılamadı: {error}",
  "The file path cannot be named as a URI": "Dosya yolu URI olarak yazılamıyor",
  "a document of {count} pages is past what tpdf can edit":
    "{count} sayfalık bir belge, tpdf’in düzenleyebileceğinden büyük",
  "no document is open under {doc}": "şu kimlikle açık belge yok: {doc}",
  "Could not open {name}: {e}": "{name} açılamadı: {e}",
  "Could not insert pages from {name}: {why}": "Sayfalar eklenemedi. Dosya: {name}. Neden: {why}",
  "Could not read {name}: {e}": "{name} okunamadı: {e}",
  "the file check did not run: {e}": "dosya denetimi çalışmadı: {e}",
  // commands/read.rs
  "The recognised text exceeds the page limit.": "Tanınan metin sayfa sınırını aşıyor.",
  "Recognised text search stopped: {e}": "Tanınan metinde arama durdu: {e}",
  "the comparison stopped: {e}": "karşılaştırma durdu: {e}",
  "this link is no longer available": "bu bağlantı artık kullanılamıyor",
  "could not reach the system opener: {e}": "sistemin açma aracına erişilemedi: {e}",
  "This field is no longer available": "Bu alan artık kullanılamıyor",
  "Text no longer belongs to this page": "Metin artık bu sayfaya ait değil",
  "This page is no longer in the document": "Bu sayfa artık belgede değil",
  "The file this page came from is no longer open": "Bu sayfanın geldiği dosya artık açık değil",
  "This page has no editable original text": "Bu sayfada düzenlenebilir özgün metin yok",
  // commands/session.rs
  "could not read the session file {path}: {e}": "oturum dosyası okunamadı: {path}: {e}",
  "could not write the session file {path}: {e}": "oturum dosyası yazılamadı: {path}: {e}",
  "the session write did not run: {e}": "oturum yazma işlemi çalışmadı: {e}",
  // commands/hidden.rs and hidden/survey.rs
  "The check was stopped before the last page, so there is no result.":
    "Denetim son sayfaya gelmeden durduruldu, bu yüzden sonuç yok.",
  "Not looked at: comments, form values, attachments, metadata and earlier versions kept in the file.":
    "Bakılmayanlar: yorumlar, form değerleri, ek dosyalar, üstveriler ve dosyada saklanan eski sürümler.",
  "comparing text with the pages": "metin sayfalarla karşılaştırılırken",
  "The check did not run: {e}": "Denetim çalışmadı: {e}",
  "{pages} too large to compare ({numbers}){rest}": (a) =>
    `${sayfa(a.pages!)} karşılaştırılamayacak kadar büyük (${a.numbers})${a.rest}`,
  "{pages} without text not checked ({numbers}){rest}": (a) =>
    `metni olmayan ${sayfa(a.pages!)} denetlenmedi (${a.numbers})${a.rest}`,
  "{count} characters could not be judged{rest}": (a) =>
    `${a.count} karakter değerlendirilemedi${a.rest}`,
  "No hidden text found: {count} characters on {pages} compared with the rendered page{rest}": (
    a,
  ) =>
    `Gizli metin bulunmadı: ${sayfa(a.pages!)} üzerindeki ${a.count} karakter sayfa görüntüsüyle karşılaştırıldı${a.rest}`,
  "1 passage is in the file and not visible on the page, on {pages}.": (a) =>
    `Dosyada olup sayfada görünmeyen 1 metin parçası var (${sayfa(a.pages!)}).`,
  "1 passage is in the file and not visible on the page, on {pages}; {more}": (a) =>
    `Dosyada olup sayfada görünmeyen 1 metin parçası var (${sayfa(a.pages!)}); ${a.more}`,
  "{count} passages are in the file and not visible on the page, on {pages}.": (a) =>
    `Dosyada olup sayfada görünmeyen ${a.count} metin parçası var (${sayfa(a.pages!)}).`,
  "{count} passages are in the file and not visible on the page, on {pages}; {more}": (a) =>
    `Dosyada olup sayfada görünmeyen ${a.count} metin parçası var (${sayfa(a.pages!)}); ${a.more}`,
  // commands/app.rs, commands/mod.rs, render_reply.rs, commands/menubar.rs (`the save did not run` is in save.ts;
  // the two page sentences of commands/hidden.rs are in workers.ts, with ocr.rs)
  "the forward search did not finish: {e}": "ileri arama tamamlanmadı: {e}",
  "the command-line tool change did not run: {e}": "komut satırı aracı değişikliği çalışmadı: {e}",
  "the command-line tool could not be looked for: {e}": "komut satırı aracı aranamadı: {e}",
  "Explorer's handlers could not be read: {e}": "Explorer işleyicileri okunamadı: {e}",
  "Explorer's handlers could not be changed: {e}": "Explorer işleyicileri değiştirilemedi: {e}",
  "the default application change did not run: {e}":
    "varsayılan uygulama değişikliği çalışmadı: {e}",
  "the render service did not answer within {secs} s while {doing}":
    "görüntüleme hizmeti {secs} sn içinde yanıt vermedi (o sırada yapılan: {doing})",
  "the render service stopped": "görüntüleme hizmeti durdu",
  "render thread stopped ({command})": "görüntüleme iş parçacığı durdu ({command})",
  "could not reach the main thread to read the keyboard: {e}":
    "klavyeyi okumak için ana iş parçacığına erişilemedi: {e}",
  "the keyboard layout reader did not answer": "klavye düzeni okuyucusu yanıt vermedi",
  "could not reach the web view to paste: {e}": "yapıştırmak için web görünümüne erişilemedi: {e}",
  // clitool.rs
  "{path} could not be read: {e}": "{path} okunamadı: {e}",
  "{path} is a file that tpdf did not put there": "{path} dosyasını oraya tpdf koymadı",
  "{path} could not be read": "{path} okunamadı",
  "{path} links to {target}, which is not tpdf's":
    "{path} bağlantısının hedefi tpdf’e ait değil: {target}",
  "tpdf could not find where it is running from: {e}": "tpdf nereden çalıştığını bulamadı: {e}",
  "tpdf could not find the folder it is running from": "tpdf çalıştığı klasörü bulamadı",
  "tpdf is running from a temporary location macOS chose, so a link to it would stop working. Move tpdf to the Applications folder, open it from there, and install the command-line tool again.":
    "tpdf, macOS’un seçtiği geçici bir konumdan çalışıyor; bu yüzden ona verilen bağlantı bir süre sonra çalışmaz. tpdf’i Uygulamalar klasörüne taşıyın, oradan açın ve komut satırı aracını yeniden kurun.",
  "The command-line tool is not beside this copy of tpdf ({path}).":
    "Komut satırı aracı tpdf’in bu kopyasının yanında değil ({path}).",
  "Installed. `tpdf` in a terminal now runs the command-line tool ({LINK} links to {path}). Try `tpdf help`.":
    "Kuruldu. Uçbirimde `tpdf` artık komut satırı aracını çalıştırır ({LINK} bağlantısının hedefi: {path}). `tpdf help` komutunu deneyin.",
  "There is no link at {LINK}.": "Şu konumda bağlantı yok: {LINK}.",
  "Neither {LINK} nor {ALIAS} is installed.": "Kurulu değil: {LINK}, {ALIAS}.",
  "{why}, so it was left alone.": "{why}; bu yüzden olduğu gibi bırakıldı.",
  "{path} was not installed.": "{path} kurulmadı.",
  "{path} is still there.": "{path} hâlâ yerinde.",
  "Already installed: {LINK} links to {path}.": "Zaten kurulu: {LINK} bağlantısının hedefi {path}.",
  "The command-line tool is not installed ({LINK} does not exist).":
    "Komut satırı aracı kurulu değil ({LINK} yok).",
  "{why}, so it was left alone. Remove it yourself to install tpdf's.":
    "{why}; bu yüzden olduğu gibi bırakıldı. tpdf’in aracını kurmak için onu kendiniz kaldırın.",
  "`tpdf-cli` runs it too, which is its name on Windows, so one script runs on both.":
    "`tpdf-cli` de aynı aracı çalıştırır. Windows’taki adı budur; böylece tek bir betik ikisinde de çalışır.",
  "the administrator prompt could not be shown: {e}": "yönetici izni penceresi gösterilemedi: {e}",
  "{why} Link status: {primary}; {secondary}.": "{why} Bağlantı durumu: {primary}; {secondary}.",
  "no link at {path}": "şu konumda bağlantı yok: {path}",
  "{path} links to {target}": "{path} bağlantısının hedefi: {target}",
  "The administrator prompt was cancelled.": "Yönetici izni penceresinde vazgeçildi.",
  "The administrator command failed: {why}": "Yönetici komutu başarısız oldu: {why}",
  "the command-line tool is in no folder": "komut satırı aracı herhangi bir klasörde değil",
  "Added {dir} to your PATH. Open a new terminal and run tpdf-cli.":
    "PATH değişkeninize şu klasör eklendi: {dir}. Yeni bir uçbirim açıp tpdf-cli çalıştırın.",
  "{dir} is already on your PATH: run tpdf-cli in a terminal.":
    "Bu klasör PATH değişkeninizde zaten var: {dir}. Uçbirimde tpdf-cli çalıştırın.",
  "Removed {dir} from your PATH. The tool itself is removed together with tpdf.":
    "PATH değişkeninizden şu klasör çıkarıldı: {dir}. Aracın kendisi tpdf ile birlikte kaldırılır.",
  "{dir} is not on your PATH. The tool itself is removed together with tpdf.":
    "Bu klasör PATH değişkeninizde yok: {dir}. Aracın kendisi tpdf ile birlikte kaldırılır.",
  "The command-line tool is installed with tpdf, in {dir}.":
    "Komut satırı aracı tpdf ile birlikte şu klasöre kurulur: {dir}.",
  "The command-line tool is removed together with tpdf; there is nothing to remove separately.":
    "Komut satırı aracı tpdf ile birlikte kaldırılır; ayrıca kaldırılacak bir şey yok.",
  // explorer.rs
  "PDF thumbnails are still {name}'s; turning it on again can replace it.":
    "PDF küçük resimlerini hâlâ {name} sağlıyor; yeniden açmak bunu değiştirebilir.",
  "PDF thumbnails are still {name}'s; turning it on again can replace it. {rest}":
    "PDF küçük resimlerini hâlâ {name} sağlıyor; yeniden açmak bunu değiştirebilir. {rest}",
  "The preview pane still is {name}'s; turning it on again can replace it.":
    "Önizleme bölmesini hâlâ {name} sağlıyor; yeniden açmak bunu değiştirebilir.",
  "The preview pane still is {name}'s; turning it on again can replace it. {rest}":
    "Önizleme bölmesini hâlâ {name} sağlıyor; yeniden açmak bunu değiştirebilir. {rest}",
  "Nothing changed.": "Hiçbir şey değişmedi.",
  "Nothing changed. {rest}": "Hiçbir şey değişmedi. {rest}",
  "Windows could not identify the PDF handler for {interface} (error {status})":
    "Windows şu arabirim için PDF işleyicisini belirleyemedi: {interface} (hata {status})",
  "Explorer did not select tpdf for all requested PDF handlers. Check which handlers Explorer uses.":
    "Explorer, istenen PDF işleyicilerinin tümünde tpdf’i seçmedi. Explorer’ın hangi işleyicileri kullandığını denetleyin.",
  "Explorer still uses tpdf for a PDF handler after its per-user registration was removed.":
    "Kullanıcıya ait kaydı silindiği halde Explorer bir PDF işleyicisi için hâlâ tpdf kullanıyor.",
  "Explorer now shows PDF thumbnails with tpdf.":
    "Explorer artık PDF küçük resimlerini tpdf ile gösteriyor.",
  "Explorer now shows PDF thumbnails with tpdf. {rest}":
    "Explorer artık PDF küçük resimlerini tpdf ile gösteriyor. {rest}",
  "Explorer now shows PDF the preview pane with tpdf.":
    "Explorer artık PDF önizleme bölmesini tpdf ile gösteriyor.",
  "Explorer now shows PDF the preview pane with tpdf. {rest}":
    "Explorer artık PDF önizleme bölmesini tpdf ile gösteriyor. {rest}",
  "Explorer now shows PDF thumbnails and the preview pane with tpdf.":
    "Explorer artık PDF küçük resimlerini ve önizleme bölmesini tpdf ile gösteriyor.",
  "Explorer now shows PDF thumbnails and the preview pane with tpdf. {rest}":
    "Explorer artık PDF küçük resimlerini ve önizleme bölmesini tpdf ile gösteriyor. {rest}",
  "PDF thumbnails are {name}'s again.": "PDF küçük resimlerini yeniden {name} sağlıyor.",
  "PDF thumbnails are {name}'s again. {rest}":
    "PDF küçük resimlerini yeniden {name} sağlıyor. {rest}",
  "The preview pane is {name}'s again.": "Önizleme bölmesini yeniden {name} sağlıyor.",
  "The preview pane is {name}'s again. {rest}":
    "Önizleme bölmesini yeniden {name} sağlıyor. {rest}",
  "Explorer no longer uses tpdf for PDFs.": "Explorer artık PDF dosyaları için tpdf kullanmıyor.",
  "Explorer no longer uses tpdf for PDFs. {rest}":
    "Explorer artık PDF dosyaları için tpdf kullanmıyor. {rest}",
  "where tpdf runs from has no folder": "tpdf’in çalıştığı konumun klasörü yok",
  "{path} is not there, so Explorer has nothing of tpdf's to load; reinstall tpdf":
    "{path} yerinde değil, bu yüzden Explorer’ın yükleyebileceği bir tpdf bileşeni yok; tpdf’i yeniden kurun",
  "the registry could not read {key} (error {status})":
    "kayıt defterinde şu anahtar okunamadı: {key} (hata {status})",
  "the registry could not write {key} (error {status})":
    "kayıt defterinde şu anahtara yazılamadı: {key} (hata {status})",
  "the registry could not remove from {key} (error {status})":
    "kayıt defterinde şu anahtarın içinden silinemedi: {key} (hata {status})",
  "the registry could not remove {key} (error {status})":
    "kayıt defterinde şu anahtar silinemedi: {key} (hata {status})",
  "the registry could not open {key} (error {status})":
    "kayıt defterinde şu anahtar açılamadı: {key} (hata {status})",
  "where tpdf runs from: {e}": "tpdf’in çalıştığı konum: {e}",
  "Explorer is the Windows file manager; on macOS, Finder and Quick Look show PDFs themselves":
    "Explorer, Windows’un dosya yöneticisidir; macOS’ta PDF dosyalarını Finder ve Göz At kendileri gösterir",
  "Explorer is the Windows file manager; on Linux, the file manager's own thumbnailer shows PDFs":
    "Explorer, Windows’un dosya yöneticisidir; Linux’ta PDF dosyalarını dosya yöneticisinin kendi küçük resim üreticisi gösterir",
  // lib.rs
  "{message} --- and the document did not close cleanly: {also}":
    "{message} — ayrıca belge düzgün kapanmadı: {also}",
  // userpath.rs
  "your PATH could not be opened (error {status})": "PATH değişkeniniz açılamadı (hata {status})",
  "your PATH could not be read (error {status})": "PATH değişkeniniz okunamadı (hata {status})",
  "your PATH is not stored as text, so tpdf leaves it alone":
    "PATH değişkeniniz metin olarak saklanmıyor, bu yüzden tpdf ona dokunmuyor",
  "the installation folder contains a semicolon and cannot be a Windows PATH entry":
    "kurulum klasörünün adında noktalı virgül var; Windows PATH girdisi olamaz",
  "your PATH is too long": "PATH değişkeniniz çok uzun",
  "your PATH holds text tpdf cannot read, so tpdf leaves it alone":
    "PATH değişkeninizde tpdf’in okuyamadığı metin var, bu yüzden tpdf ona dokunmuyor",
  "your PATH could not be written (error {status})": "PATH değişkeniniz yazılamadı (hata {status})",
  // defaultapp.rs
  'To change that, select a PDF in Finder, choose Get Info, and pick another application under "Open with", then click "Change All".':
    "Bunu değiştirmek için Finder’da bir PDF seçin, Bilgi Ver’i açın, “Birlikte Aç” altından başka bir uygulama seçin ve “Tümünü Değiştir”e tıklayın.",
  'To change that, open a PDF\'s properties in your file manager and choose another application under "Open With".':
    "Bunu değiştirmek için dosya yöneticisinde bir PDF’nin özelliklerini açın ve “Birlikte Aç” altından başka bir uygulama seçin.",
  "tpdf already opens PDF documents.": "tpdf zaten PDF belgelerini açıyor.",
  "tpdf now opens PDF documents. {change}": "Artık PDF belgelerini tpdf açıyor. {change}",
  "tpdf is not the default: PDF documents still open with {handler}":
    "tpdf varsayılan değil: PDF belgeleri hâlâ şununla açılıyor: {handler}",
  "tpdf is not the default: the system names no application for PDF documents":
    "tpdf varsayılan değil: sistem PDF belgeleri için hiçbir uygulama bildirmiyor",
  "this copy of tpdf is not an application: open tpdf from the Applications folder":
    "tpdf’in bu kopyası bir uygulama değil: tpdf’i Uygulamalar klasöründen açın",
  "a sample document: {e}": "örnek belge: {e}",
  "{still}. The system's question was not confirmed.": "{still}. Sistemin sorusu onaylanmadı.",
  "Settings did not open. Choose tpdf for .pdf under Apps, Default apps.":
    "Ayarlar açılmadı. Uygulamalar, Varsayılan uygulamalar altında .pdf için tpdf’i seçin.",
  "Windows lets only you choose the default. Settings is open at Default apps: choose tpdf, then set it for .pdf.":
    "Windows’ta varsayılan uygulamayı yalnız siz seçebilirsiniz. Ayarlar, Varsayılan uygulamalar bölümünde açık: tpdf’i seçin, sonra .pdf için ayarlayın.",
  "this copy of tpdf is not installed, so there is no tpdf.desktop to name: install the tpdf package and run it from the applications menu":
    "tpdf’in bu kopyası kurulu değil, bu yüzden gösterilecek bir tpdf.desktop yok: tpdf paketini kurun ve uygulamalar menüsünden çalıştırın",
  "tpdf is not the default: {e}": "tpdf varsayılan değil: {e}",
  "the geometry for added text on page {page} could not be read":
    "{page}. sayfada eklenen metnin geometrisi okunamadı",
  "The page count changed from {pages} to {actual}.":
    "Sayfa sayısı değişti. Önceki: {pages}, şimdiki: {actual}.",
  "This combination of characters is not allowed in a PDF password. Check the characters and their writing direction.":
    "Bu karakter birleşimi PDF parolasında kullanılamaz. Karakterleri ve yazım yönlerini denetleyin.",
  "After Unicode preparation a PDF password must contain between 1 and {MAX_BYTES} bytes.":
    "Unicode hazırlığından sonra bir PDF parolası 1 ile {MAX_BYTES} bayt arasında olmalıdır.",
  // protect.rs
  "The password is empty; a document protected with it would open for anybody.":
    "Parola boş; boş parolayla korunan bir belgeyi herkes açabilir.",
  "The password is too long: a PDF password is at most {MAX_BYTES} bytes, and this one is {length}.":
    "Parola çok uzun: PDF parolası en çok {MAX_BYTES} bayt olabilir, bu parolanın uzunluğu ise {length}.",
  "The password holds a control character, such as a tab or a line break, which most readers cannot type back.":
    "Parolada sekme ya da satır sonu gibi bir denetim karakteri var; çoğu okuyucuda bu yeniden yazılamaz.",
  "Changing the password would discard the document restrictions.":
    "Parolayı değiştirmek belge kısıtlamalarını ortadan kaldırır.",
  "This document has no password, so there is none to remove.":
    "Bu belgenin parolası yok, bu yüzden kaldırılacak bir şey de yok.",
  "This document opens without a password. What it restricts was set by whoever made it, and tpdf removes a password only from a document that needs one to open.":
    "Bu belge parolasız açılıyor. Kısıtlamalarını belgeyi oluşturan kişi koymuş; tpdf yalnız açmak için parola isteyen belgelerden parola kaldırır.",
  "tpdf could not get random bytes for the encryption key: {e}":
    "tpdf şifreleme anahtarı için rastgele bayt alamadı: {e}",
  "tpdf could not use this password: {e}": "tpdf bu parolayı kullanamadı: {e}",
  "tpdf could not complete the encryption it wrote: {e}":
    "tpdf yazdığı şifrelemeyi tamamlayamadı: {e}",
  "tpdf could not get random bytes for the file identifier: {e}":
    "tpdf dosya tanımlayıcısı için rastgele bayt alamadı: {e}",
  "tpdf could not read back the copy it built: {e}": "tpdf oluşturduğu kopyayı geri okuyamadı: {e}",
  "The copy tpdf built is still encrypted, so it was not written.":
    "tpdf’in oluşturduğu kopya hâlâ şifreli, bu yüzden yazılmadı.",
  "The copy tpdf built opens without the password, so it was not written.":
    "tpdf’in oluşturduğu kopya parolasız açılıyor, bu yüzden yazılmadı.",
  "The copy tpdf built does not open with the password, so it was not written.":
    "tpdf’in oluşturduğu kopya parolayla açılmıyor, bu yüzden yazılmadı.",
  // compress.rs
  "the resolution is {dpi} pixels an inch; it may be {low} to {high}":
    "çözünürlük inç başına {dpi} piksel; {low} ile {high} arasında olabilir",
  "the JPEG quality is {quality}; it may be 1 to 100":
    "JPEG kalitesi {quality}; 1 ile 100 arasında olabilir",
  "the smaller copy": "küçültülmüş kopya",
  // synctex.rs
  "there is no SyncTeX file beside {path}; compile it with -synctex=1":
    "{path} yanında SyncTeX dosyası yok; -synctex=1 ile derleyin",
  "nothing on any page came from {name}": "hiçbir sayfada şu kaynaktan gelen bir şey yok: {name}",
  "could not read {path}: {e}": "{path} okunamadı: {e}",
  "{path} exceeds the {most} MB SyncTeX file limit":
    "{path} SyncTeX dosya sınırını ({most} MB) aşıyor",
  "the SyncTeX file could not be read: {e}": "SyncTeX dosyası okunamadı: {e}",
  "the SyncTeX file is more than {most} MB decompressed":
    "SyncTeX dosyası açıldığında {most} MB sınırını aşıyor",
  "the SyncTeX file has a line longer than 64 KB":
    "SyncTeX dosyasında 64 KB sınırından uzun bir satır var",
  "{path} names no file": "{path} bir dosya adı belirtmiyor",
  "the SyncTeX file names no input called {name}":
    "SyncTeX dosyasında şu adda bir girdi yok: {name}",
  "the SyncTeX file names {count} different inputs called {name}; give the source's full path":
    "SyncTeX dosyasında aynı adlı {count} farklı girdi var (ad: {name}); kaynağın tam yolunu verin",
  "the SyncTeX file nests boxes more than {MAX_DEPTH} deep":
    "SyncTeX dosyasında kutuların iç içe geçme derinliği {MAX_DEPTH} sınırını aşıyor",
  "the SyncTeX file names more than {MAX_INPUTS} inputs":
    "SyncTeX dosyasında {MAX_INPUTS} sınırından fazla girdi var",
  "the SyncTeX file names inputs whose paths come to more than {most} MB":
    "SyncTeX dosyasındaki girdi yollarının toplamı {most} MB sınırını aşıyor",
  "the SyncTeX file's {name} is {n}, which is not a number tpdf can place a box by":
    "SyncTeX dosyasında {name} değeri {n}; tpdf bu sayıyla bir kutu yerleştiremez",
  // fingerprint.rs
  "could not open {path} to fingerprint it: {e}": "parmak izini almak için {path} açılamadı: {e}",
  "could not read {path}'s metadata: {e}": "üstveriler okunamadı: {path}: {e}",
  "could not read {path} to fingerprint it: {e}": "parmak izini almak için {path} okunamadı: {e}",
  "{path} could not be checked before saving: {e}": "{path} kaydetmeden önce denetlenemedi: {e}",
  "it was modified": "dosya değiştirilmiş",
  "its contents changed while keeping the same length": "uzunluğu aynı kaldı ama içeriği değişti",
  "its length went from {was} to {now}": "uzunluğu {was} iken {now} oldu",
  "{path} changed on disk since you opened it --- {how}":
    "Siz açtıktan sonra {path} diskte değişti — {how}",
  "{fact}. Your edits are still here: save them under another name, or open the file again to start from what is on disk now.":
    "{fact}. Düzenlemeleriniz hâlâ burada: başka bir adla kaydedin ya da diskteki güncel halinden başlamak için dosyayı yeniden açın.",
  // menu.rs
  "could not reach the main thread to build the menu: {e}":
    "menüyü oluşturmak için ana iş parçacığına erişilemedi: {e}",
  "the menu builder did not answer": "menü oluşturucu yanıt vermedi",
  "could not update {count} menu item(s): {items}": (a) =>
    `${a.count} menü öğesi güncellenemedi: ${a.items}`,
  "could not reach the main thread to update the menu: {e}":
    "menüyü güncellemek için ana iş parçacığına erişilemedi: {e}",
  "the menu updater did not answer": "menü güncelleyici yanıt vermedi",
  "could not build the menu item {title:?} (accelerator {accelerator:?}): {e}":
    "menü öğesi oluşturulamadı: {title} (kısayol {accelerator}): {e}",
  "could not build the menu: {e}": "menü oluşturulamadı: {e}",
  // search.rs, opener.rs, compare.rs, imports.rs, encoding.rs, document.rs
  "not a valid pattern": "geçerli bir desen değil",
  "this link is not an address the system could read":
    "bu bağlantı, sistemin okuyabileceği bir adres değil",
  "the system could not open this link": "sistem bu bağlantıyı açamadı",
  "the system could not open this link: {e}": "sistem bu bağlantıyı açamadı: {e}",
  "the {which} document exceeds the character limit for comparison": (a) =>
    `${SIDE[a.which!] ?? a.which} belge, karşılaştırmanın karakter sınırını aşıyor`,
  "the {which} document has more than {MAX_WORDS} words, which is more than tpdf compares": (a) =>
    `${SIDE[a.which!] ?? a.which} belgede ${a.MAX_WORDS} sınırından fazla sözcük var; tpdf bu kadarını karşılaştıramaz`,
  "{name} is encrypted, and tpdf cannot insert pages from an encrypted file yet. Save an unencrypted copy of it first.":
    "{name} şifreli; tpdf henüz şifreli dosyadan sayfa ekleyemiyor. Önce şifresiz bir kopyasını kaydedin.",
  "a file of {count} pages is past what tpdf can insert":
    "{count} sayfalık bir dosya, tpdf’in ekleyebileceğinden büyük",
  "could not parse the document: {e}": "belge çözümlenemedi: {e}",
  "text preview is unavailable": "metin önizlemesi kullanılamıyor",
} satisfies Record<string, Wording>;
