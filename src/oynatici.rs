//! Masaüstü oynatıcı: simgelerin altında, tek donanım çözücü, tüm ekranlar.
//! Görünmüyorsa, kilitliyken ve ekran uykudayken durur. Yoklama yok; yalnız olay.
//! Düşük Güç Modu'nda durmaz: pilde hep açık tutan kullanıcıda video hiç oynamıyordu (2026-12-02).
use crate::ortak::*;
use block2::RcBlock;
use objc2::{rc::Retained, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_av_foundation::*;
use objc2_core_graphics::{CGWindowLevelForKey, CGWindowLevelKey};
use objc2_foundation::*;
use std::{cell::{Cell, RefCell}, ptr::NonNull, rc::Rc};

struct Durum {
    mtm: MainThreadMarker,
    oynatici: Retained<AVQueuePlayer>,
    _dongu: Retained<AVPlayerLooper>,
    pencereler: RefCell<Vec<Retained<NSWindow>>>,
    kilitli: Cell<bool>,
    uykuda: Cell<bool>,
}

impl Durum {
    fn pencereleri_kur(&self) {
        for p in self.pencereler.borrow_mut().drain(..) { p.close(); }
        for ekran in NSScreen::screens(self.mtm).iter() {
            let r = ekran.frame();
            let p = unsafe {
                NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(self.mtm), r, NSWindowStyleMask::Borderless, NSBackingStoreType::Buffered, false)
            };
            unsafe { p.setReleasedWhenClosed(false) };
            p.setLevel(CGWindowLevelForKey(CGWindowLevelKey::DesktopWindowLevelKey) as isize);
            p.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle | NSWindowCollectionBehavior::FullScreenNone);
            p.setIgnoresMouseEvents(true);
            p.setHasShadow(false);
            p.setCanHide(false);
            p.setExcludedFromWindowsMenu(true);
            p.setBackgroundColor(Some(&NSColor::blackColor()));
            let g = p.contentView().unwrap();
            g.setWantsLayer(true);
            let k = unsafe { AVPlayerLayer::playerLayerWithPlayer(Some(&self.oynatici)) };
            unsafe { k.setVideoGravity(AVLayerVideoGravityResizeAspectFill.unwrap()) };
            k.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), r.size));
            g.layer().unwrap().addSublayer(&k);
            p.setFrame_display(r, true);
            p.orderFrontRegardless();
            self.pencereler.borrow_mut().push(p);
        }
    }

    fn guncelle(&self) {
        let gorunur = self.pencereler.borrow().iter().any(|p| p.occlusionState().contains(NSWindowOcclusionState::Visible));
        let oyna = gorunur && !self.kilitli.get() && !self.uykuda.get();
        unsafe { if oyna { self.oynatici.play() } else { self.oynatici.pause() } }
        if std::env::var_os("ARKAPLAN_GUNLUK").is_some() {
            eprintln!("oyna={oyna} gorunur={gorunur} kilitli={} uykuda={}", self.kilitli.get(), self.uykuda.get());
        }
    }
}

fn dinle(m: &NSNotificationCenter, ad: &str, d: &Rc<Durum>, is_: impl Fn(&Durum) + 'static) {
    let d = d.clone();
    let blok = RcBlock::new(move |_: NonNull<NSNotification>| { is_(&d); d.guncelle(); });
    // Gözlemci süreç boyunca yaşar
    std::mem::forget(unsafe {
        m.addObserverForName_object_queue_usingBlock(Some(&NSString::from_str(ad)), None, Some(&NSOperationQueue::mainQueue()), &blok)
    });
}

fn gozle(m: &NSNotificationCenter, ad: &str, f: impl Fn() + 'static) {
    let blok = RcBlock::new(move |_: NonNull<NSNotification>| f());
    std::mem::forget(unsafe {
        m.addObserverForName_object_queue_usingBlock(Some(&NSString::from_str(ad)), None, Some(&NSOperationQueue::mainQueue()), &blok)
    });
}

/// Kilit ekranı bekçisi: kilit açılınca (Apple oynatıcısı yavaşlayıp durduktan sonra) hata var mı bakar.
fn bekciyi_kur() {
    let dc = NSDistributedNotificationCenter::defaultCenter();
    gozle(&dc, "com.apple.screenIsUnlocked", || {
        std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_secs(10)); crate::kilit::bekci(); });
    });
}

pub fn calis() -> Sonuc {
    // Kopya yeniden üretimi videonun süresi kadar sürebilir; masaüstünü bekletme
    std::thread::spawn(crate::kilit::onar);
    let ayar = Ayar::oku();
    if ayar.masaustu.is_none() && ayar.kilit.is_some() {
        // Yalnız kilit ekranı: pencere yok, sadece bekçi
        let mtm = MainThreadMarker::new().unwrap();
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
        bekciyi_kur();
        app.run();
        return Ok(());
    }
    let s = ayar.masaustu.ok_or("Masaüstü videosu seçili değil")?;
    let yol = video_yolu(&s.id);
    if !yol.is_file() { return Err("Masaüstü videosu bulunamadı".into()); }
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let (oynatici, dongu) = unsafe {
        let u = NSURL::fileURLWithPath(&NSString::from_str(&yol.to_string_lossy()));
        let oge = AVPlayerItem::playerItemWithURL(&u, mtm);
        let o: Retained<AVQueuePlayer> = AVQueuePlayer::queuePlayerWithItems(&NSArray::new(), mtm);
        o.setMuted(true);
        o.setPreventsDisplaySleepDuringVideoPlayback(false);
        o.setAllowsExternalPlayback(false);
        let d = AVPlayerLooper::playerLooperWithPlayer_templateItem(&o, &oge);
        (o, d)
    };
    let d = Rc::new(Durum { mtm, oynatici, _dongu: dongu, pencereler: RefCell::default(), kilitli: Cell::new(false), uykuda: Cell::new(false) });
    let nc = NSNotificationCenter::defaultCenter();
    dinle(&nc, "NSApplicationDidChangeScreenParametersNotification", &d, |d| d.pencereleri_kur());
    dinle(&nc, "NSWindowDidChangeOcclusionStateNotification", &d, |_| {});
    let wc = NSWorkspace::sharedWorkspace().notificationCenter();
    dinle(&wc, "NSWorkspaceScreensDidSleepNotification", &d, |d| d.uykuda.set(true));
    dinle(&wc, "NSWorkspaceScreensDidWakeNotification", &d, |d| d.uykuda.set(false));
    dinle(&wc, "NSWorkspaceSessionDidResignActiveNotification", &d, |d| d.uykuda.set(true));
    dinle(&wc, "NSWorkspaceSessionDidBecomeActiveNotification", &d, |d| d.uykuda.set(false));
    let dc = NSDistributedNotificationCenter::defaultCenter();
    dinle(&dc, "com.apple.screenIsLocked", &d, |d| d.kilitli.set(true));
    dinle(&dc, "com.apple.screenIsUnlocked", &d, |d| d.kilitli.set(false));
    bekciyi_kur();
    d.pencereleri_kur();
    d.guncelle();
    app.run();
    Ok(())
}
