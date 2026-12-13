//! Masaüstü oynatıcısının açılışta başlaması (LaunchAgent).
use crate::ortak::*;
use std::{fs, path::PathBuf, thread::sleep, time::Duration};

fn plist() -> PathBuf { ev().join("Library/LaunchAgents").join(format!("{SERVIS}.plist")) }
fn alan() -> String { format!("gui/{}", calistir("/usr/bin/id", &["-u"]).1.trim()) }

pub fn calisiyor() -> bool { calistir("/bin/launchctl", &["print", &format!("{}/{SERVIS}", alan())]).1.contains("state = running") }

fn durdur() {
    calistir("/bin/launchctl", &["bootout", &format!("{}/{SERVIS}", alan())]);
    for _ in 0..20 {
        if !calistir("/bin/launchctl", &["print", &format!("{}/{SERVIS}", alan())]).0 { break; }
        sleep(Duration::from_millis(100));
    }
}

/// Oynatıcı .app dışından çalışmalı; içinden çalışırsa macOS uygulamayı "zaten açık" sanıp pencere açmaz.
fn ikili_hazirla() -> Sonuc<PathBuf> {
    let (hedef, gecici) = (destek().join("oynatici"), destek().join("oynatici.yeni"));
    fs::create_dir_all(destek()).map_err(hata("Klasör"))?;
    fs::copy(std::env::current_exe().map_err(hata("Yol"))?, &gecici).map_err(hata("Oynatıcı kopyalanamadı"))?;
    let (ok, c) = calistir("/usr/bin/codesign", &["--force", "--sign", "-", "-i", "com.naberbeya.arkaplan.oynatici", &gecici.to_string_lossy()]);
    if !ok { return Err(format!("Oynatıcı imzalanamadı: {}", c.trim())); }
    fs::rename(&gecici, &hedef).map_err(hata("Oynatıcı"))?;
    Ok(hedef)
}

pub fn baslat() -> Sonuc {
    let mut d = plist::Dictionary::new();
    let s = |x: &str| plist::Value::String(x.into());
    let ikili = ikili_hazirla()?;
    d.insert("Label".into(), s(SERVIS));
    d.insert("ProgramArguments".into(), plist::Value::Array(vec![s(&ikili.to_string_lossy()), s("oynat")]));
    d.insert("RunAtLoad".into(), plist::Value::Boolean(true));
    d.insert("LimitLoadToSessionType".into(), s("Aqua"));
    d.insert("ProcessType".into(), s("Interactive"));
    let mut ka = plist::Dictionary::new(); // yalnız çökerse yeniden başlat
    ka.insert("SuccessfulExit".into(), plist::Value::Boolean(false));
    d.insert("KeepAlive".into(), plist::Value::Dictionary(ka));
    fs::create_dir_all(plist().parent().unwrap()).map_err(hata("Klasör"))?;
    durdur();
    plist::Value::Dictionary(d).to_file_xml(plist()).map_err(hata("LaunchAgent"))?;
    let (ok, c) = calistir("/bin/launchctl", &["bootstrap", &alan(), &plist().to_string_lossy()]);
    if !ok { return Err(format!("Oynatıcı başlatılamadı: {}", c.trim())); }
    for _ in 0..20 { if calisiyor() { return Ok(()); } sleep(Duration::from_millis(150)); }
    Err("Oynatıcı başlamadı".into())
}

pub fn kapat() { durdur(); let _ = fs::remove_file(plist()); let _ = fs::remove_file(destek().join("oynatici")); }
