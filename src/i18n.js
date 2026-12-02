// English text is the key; this table holds the Turkish. `tools/check-i18n.mjs` checks that every
// text the UI passes through `t(..)` has its Turkish.
const TR = {
  "File": "Dosya",
  "Edit": "Düzen",
  "Format": "Biçim",
  "View": "Görünüm",
  "Preferences": "Tercihler",
  "Help": "Yardım",
  "New File": "Yeni Dosya",
  "Open File...": "Dosya Aç...",
  "Save": "Kaydet",
  "Save As...": "Farklı Kaydet...",
  "Reload from Disk": "Diskten Yeniden Yükle",
  "Save as PDF...": "PDF Olarak Kaydet...",
  "Close Tab": "Sekmeyi Kapat",
  "Close All Tabs": "Tüm Sekmeleri Kapat",
  "Quit": "Çık",
  "Undo": "Geri Al",
  "Redo": "Yinele",
  "Cut": "Kes",
  "Copy": "Kopyala",
  "Paste": "Yapıştır",
  "Select All": "Tümünü Seç",
  "Find...": "Bul...",
  "Replace...": "Değiştir...",
  "Find Next": "Sonrakini Bul",
  "Find Previous": "Öncekini Bul",
  "Find in Preview...": "Önizlemede Bul...",
  "Search in the preview...": "Önizlemede ara...",
  "Bold": "Kalın",
  "Italic": "İtalik",
  "Strikethrough": "Üstü Çizili",
  "Inline code": "Satır İçi Kod",
  "Heading 1": "1. Başlık",
  "Heading 2": "2. Başlık",
  "Heading 3": "3. Başlık",
  "Heading 4": "4. Başlık",
  "Heading 5": "5. Başlık",
  "Quote": "Alıntı",
  "Bulleted list": "Madde Listesi",
  "Numbered list": "Numaralı Liste",
  "Code block": "Kod Bloğu",
  "Link": "Bağlantı",
  "Image": "Resim",
  "Horizontal rule": "Yatay Çizgi",
  "Markdown Preview": "Markdown Önizleme",
  "Word Wrap": "Satır Kaydırma",
  "Line Numbers": "Satır Numaraları",
  "Minimap": "Mini Harita",
  "Menu Bar": "Menü Çubuğu",
  "Increase Font Size": "Yazı Boyutunu Büyüt",
  "Decrease Font Size": "Yazı Boyutunu Küçült",
  "Reset Font Size": "Yazı Boyutunu Sıfırla",
  "Next Tab": "Sonraki Sekme",
  "Previous Tab": "Önceki Sekme",
  "Settings...": "Ayarlar...",
  "Autosave": "Otomatik Kaydet",
  "Load Web Pictures": "Web Resimlerini Yükle",
  "Trim Trailing Spaces on Save": "Kaydederken Sondaki Boşlukları Sil",
  "Theme: System": "Tema: Sistem",
  "Theme: Dark": "Tema: Koyu",
  "Theme: Light": "Tema: Açık",
  "Language: System": "Dil: Sistem",
  "Language: English": "Dil: English",
  "Language: Türkçe": "Dil: Türkçe",
  "About VeloMD": "VeloMD Hakkında",
  "Close": "Kapat",
  "Close Others": "Diğerlerini Kapat",
  "Close Tabs to the Right": "Sağdakileri Kapat",
  "Close All": "Hepsini Kapat",
  "Copy File Path": "Dosya Yolunu Kopyala",
  "Bold (Ctrl+B)": "Kalın (Ctrl+B)",
  "Italic (Ctrl+I)": "İtalik (Ctrl+I)",
  "Link (Ctrl+K)": "Bağlantı (Ctrl+K)",
  "Code block (pick a language)": "Kod bloğu (dil seç)",
  "Show / hide the preview": "Önizlemeyi göster / gizle",
  "Open file (Ctrl+O)": "Dosya aç (Ctrl+O)",
  "Save (Ctrl+S)": "Kaydet (Ctrl+S)",
  "Save the preview as PDF (Ctrl+P)": "Önizlemeyi PDF olarak kaydet (Ctrl+P)",
  "Settings (Ctrl+,)": "Ayarlar (Ctrl+,)",
  "Plain text": "Düz metin",
  "Open file": "Dosya aç",
  "New file": "Yeni dosya",
  "Find": "Bul",
  "Close tab": "Sekmeyi kapat",
  "Ln {}, Col {}": "Satır {}, Sütun {}",
  "{} words · {} chars": "{} kelime · {} karakter",
  "{} selected": "{} karakter seçili",
  "✓ Saved": "✓ Kaydedildi",
  "Unsaved": "Kaydedilmedi",
  "Saving...": "Kaydediliyor...",
  "Changed on disk": "Diskte değişti",
  "Replace": "Değiştir",
  "Replace All": "Tümünü Değiştir",
  "No results": "Sonuç yok",
  "{} of {}": "{} / {}",
  "{} results": "{} sonuç",
  "{}+ results": "{}+ sonuç",
  "Nothing to replace": "Değiştirilecek bir şey yok",
  "Replaced {} occurrence": "{} yer değiştirildi",
  "Replaced {} occurrences": "{} yer değiştirildi",
  "Saved {}": "{} kaydedildi",
  "Saved {} — trimmed {} line": "{} kaydedildi — {} satırın sonu temizlendi",
  "Saved {} — trimmed {} lines": "{} kaydedildi — {} satırın sonu temizlendi",
  "Save failed: {}": "Kaydedilemedi: {}",
  "PDF export failed: {}": "PDF oluşturulamadı: {}",
  "Can't open link: {}": "Bağlantı açılamadı: {}",
  "Reloaded {} (changed on disk) - Ctrl+Z undoes it": "{} yeniden yüklendi (diskte değişti) - Ctrl+Z geri alır",
  "{} changed on disk - your unsaved edits are kept": "{} diskte değişti - kaydedilmemiş düzenlemeleriniz korundu",
  "{} is empty on disk - your text is kept, Ctrl+S writes it back": "{} diskte boş görünüyor - metniniz korundu, Ctrl+S geri yazar",
  "Save file": "Dosyayı kaydet",
  "Save as PDF": "PDF olarak kaydet",
  "Cancel": "Vazgeç",
  "Don't Save": "Kaydetme",
  "Overwrite": "Üzerine Yaz",
  "Reload (discard my edits)": "Yeniden Yükle (düzenlemelerimi at)",
  "Save changes to \"{}\"?": "\"{}\" dosyasındaki değişiklikler kaydedilsin mi?",
  "Your changes will be lost if you don't save them.": "Kaydetmezseniz değişiklikleriniz kaybolur.",
  "\"{}\" changed on disk": "\"{}\" diskte değişti",
  "Someone else modified this file after you opened it. Saving now replaces their version.": "Bu dosya siz açtıktan sonra başka bir yerde değiştirildi. Şimdi kaydederseniz onun sürümünün üzerine yazılır.",
  "A featherweight Markdown editor with a live preview, written in Rust.": "Rust ile yazılmış, canlı önizlemeli, tüy gibi hafif bir Markdown editörü.",
  "Version      ": "Sürüm        ",
  "Built with   ": "Kullanılanlar ",
  "Settings     ": "Ayarlar      ",
  "Session      ": "Oturum       ",
  "MIT License · github.com/tkinali/VeloMD": "MIT Lisansı · github.com/tkinali/VeloMD",
  "APP": "UYGULAMA",
  "EDITOR": "EDİTÖR",
  "PREVIEW": "ÖNİZLEME",
  "Language": "Dil",
  "Theme": "Tema",
  "System": "Sistem",
  "Dark": "Koyu",
  "Light": "Açık",
  "Font": "Yazı tipi",
  "Font size": "Yazı boyutu",
  "Tab size": "Sekme genişliği",
  "Line numbers": "Satır numaraları",
  "Word wrap": "Satır kaydırma",
  "Trim on save": "Kaydederken temizle",
  "Remove spaces and tabs at line ends": "Satır sonlarındaki boşlukları siler",
  "Show preview": "Önizlemeyi göster",
  "Preview theme": "Önizleme teması",
  "Web pictures": "Web resimleri",
  "Fetched from the web, kept a week on disk": "Web'den alınır, diskte bir hafta tutulur",
  "On": "Açık",
  "Off": "Kapalı",
  "System default": "Sistem varsayılanı",
  "Looking for fonts...": "Yazı tipleri aranıyor...",
  "Search fonts...": "Yazı tipi ara...",
  "Task list": "Görev Listesi",
  "Untitled": "Adsız",
  "Autosave delay": "Otomatik kayıt gecikmesi",
  "{} s": "{} sn",
  "Editor font": "Editör yazı tipi",
  "Preview font": "Önizleme yazı tipi",
  "Preview font size": "Önizleme yazı boyutu",
  "Reload": "Yeniden Yükle",
  "Keep My Version": "Benimkini Koru",
  "The file was changed outside VeloMD. Reload it and lose your unsaved edits, or keep your version?": "Dosya VeloMD dışında değişti. Yeniden yüklerseniz kaydedilmemiş düzenlemeleriniz kaybolur; isterseniz sürümünüzü koruyabilirsiniz.",
  "{} was deleted on disk": "{} diskten silindi",
  "Exporting PDF...": "PDF hazırlanıyor...",
  "Restored your unsaved work": "Kaydedilmemiş çalışmanız geri yüklendi",
  "Previous (Shift+Enter)": "Önceki (Shift+Enter)",
  "Next (Enter)": "Sonraki (Enter)",
  "Close (Esc)": "Kapat (Esc)",
  "A featherweight Markdown editor with a live preview.": "Canlı önizlemeli, tüy gibi hafif bir Markdown editörü.",
  "Selecting, copying and searching in the preview work like on a web page.": "Önizlemede seçme, kopyalama ve arama bir web sayfasındaki gibi çalışır.",
  "OK": "Tamam",
  "Version": "Sürüm",
  "Drag to resize": "Boyutlandırmak için sürükleyin",
  "English": "English",
  "Türkçe": "Türkçe",
  "Delete": "Sil",
  "{} words": "{} kelime",
  "Web picture not loaded": "Web resmi yüklenmedi",
  "Show / Hide Preview": "Önizlemeyi Göster / Gizle",
  "Pictures": "Resimler",
  "Save changes?": "Değişiklikler kaydedilsin mi?",
  "Close the window": "Pencereyi kapat",
  "Copied {}": "{} kopyalandı",
  "Full Screen": "Tam Ekran",
};

