/** `progressive.rs`: opening a document and rendering its pages. */

import type { Wording } from "../de";

export default {
  "could not load Pdfium from {path}: {e}": "PDFium şu konumdan yüklenemedi: {path}: {e}",
  "This document is locked, and needs a password.": "Bu belge kilitli; parola gerekiyor.",
  "This document uses a security scheme tpdf cannot read.":
    "Bu belge, tpdf’in okuyamadığı bir güvenlik yöntemi kullanıyor.",
  "This file is not a PDF, or it is damaged beyond reading.":
    "Bu dosya PDF değil ya da okunamayacak kadar bozuk.",
  "This file could not be read from disk.": "Bu dosya diskten okunamadı.",
  "This document could not be opened, and PDFium did not say why.":
    "Bu belge açılamadı; PDFium nedenini bildirmedi.",
  "path is not UTF-8: {path}": "yol UTF-8 değil: {path}",
  "no such page: {index}": "böyle bir sayfa yok: {index}",
  "page {index}: the crop box is not a number": "sayfa dizini {index}: kırpma kutusu sayı değil",
  "buffer is {have} bytes, need exactly {needed} for {width}x{height}":
    "arabellek {have} bayt; {width}x{height} için tam {needed} bayt gerekiyor",
  "could not create a {width}x{height} bitmap":
    "{width}x{height} boyutunda bit eşlem oluşturulamadı",
  "a {width}x{height} tile needs {want} bytes":
    "{width}x{height} boyutundaki bir karo için {want} bayt gerekiyor",
} satisfies Record<string, Wording>;
