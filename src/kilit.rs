//! Kilit ekranı: videoyu macOS Aerial kataloğuna kaydeder ve duvar kağıdı olarak seçer.
//! Apple'ın belgelemediği dosyalar; macOS 26'da denendi.
use crate::{ortak::*, video};
use plist::{Dictionary, Value};
use serde_json::{json, Value as J};
use std::{fs, path::PathBuf, thread::sleep, time::{Duration, SystemTime}};

const KAT: &str = "A7C4B1E0-5D52-4F0E-9C1B-6E2A40B1D001";
const ALT: &str = "A7C4B1E0-5D52-4F0E-9C1B-6E2A40B1D002";
/// Kilit kopyası sınırları: çok kısa klip tekrarlanır, uzun klip kesilir (kodlama ~gerçek zamanlı sürer).
const EN_AZ_SN: f64 = 30.0;
const EN_COK_SN: f64 = 120.0;

fn wp(p: &str) -> PathBuf { ev().join("Library/Application Support/com.apple.wallpaper").join(p) }
fn mov(id: &str) -> PathBuf { wp("aerials/videos").join(format!("{id}.mov")) }
fn png(id: &str) -> PathBuf { wp("aerials/thumbnails").join(format!("{id}.png")) }
fn girdiler() -> PathBuf { wp("aerials/manifest/entries.json") }
fn depo() -> PathBuf { wp("Store/Index.plist") }
fn yedek() -> PathBuf { destek().join("onceki-duvar-kagidi.plist") }
/// Hangi seçimin kopyasının hangi biçimde üretildiği (eski biçim açılışta yeniden üretilir).
fn bicim_dosyasi() -> PathBuf { destek().join("kilit-bicim.txt") }
fn bicim_imi(id: &str) -> String { format!("{id} {}", video::KILIT_BICIM) }
fn kopya_uret(id: &str) -> Sonuc {
    let _ = fs::remove_file(bicim_dosyasi());
    video::kilit_kopyasi(&video_yolu(id), &mov(id), EN_AZ_SN, EN_COK_SN)?;
    atomik_yaz(&bicim_dosyasi(), bicim_imi(id).as_bytes())
}
fn dosya_url(p: &PathBuf) -> String { format!("file://{}", p.to_string_lossy().replace('%', "%25").replace(' ', "%20")) }

fn bizim(v: &J) -> bool { v["categories"].as_array().is_some_and(|c| c.iter().any(|x| x == KAT)) }

/// Kendi kaydımızı (varsa) çıkarır, `yeni` verilmişse ekler. Apple'ın kayıtlarına dokunmaz.
fn katalog(yeni: Option<&Secim>) -> Sonuc {
    let b = fs::read(girdiler()).map_err(hata("Aerial kataloğu"))?;
    let mut k: J = serde_json::from_slice(&b).map_err(hata("Aerial kataloğu"))?;
    if !k["assets"].is_array() || !k["categories"].is_array() { return Err("Aerial kataloğu tanınmadı".into()); }
    k["assets"].as_array_mut().unwrap().retain(|v| !bizim(v));
    k["categories"].as_array_mut().unwrap().retain(|v| v["id"] != KAT);
    if let Some(s) = yeni {
        let o = dosya_url(&png(&s.id));
        let alt = json!({"id": ALT, "localizedNameKey": "Arka Planlarım", "localizedDescriptionKey": "Arka Planlarım",
            "preferredOrder": 0, "previewImage": o, "representativeAssetID": s.id});
        let mut ust = alt.clone();
        ust["id"] = KAT.into(); ust["preferredOrder"] = 999.into(); ust["subcategories"] = json!([alt]);
        k["categories"].as_array_mut().unwrap().push(ust);
        k["assets"].as_array_mut().unwrap().push(json!({"id": s.id, "localizedNameKey": s.ad, "accessibilityLabel": s.ad,
            "shotID": format!("ARKAPLAN_{}", &s.id[..8]), "showInTopLevel": true, "includeInShuffle": false, "preferredOrder": 0,
            "categories": [KAT], "subcategories": [ALT], "pointsOfInterest": {}, "previewImage": o,
            "url-4K-SDR-240FPS": dosya_url(&mov(&s.id))}));
    }
    atomik_yaz(&girdiler(), &serde_json::to_vec(&k).unwrap())
}

fn ajani_yenile() {
    calistir("/usr/bin/killall", &["WallpaperAgent"]); // launchd yeniden başlatır
    for _ in 0..20 {
        sleep(Duration::from_millis(250));
        if calistir("/usr/bin/pgrep", &["-x", "WallpaperAgent"]).0 { break; }
    }
    sleep(Duration::from_secs(1));
}

fn degistir(d: &mut Dictionary, secim: &Value, n: &mut u32) {
    for (a, v) in d.iter_mut() {
        let Some(alt) = v.as_dictionary_mut() else { continue };
        if (a == "Desktop" || a == "Linked") && alt.get("Content").is_some_and(|c| c.as_dictionary().is_some()) {
            let c = alt.get_mut("Content").unwrap().as_dictionary_mut().unwrap();
            c.insert("Choices".into(), Value::Array(vec![secim.clone()]));
            c.insert("Shuffle".into(), Value::String("$null".into()));
            for z in ["LastSet", "LastUse"] { alt.insert(z.into(), Value::Date(SystemTime::now().into())); }
            *n += 1;
        } else { degistir(alt, secim, n); }
    }
}

