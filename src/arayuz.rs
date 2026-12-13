//! Pencere: indirilen kısa videolar, iki yuva (masaüstü / kilit).
use crate::{kapat, ortak::*, uygula, video};
use serde_json::{json, Value as J};
use std::{collections::hash_map::DefaultHasher, fs, hash::{Hash, Hasher}, path::{Path, PathBuf}, thread};
use tao::{dpi::LogicalSize, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder}, platform::macos::{ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS}, window::WindowBuilder};
use wry::{http::Response, DragDropEvent, WebViewBuilder};

enum Olay { Js(String), Sec }

fn onbellek(y: &Path) -> PathBuf {
    let mut h = DefaultHasher::new();
    y.hash(&mut h);
    fs::metadata(y).and_then(|m| m.modified()).ok().hash(&mut h);
    destek().join("onizleme").join(format!("{:016x}.png", h.finish()))
}

fn kart(y: &Path) -> Option<J> {
    let sn = video::sure(y);
    let uz = y.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if sn.is_none() && uz != "mkv" && uz != "webm" { return None; } // bozuk dosya
    let o = onbellek(y);
    let var = o.is_file() || (sn.is_some() && video::onizleme(y, &o).is_ok());
    Some(json!({"yol": y, "ad": y.file_stem().unwrap_or_default().to_string_lossy(), "sn": sn,
        "klasor": y.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy(),
        "mb": fs::metadata(y).map(|m| m.len() as f64 / 1e6).unwrap_or(0.0),
        "resim": var.then(|| format!("arkaplan://o/{}", o.file_name().unwrap().to_string_lossy()))}))
}

pub fn liste() -> J {
    let hepsi: Vec<J> = video::tara().iter().filter_map(|b| kart(&b.yol)).collect();
    let toplam = hepsi.len();
    let kisa: Vec<J> = hepsi.into_iter().filter(|k| k["sn"].as_f64().is_none_or(|s| s <= video::KISA_SN)).collect();
    json!({"uzun": toplam - kisa.len(), "videolar": kisa})
}

fn durum() -> J {
    let a = Ayar::oku();
    let y = |s: &Option<Secim>| s.as_ref().map(|s| {
        let o = onbellek(&video_yolu(&s.id));
        if !o.is_file() { let _ = video::onizleme(&video_yolu(&s.id), &o); }
        json!({"ad": s.ad, "resim": format!("arkaplan://o/{}", o.file_name().unwrap().to_string_lossy())})
    });
    json!({"masaustu": y(&a.masaustu), "kilit": y(&a.kilit)})
}

pub fn ac() -> Sonuc {
    let gizli = std::env::var_os("ARKAPLAN_GIZLI").is_some(); // ekrana pencere açmadan sınama
    let mut dongu = EventLoopBuilder::<Olay>::with_user_event().build();
    if gizli { dongu.set_activation_policy(ActivationPolicy::Prohibited); }
    let pencere = WindowBuilder::new().with_title("Arka Plan").with_inner_size(LogicalSize::new(1020.0, 720.0))
        .with_min_inner_size(LogicalSize::new(640.0, 480.0)).with_titlebar_transparent(true)
        .with_fullsize_content_view(true).with_title_hidden(true).with_visible(!gizli)
        .build(&dongu).map_err(hata("Pencere"))?;
    let vekil = dongu.create_proxy();
    let gonder = { let v = vekil.clone(); move |f: &str, j: J| { let _ = v.send_event(Olay::Js(format!("window.{f}({j})"))); } };
    let is_yap = { let g = gonder.clone(); move |is_: Box<dyn FnOnce() -> Sonuc + Send>, tamam: String| {
        let g = g.clone();
        thread::spawn(move || {
            let r = is_();
            g("durumGeldi", durum());
            g("bitti", match r { Ok(()) => json!({"ok": true, "mesaj": tamam}), Err(e) => json!({"ok": false, "mesaj": e}) });
        });
    }};
    let (g1, v2, i2) = (gonder.clone(), vekil.clone(), is_yap);
    let web = WebViewBuilder::new()
        .with_html(include_str!("arayuz.html"))
        .with_custom_protocol("arkaplan".into(), |_, istek| {
            let ad = istek.uri().path().trim_start_matches('/').to_string();
            let guvenli = ad.ends_with(".png") && !ad.contains('/') && !ad.contains("..");
            match guvenli.then(|| fs::read(destek().join("onizleme").join(&ad)).ok()).flatten() {
                Some(b) => Response::builder().header("Content-Type", "image/png").body(b.into()).unwrap(),
                None => Response::builder().status(404).body(Vec::new().into()).unwrap(),
            }
        })
        .with_navigation_handler(|u| u.starts_with("about:") || u.starts_with("data:"))
        .with_ipc_handler(move |istek| {
            let Ok(j) = serde_json::from_str::<J>(istek.body()) else { return };
            if gizli { println!("ipc {}", istek.body()); }
            let (is_, hedef) = (j["is"].as_str().unwrap_or(""), j["hedef"].as_str().unwrap_or("").to_string());
            let gecerli = ["masaustu", "kilit", "ikisi"].contains(&hedef.as_str());
            match is_ {
                "yenile" => { let g = g1.clone(); thread::spawn(move || { crate::kilit::onar(); g("durumGeldi", durum()); g("listeGeldi", liste()); }); }
                "uygula" if gecerli => {
                    let y = PathBuf::from(j["yol"].as_str().unwrap_or(""));
                    i2(Box::new(move || uygula(&hedef, &y)), "Ayarlandı".into());
                }
                "kapat" if gecerli => i2(Box::new(move || kapat(&hedef)), "Kapatıldı".into()),
                "sec" => { let _ = v2.send_event(Olay::Sec); }
                _ => {}
            }
        })
        .with_drag_drop_handler({ let g = gonder.clone(); move |o| {
            if let DragDropEvent::Drop { paths, .. } = o {
                let g = g.clone();
                thread::spawn(move || for p in paths { if let Some(k) = kart(&p) { g("kartEkle", k); } });
            }
            true
        }})
        .build(&pencere).map_err(hata("Arayüz"))?;
    dongu.run(move |olay, _, akis| {
        *akis = ControlFlow::Wait;
        match olay {
            Event::UserEvent(Olay::Js(s)) => {
                if gizli { println!("{}", s.chars().take(300).collect::<String>()); }
                let _ = web.evaluate_script(&s);
            }
            Event::UserEvent(Olay::Sec) => {
                if let Some(p) = dosya_sec() {
                    let g = gonder.clone();
                    thread::spawn(move || match kart(&p) {
                        Some(k) => g("kartEkle", k),
                        None => g("bitti", json!({"ok": false, "mesaj": "Bu dosya açılamadı"})),
                    });
                }
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *akis = ControlFlow::Exit,
            _ => {}
        }
        let _ = &pencere;
    })
}

#[allow(deprecated)]
fn dosya_sec() -> Option<PathBuf> {
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{MainThreadMarker, NSArray, NSString};
    let p = NSOpenPanel::openPanel(MainThreadMarker::new()?);
    let t: Vec<_> = video::UZANTILAR.iter().map(|u| NSString::from_str(u)).collect();
    p.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&t)));
    (p.runModal() == NSModalResponseOK).then(|| p.URLs().firstObject()?.path().map(|s| PathBuf::from(s.to_string()))).flatten()
}
