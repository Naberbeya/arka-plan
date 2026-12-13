//! Yollar, ayar dosyası ve yardımcılar.
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}, process::{Command, Stdio}};

pub type Sonuc<T = ()> = Result<T, String>;
pub const SERVIS: &str = "com.naberbeya.arkaplan";

pub fn ev() -> PathBuf { PathBuf::from(std::env::var("HOME").expect("HOME")) }
pub fn destek() -> PathBuf { ev().join("Library/Application Support/Arka Plan") }
pub fn video_yolu(id: &str) -> PathBuf { destek().join("video").join(format!("{id}.mov")) }
pub fn hata<E: std::fmt::Display>(on: &str) -> impl FnOnce(E) -> String + '_ { move |e| format!("{on}: {e}") }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Secim { pub id: String, pub ad: String }

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
pub struct Ayar { pub masaustu: Option<Secim>, pub kilit: Option<Secim> }

impl Ayar {
    fn yol() -> PathBuf { destek().join("ayar.json") }
    pub fn oku() -> Ayar {
        fs::read(Self::yol()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn yaz(&self) -> Sonuc {
        fs::create_dir_all(destek()).map_err(hata("Klasör"))?;
        atomik_yaz(&Self::yol(), &serde_json::to_vec_pretty(self).unwrap())
    }
    /// Artık hiçbir yerde kullanılmayan hazırlanmış kopyaları siler (özgün dosyalara dokunmaz).
    pub fn supur(&self) {
        let canli: Vec<String> = [&self.masaustu, &self.kilit].iter().filter_map(|s| s.as_ref().map(|s| s.id.clone())).collect();
        for g in fs::read_dir(destek().join("video")).into_iter().flatten().flatten() {
            let y = g.path();
            let kok = y.file_stem().unwrap_or_default().to_string_lossy().to_string();
            if !canli.contains(&kok) { let _ = fs::remove_file(y); }
        }
    }
}

pub fn atomik_yaz(y: &Path, b: &[u8]) -> Sonuc {
    let mut g = y.as_os_str().to_owned();
    g.push(".yeni");
    fs::write(&g, b).map_err(hata("Yazılamadı"))?;
    fs::rename(&g, y).map_err(hata("Yazılamadı"))
}

pub fn calistir(prog: &str, arg: &[&str]) -> (bool, String) {
    match Command::new(prog).args(arg).stdin(Stdio::null()).output() {
        Ok(o) => (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))),
        Err(e) => (false, e.to_string()),
    }
}

pub fn yeni_id() -> String {
    objc2_foundation::NSUUID::new().UUIDString().to_string()
}