fn depoya_yaz(id: &str) -> Sonuc {
    let mut ayar = Dictionary::new();
    ayar.insert("assetID".into(), Value::String(id.into()));
    let mut veri = vec![];
    Value::Dictionary(ayar).to_writer_binary(&mut veri).map_err(hata("Plist"))?;
    let mut secim = Dictionary::new();
    secim.insert("Provider".into(), Value::String("com.apple.wallpaper.choice.aerials".into()));
    secim.insert("Files".into(), Value::Array(vec![]));
    secim.insert("Configuration".into(), Value::Data(veri));
    let mut kok = Value::from_file(depo()).map_err(hata("Duvar kağıdı ayarı"))?;
    let mut n = 0;
    degistir(kok.as_dictionary_mut().ok_or("Duvar kağıdı ayarı tanınmadı")?, &Value::Dictionary(secim), &mut n);
    if n == 0 { return Err("Duvar kağıdı ayarı tanınmadı; Sistem Ayarları'ndan bir kez duvar kağıdı seç".into()); }
    let mut b = vec![];
    kok.to_writer_binary(&mut b).map_err(hata("Plist"))?;
    atomik_yaz(&depo(), &b)?;
    ajani_yenile();
    if secili(id) { Ok(()) } else { Err("macOS yeni duvar kağıdını kabul etmedi".into()) }
}

/// Depoda bu kimlik hâlâ seçili mi (kullanıcı Sistem Ayarları'ndan değiştirmiş olabilir)?
fn secili(id: &str) -> bool {
    fs::read(depo()).is_ok_and(|b| b.windows(id.len()).any(|w| w == id.as_bytes()))
}

fn dosyalari_sil(id: &str) { let _ = fs::remove_file(mov(id)); let _ = fs::remove_file(png(id)); }

pub fn ayarla(s: &Secim, onceki: Option<&Secim>) -> Sonuc {
    // İlk kez (ya da kullanıcı arada başka duvar kağıdı seçtiyse) geri dönülecek ayarı sakla
    if !onceki.is_some_and(|o| secili(&o.id)) { fs::copy(depo(), yedek()).map_err(hata("Yedek"))?; }
    fs::create_dir_all(wp("aerials/videos")).map_err(hata("Klasör"))?;
    let eski_depo = fs::read(depo()).map_err(hata("Duvar kağıdı ayarı"))?;
    let r = kopya_uret(&s.id)
        .and_then(|_| video::onizleme(&mov(&s.id), &png(&s.id)))
        .and_then(|_| katalog(Some(s)))
        .and_then(|_| depoya_yaz(&s.id));
    if r.is_err() {
        let _ = katalog(onceki);
        let _ = atomik_yaz(&depo(), &eski_depo);
        ajani_yenile();
        dosyalari_sil(&s.id);
    } else if let Some(o) = onceki.filter(|o| o.id != s.id) { dosyalari_sil(&o.id); }
    r
}

pub fn kapat(s: &Secim) -> Sonuc {
    if secili(&s.id) && yedek().is_file() {
        atomik_yaz(&depo(), &fs::read(yedek()).map_err(hata("Yedek"))?)?;
    }
    katalog(None)?;
    ajani_yenile();
    dosyalari_sil(&s.id);
    Ok(())
}

fn eklentiyi_yenile() { calistir("/usr/bin/killall", &["WallpaperAerialsExtension"]); } // ajan yeniden açar

/// Apple kataloğu yenileyip kaydımızı sildiyse geri ekler; eski biçimdeki (katmansız) kopyayı yeniden üretir.
pub fn onar() {
    let Some(s) = Ayar::oku().kilit else { return };
    if !secili(&s.id) { return; }
    let var = fs::read(girdiler()).is_ok_and(|b| b.windows(s.id.len()).any(|w| w == s.id.as_bytes()));
    let guncel = fs::read_to_string(bicim_dosyasi()).is_ok_and(|b| b.trim() == bicim_imi(&s.id)) && video::sure(&mov(&s.id)).is_some();
    if var && guncel { return; }
    if !guncel {
        // Oynatıcı ve arayüz aynı anda onarabilir: yalnız biri üretsin (bayat kilit 15 dk sonra yok sayılır)
        let k = destek().join("kilit-kopya.kilit");
        let bayat = fs::metadata(&k).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().unwrap_or_default() > Duration::from_secs(900));
        if bayat { let _ = fs::remove_file(&k); }
        if fs::OpenOptions::new().write(true).create_new(true).open(&k).is_err() { return; }
        let r = kopya_uret(&s.id);
        let _ = fs::remove_file(&k);
        if r.is_err() { return; }
    }
    if !var { if katalog(Some(&s)).is_ok() { ajani_yenile(); } } else { eklentiyi_yenile(); }
}

/// Kilit açıldıktan sonra Apple oynatıcısı hataya düştüyse (bir daha oynatmaz) eklentiyi tazeler.
pub fn bekci() {
    if Ayar::oku().kilit.is_none_or(|s| !secili(&s.id)) { return; }
    let (_, c) = calistir("/usr/bin/log", &["show", "--last", "1m", "--style", "compact", "--predicate",
        "process == \"WallpaperAerialsExtension\" AND eventMessage CONTAINS \"VideoSampleReadingErrors\""]);
    if c.contains("VideoSampleReadingErrors") { eklentiyi_yenile(); }
}
