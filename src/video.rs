//! Video hazırlama (mümkünse bit bit aynı akış, sessiz .mov), önizleme ve tarama.
use crate::ortak::*;
use block2::RcBlock;
use objc2::{rc::Retained, runtime::AnyObject, AllocAnyThread};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_av_foundation::*;
use objc2_core_foundation::CGSize;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_media::{kCMTimeInvalid, kCMTimeZero, kCMVideoCodecType_HEVC, CMSampleBuffer, CMTime, CMTimeRange};
use objc2_core_video::CVImageBuffer;
use objc2_video_toolbox::*;
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use std::{fs, path::{Path, PathBuf}, ptr::{null_mut, NonNull}, sync::{mpsc, Arc, Mutex}, time::{Duration, SystemTime}};

pub const UZANTILAR: [&str; 6] = ["mp4", "mov", "m4v", "webm", "mkv", "avi"];
pub const KISA_SN: f64 = 180.0;

fn url(y: &Path) -> Retained<NSURL> { NSURL::fileURLWithPath(&NSString::from_str(&y.to_string_lossy())) }

#[allow(deprecated)]
fn izler(a: &AVURLAsset, tur: &AVMediaType) -> Vec<Retained<AVAssetTrack>> {
    unsafe { a.tracksWithMediaType(tur).to_vec() }
}
fn video_turu() -> &'static AVMediaType { unsafe { AVMediaTypeVideo.unwrap() } }

#[allow(deprecated)]
pub fn sure(y: &Path) -> Option<f64> {
    let a = unsafe { AVURLAsset::URLAssetWithURL_options(&url(y), None) };
    if izler(&a, video_turu()).is_empty() { return None; }
    let s = unsafe { a.duration().seconds() };
    s.is_finite().then_some(s)
}

#[allow(deprecated)]
pub fn onizleme(y: &Path, hedef: &Path) -> Sonuc {
    unsafe {
        let a = AVURLAsset::URLAssetWithURL_options(&url(y), None);
        let u = AVAssetImageGenerator::assetImageGeneratorWithAsset(&a);
        u.setAppliesPreferredTrackTransform(true);
        u.setMaximumSize(CGSize { width: 640.0, height: 640.0 });
        let g = u.copyCGImageAtTime_actualTime_error(CMTime::new(0, 600), null_mut())
            .map_err(|e| e.localizedDescription().to_string())?;
        let r = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &g);
        let d = r.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()).ok_or("Önizleme üretilemedi")?;
        fs::create_dir_all(hedef.parent().unwrap()).map_err(hata("Klasör"))?;
        atomik_yaz(hedef, &d.to_vec())
    }
}

#[allow(deprecated)]
fn gecirgen_aktar(iz: &AVAssetTrack, hedef: &Path, tekrar: i32) -> Sonuc {
    unsafe {
        let k = AVMutableComposition::composition();
        let yeni = k.addMutableTrackWithMediaType_preferredTrackID(video_turu(), 0).ok_or("Video okunamadı")?;
        let aralik: CMTimeRange = iz.timeRange();
        let mut an = CMTime::new(0, 600);
        for _ in 0..tekrar.max(1) {
            yeni.insertTimeRange_ofTrack_atTime_error(aralik, iz, an).map_err(|e| e.localizedDescription().to_string())?;
            an = an.add(aralik.duration);
        }
        yeni.setPreferredTransform(iz.preferredTransform());
        let o = AVAssetExportSession::exportSessionWithAsset_presetName(&k, AVAssetExportPresetPassthrough).ok_or("Aktarma açılamadı")?;
        o.setOutputURL(Some(&url(hedef)));
        o.setOutputFileType(AVFileTypeQuickTimeMovie);
        let (g, al) = mpsc::channel::<()>();
        let blok = RcBlock::new(move || { let _ = g.send(()); });
        o.exportAsynchronouslyWithCompletionHandler(&blok);
        al.recv_timeout(Duration::from_secs(600)).map_err(|_| "Aktarma zaman aşımı")?;
        if o.status() == AVAssetExportSessionStatus::Completed { return Ok(()); }
        Err(o.error().map(|e| e.localizedDescription().to_string()).unwrap_or("Aktarma başarısız".into()))
    }
}

/// Kilit ekranı kopyasının biçimi; `kilit::onar` eski biçimdeki kopyayı yeniden üretir.
pub const KILIT_BICIM: &str = "hevc60-tsa3";

struct Yazici {
    giris: Retained<AVAssetWriterInput>,
    hata: Option<String>,
}
// VideoToolbox çıktı bloğu başka iş parçacığında çağrılır; erişim Mutex ile sıralı.
unsafe impl Send for Yazici {}

