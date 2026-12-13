mod arayuz;
mod kilit;
mod masaustu;
mod ortak;
mod oynatici;
mod video;
use ortak::*;
use std::path::Path;

/// hedef: "masaustu" | "kilit" | "ikisi"
pub fn uygula(hedef: &str, dosya: &Path) -> Sonuc {
    let s = video::hazirla(dosya)?;
    let mut a = Ayar::oku();
    let mut sonuc = Ok(());
    if hedef != "masaustu" {
        match kilit::ayarla(&s, a.kilit.as_ref()) {
            Ok(()) => { a.kilit = Some(s.clone()); a.yaz()?; }
            Err(e) => sonuc = Err(format!("Kilit ekranı: {e}")),
        }
    }
    if hedef != "kilit" {
        a.masaustu = Some(s);
        a.yaz()?;
        if let Err(e) = masaustu::baslat() { sonuc = Err(e); }
    } else if a.kilit.is_some() && !masaustu::calisiyor() {
        let _ = masaustu::baslat(); // kilit ekranı bekçisi
    }
    a.supur();
    sonuc
}

pub fn kapat(hedef: &str) -> Sonuc {
    let mut a = Ayar::oku();
    if hedef != "kilit" { a.masaustu = None; a.yaz()?; }
    if hedef != "masaustu" {
        if let Some(s) = a.kilit.take() { kilit::kapat(&s)?; }
        a.yaz()?;
    }
    a.supur();
    // Masaüstü kapandıysa ama kilit duruyorsa süreç yalnız bekçi olarak sürer
    if a.masaustu.is_none() && a.kilit.is_none() { masaustu::kapat(); }
    else if hedef != "kilit" { masaustu::baslat()?; }
    Ok(())
}

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let r = match arg.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => arayuz::ac(),
        ["oynat"] => oynatici::calis().map_err(|e| { eprintln!("{e}"); std::process::exit(0) }),
        [h @ ("masaustu" | "kilit" | "ikisi"), f] => uygula(h, Path::new(f)),
        ["kapat", h @ ("masaustu" | "kilit" | "ikisi")] => kapat(h),
        // Güncellemeden sonra oynatıcıyı yeni ikiliyle tazeler
        ["tazele"] => if Ayar::oku().masaustu.is_some() || Ayar::oku().kilit.is_some() { masaustu::baslat() } else { Ok(()) },
        ["durum"] => { println!("{} oynatici={}", serde_json::to_string(&Ayar::oku()).unwrap(), masaustu::calisiyor()); Ok(()) }
        ["liste"] => { println!("{}", arayuz::liste()); Ok(()) }
        _ => Err("Kullanım: arkaplan [masaustu|kilit|ikisi <video> | kapat masaustu|kilit|ikisi | durum | liste]".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        if std::env::var_os("ARKAPLAN_BILDIR").is_some() {
            calistir("/usr/bin/osascript", &["-e", "on run a", "-e", "display notification (item 1 of a) with title \"Arka Plan\"", "-e", "end run", &e]);
        }
        std::process::exit(1);
    }
}