let lang = 'en';
const listeners = new Set();

/** 'system' | 'en' | 'tr' -> what is actually shown. */
export function resolveLanguage(setting) {
  if (setting === 'en' || setting === 'tr') return setting;
  return (navigator.language || 'en').toLowerCase().startsWith('tr') ? 'tr' : 'en';
}

export function setLanguage(setting) {
  const next = resolveLanguage(setting);
  if (next === lang) return;
  lang = next;
  document.documentElement.lang = next;
  for (const f of listeners) f();
}

export const language = () => lang;
export const onLanguage = (f) => listeners.add(f);

export const MAC = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent || '');

/** Shortcut text the way the platform writes it: on a Mac Ctrl is Command (Ctrl+Tab stays Control). */
export function keys(s) {
  if (!MAC) return s;
  return s
    .replace(/Ctrl\+Shift\+Tab/g, '\u2303\u21e7Tab')
    .replace(/Ctrl\+Tab/g, '\u2303Tab')
    .replace(/Ctrl\+/g, '\u2318')
    .replace(/Alt\+/g, '\u2325')
    .replace(/Shift\+/g, '\u21e7');
}

/** The text for `key` in the current language; every `{}` takes the next argument. */
export function t(key, ...args) {
  let s = lang === 'tr' ? (TR[key] ?? key) : key;
  for (const a of args) s = s.replace('{}', String(a));
  return keys(s);
}