fn cf_sayi(n: f64) -> CFRetained<CFNumber> { CFNumber::new_f64(n) }

/// Kilit ekranı kopyası. Apple'ın oynatıcısı kilit açılışındaki yavaşlamayı (ramp) HEVC zamansal katman
/// bilgisiyle (TSAINFO; Apple klipleri 240 fps, 5 katman) yapar. Katmansız H.264'te her yavaşlamada
/// `VideoSampleReadingErrors Code=4` verip yeni seçime dek donuyordu (2026-12-02, günlükle doğrulandı).
/// Donanım kodlayıcı en çok 3 katman verir: 60 fps, katmanlar 15/30/60 (Apple'ın alt üç katmanı).
/// Kısa klip en az `en_az_sn` olana dek tekrarlanır, uzun klip `en_cok_sn`de kesilir. Ses atılır.
#[allow(deprecated)]
pub fn kilit_kopyasi(kaynak: &Path, hedef: &Path, en_az_sn: f64, en_cok_sn: f64) -> Sonuc {
    let gecici = hedef.with_extension("yeni.mov");
    let _ = fs::remove_file(&gecici);
    let r = kodla(kaynak, &gecici, en_az_sn, en_cok_sn).and_then(|_| fs::rename(&gecici, hedef).map_err(hata("Kopyalanamadı")));
    if r.is_err() { let _ = fs::remove_file(&gecici); }
    r
}

#[allow(deprecated)]
fn kodla(kaynak: &Path, hedef: &Path, en_az_sn: f64, en_cok_sn: f64) -> Sonuc {
    const FPS: f64 = 60.0;
    unsafe {
        let a = AVURLAsset::URLAssetWithURL_options(&url(kaynak), None);
        let iz = izler(&a, video_turu()).into_iter().next().ok_or("Video okunamadı")?;
        let sure = iz.timeRange().duration.seconds();
        if !sure.is_finite() || sure <= 0.0 { return Err("Video süresi okunamadı".into()); }
        let boy = iz.naturalSize();
        let (g, y) = ((boy.width.round() as i32) & !1, (boy.height.round() as i32) & !1);
        if g < 16 || y < 16 { return Err("Video boyutu okunamadı".into()); }
        let toplam = (sure * (en_az_sn / sure).ceil().max(1.0)).min(en_cok_sn);
        let kare_sayisi = (toplam * FPS).round() as i64;

        // Yazıcı: kodlanmış örnekler olduğu gibi (.mov, zaman ölçeği Apple klipleri gibi 240000)
        let w = AVAssetWriter::assetWriterWithURL_fileType_error(&url(hedef), AVFileTypeQuickTimeMovie.unwrap())
            .map_err(|e| e.localizedDescription().to_string())?;
        let giris = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings_sourceFormatHint(video_turu(), None, None);
        giris.setExpectsMediaDataInRealTime(false);
        giris.setMediaTimeScale(240000);
        giris.setTransform(iz.preferredTransform());
        if !w.canAddInput(&giris) { return Err("Video yazıcısı açılamadı".into()); }
        w.addInput(&giris);
        if !w.startWriting() { return Err(w.error().map(|e| e.localizedDescription().to_string()).unwrap_or("Yazma başlamadı".into())); }
        w.startSessionAtSourceTime(kCMTimeZero);
        let ortak = Arc::new(Mutex::new(Yazici { giris: giris.clone(), hata: None }));

        // Donanım HEVC kodlayıcı, zamansal katmanlı
        let ozel = CFDictionary::from_slices(&[kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder], &[CFBoolean::new(true)]);
        let mut ham: *mut VTCompressionSession = null_mut();
        let d = VTCompressionSession::create(None, g, y, kCMVideoCodecType_HEVC, Some(ozel.as_opaque()), None, None, None, null_mut(), NonNull::from(&mut ham));
        if d != 0 || ham.is_null() { return Err(format!("HEVC kodlayıcı açılamadı ({d})")); }
        let ks: CFRetained<VTCompressionSession> = CFRetained::from_raw(NonNull::new_unchecked(ham));
        let oturum: &VTSession = &ks;
        let bit = (g as f64 * y as f64 * FPS * 0.04).clamp(4e6, 40e6);
        let (fr, bit, k3, k15, kare2) = (cf_sayi(FPS), cf_sayi(bit), cf_sayi(3.0), cf_sayi(15.0), cf_sayi(2.0));
        let (katman, taban) = (CFString::from_static_str("NumberOfTemporalLayers"), CFString::from_static_str("BaseLayerFrameRate"));
        let ayarlar: [(&CFString, &CFType); 8] = [
            (kVTCompressionPropertyKey_ProfileLevel, kVTProfileLevel_HEVC_Main_AutoLevel),
            (kVTCompressionPropertyKey_ExpectedFrameRate, &fr),
            (&katman, &k3),
            (&taban, &k15),
            (kVTCompressionPropertyKey_AverageBitRate, &bit),
            (kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration, &kare2),
            (kVTCompressionPropertyKey_RealTime, CFBoolean::new(false)),
            (kVTCompressionPropertyKey_AllowFrameReordering, CFBoolean::new(true)),
        ];
        for (k, v) in &ayarlar {
            let d = VTSessionSetProperty(oturum, k, Some(*v));
            if d != 0 { return Err(format!("Kodlayıcı ayarı reddedildi: {k} ({d})")); }
        }
        ks.prepare_to_encode_frames();

        let o2 = ortak.clone();
        let blok = RcBlock::new(move |durum: i32, _: VTEncodeInfoFlags, sb: *mut CMSampleBuffer| {
            let mut y = o2.lock().unwrap();
            if y.hata.is_some() { return; }
            let Some(sb) = NonNull::new(sb) else { if durum != 0 { y.hata = Some(format!("Kodlama hatası ({durum})")); } return };
            if durum != 0 { y.hata = Some(format!("Kodlama hatası ({durum})")); return; }
            while !y.giris.isReadyForMoreMediaData() { std::thread::sleep(Duration::from_millis(2)); }
            if !y.giris.appendSampleBuffer(sb.as_ref()) { y.hata = Some("Kodlanan kare yazılamadı".into()); }
        });

        // Kaynak kareleri 60 fps'e zaman ölçüsüyle dağıt (30 fps'te her kare iki kez, 120 fps'te yarısı)
        let mut n: i64 = 0;
        let mut onceki: Option<CFRetained<CVImageBuffer>> = None;
        let gonder = |pb: &CVImageBuffer, n: &mut i64, kadar: f64| -> Sonuc {
            while *n < kare_sayisi && (*n as f64) / FPS < kadar {
                if let Some(h) = &ortak.lock().unwrap().hata { return Err(h.clone()); }
                let d = ks.encode_frame_with_output_handler(pb, CMTime::new(*n, FPS as i32), CMTime::new(1, FPS as i32), None, null_mut(), RcBlock::as_ptr(&blok));
                if d != 0 { return Err(format!("Kodlama hatası ({d})")); }
                *n += 1;
            }
            Ok(())
        };
        let ayar = NSDictionary::from_slices(&[&*NSString::from_str("PixelFormatType")], &[&*NSNumber::new_u32(u32::from_be_bytes(*b"420v"))]);
        let mut tur = 0.0;
        'dongu: while n < kare_sayisi {
            let okuyucu = AVAssetReader::assetReaderWithAsset_error(&a).map_err(|e| e.localizedDescription().to_string())?;
            let cikis = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(&iz, Some(&*(Retained::as_ptr(&ayar) as *const NSDictionary<NSString, AnyObject>)));
            cikis.setAlwaysCopiesSampleData(false);
            okuyucu.addOutput(&cikis);
            if !okuyucu.startReading() { return Err("Video okunamadı".into()); }
            let bas = iz.timeRange().start.seconds();
            let mut kare_var = false;
            while let Some(sb) = cikis.copyNextSampleBuffer() {
                let Some(pb) = sb.image_buffer() else { continue };
                let t = tur + (sb.presentation_time_stamp().seconds() - bas);
                if let Some(p) = &onceki { gonder(p, &mut n, t)?; }
                onceki = Some(pb);
                kare_var = true;
                if n >= kare_sayisi { break 'dongu; }
            }
            if !kare_var { return Err("Videodan kare okunamadı".into()); }
            tur += sure;
        }
        if let Some(p) = &onceki { gonder(p, &mut n, f64::INFINITY)?; }
        ks.complete_frames(kCMTimeInvalid);
        ks.invalidate();
        if let Some(h) = ortak.lock().unwrap().hata.clone() { w.cancelWriting(); return Err(h); }
        giris.markAsFinished();
        let (gk, al) = mpsc::channel::<()>();
        let bitti = RcBlock::new(move || { let _ = gk.send(()); });
        w.finishWritingWithCompletionHandler(&bitti);
        al.recv_timeout(Duration::from_secs(120)).map_err(|_| "Yazma zaman aşımı")?;
        if w.status() == AVAssetWriterStatus::Completed { Ok(()) }
        else { Err(w.error().map(|e| e.localizedDescription().to_string()).unwrap_or("Yazma başarısız".into())) }
    }
}

fn ffmpeg() -> Option<String> {
    [ev().join(".local/bin/ffmpeg"), "/opt/homebrew/bin/ffmpeg".into(), "/usr/local/bin/ffmpeg".into()]
        .into_iter().find(|p: &PathBuf| p.is_file()).map(|p| p.to_string_lossy().into())
}

/// Kaynağı destek klasörüne sessiz .mov olarak hazırlar, kimliğini döndürür.
pub fn hazirla(kaynak: &Path) -> Sonuc<Secim> {
    if !kaynak.is_file() { return Err("Dosya bulunamadı".into()); }
    let uz = kaynak.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if !UZANTILAR.contains(&uz.as_str()) { return Err("Bu dosya desteklenen bir video değil".into()); }
    let s = Secim { id: yeni_id(), ad: kaynak.file_stem().unwrap_or_default().to_string_lossy().into() };
    let hedef = video_yolu(&s.id);
    fs::create_dir_all(hedef.parent().unwrap()).map_err(hata("Klasör"))?;
    let r = hazirla_ic(kaynak, &uz, &hedef).and_then(|_| sure(&hedef).map(|_| ()).ok_or("Hazırlanan video açılamadı".to_string()));
    if r.is_err() { let _ = fs::remove_file(&hedef); }
    r.map(|_| s)
}

#[allow(deprecated)]
fn hazirla_ic(kaynak: &Path, uz: &str, hedef: &Path) -> Sonuc {
    let a = unsafe { AVURLAsset::URLAssetWithURL_options(&url(kaynak), None) };
    let vid = izler(&a, video_turu());
    if let (Some(iz), true) = (vid.first(), unsafe { a.isPlayable() }) {
        let sessiz = izler(&a, unsafe { AVMediaTypeAudio.unwrap() }).is_empty();
        if uz == "mov" && sessiz {
            return fs::copy(kaynak, hedef).map(|_| ()).map_err(hata("Kopyalanamadı")); // APFS klonu
        }
        return gecirgen_aktar(iz, hedef, 1);
    }
    let ff = ffmpeg().ok_or(format!(".{uz} için ffmpeg gerekli"))?;
    let k = kaynak.to_string_lossy();
    let bilgi = calistir(&ff, &["-nostdin", "-hide_banner", "-i", &k]).1;
    let satir = bilgi.lines().find(|l| l.contains("Video:")).ok_or("Dosyada video bulunamadı")?;
    let mut arg = vec!["-nostdin", "-y", "-v", "error", "-i", &k, "-map", "0:v:0", "-an"];
    if satir.contains("Video: hevc") { arg.extend(["-c:v", "copy", "-tag:v", "hvc1"]) }
    else if satir.contains("Video: h264") { arg.extend(["-c:v", "copy"]) }
    else if satir.contains("p10") { arg.extend(["-c:v", "hevc_videotoolbox", "-q:v", "85", "-profile:v", "main10", "-pix_fmt", "p010le", "-tag:v", "hvc1"]) }
    else { arg.extend(["-c:v", "hevc_videotoolbox", "-q:v", "85", "-pix_fmt", "yuv420p", "-tag:v", "hvc1"]) }
    let h = hedef.to_string_lossy();
    arg.push(&h);
    let (tamam, c) = calistir(&ff, &arg);
    if tamam { Ok(()) } else { Err(format!("Dönüştürülemedi: {}", c.lines().last().unwrap_or(""))) }
}

pub struct Bulunan { pub yol: PathBuf, pub zaman: SystemTime }

/// İndirilenler, Masaüstü ve Filmler'i (3 seviye) tarar; en yeni önce.
pub fn tara() -> Vec<Bulunan> {
    fn gez(d: &Path, kalan: u8, c: &mut Vec<Bulunan>) {
        for g in fs::read_dir(d).into_iter().flatten().flatten() {
            let (y, ad) = (g.path(), g.file_name().to_string_lossy().to_string());
            let Ok(t) = g.file_type() else { continue };
            if ad.starts_with('.') || t.is_symlink() { continue; }
            if t.is_dir() {
                if kalan > 0 && y.extension().is_none() && ad != "node_modules" && ad != "target" { gez(&y, kalan - 1, c); }
            } else if UZANTILAR.contains(&y.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str()) {
                let zaman = g.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
                c.push(Bulunan { yol: y, zaman });
            }
        }
    }
    let mut c = vec![];
    for d in ["Downloads", "Desktop", "Movies"] { gez(&ev().join(d), 2, &mut c); }
    c.sort_by(|a, b| b.zaman.cmp(&a.zaman));
    c.truncate(300);
    c
}
