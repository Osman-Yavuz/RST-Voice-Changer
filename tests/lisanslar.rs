//! `THIRD-PARTY-LICENSES.md` programa giren bütün kütüphaneleri taşır.
//!
//! Kütüphane değişince dosya yeniden yazılır:
//! `cargo test --test lisanslar -- --ignored`

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/THIRD-PARTY-LICENSES.md");

/// Programa giren kütüphaneler: "ad sürüm" ve lisansı.
fn libraries() -> BTreeMap<String, String> {
    let out = Command::new(env!("CARGO"))
        .args(["tree", "--locked", "--edges=normal", "--target=x86_64-pc-windows-msvc"])
        .args(["--prefix=none", "--no-dedupe", "--format={p}|{l}"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let text = String::from_utf8(out.stdout).unwrap();
    let mut all: BTreeMap<String, String> = text
        .lines()
        .filter_map(|line| line.split_once('|'))
        .map(|(p, licence)| {
            let mut words = p.split(' ');
            let (name, version) = (words.next().unwrap(), words.next().unwrap());
            (format!("{name} {}", version.trim_start_matches('v')), licence.to_owned())
        })
        .collect();
    all.retain(|name, _| !name.starts_with(env!("CARGO_PKG_NAME")));
    assert!(all.len() > 50, "liste eksik okundu: {}", all.len());
    all
}

#[test]
fn every_library_is_listed() {
    let text = std::fs::read_to_string(FILE).unwrap();
    // Çitlerin arası lisans metnidir, içindeki maddeler ad değildir.
    let listed: Vec<&str> = text
        .split("````")
        .step_by(2)
        .flat_map(str::lines)
        .filter_map(|l| l.strip_prefix("- ")?.split_once(": ").map(|(name, _)| name))
        .collect();
    let all = libraries();
    for name in all.keys() {
        assert!(listed.contains(&name.as_str()), "{name} listede yok; dosyayı yeniden yaz");
    }
    for name in listed {
        let known = all.contains_key(name) || name.starts_with("Rust ");
        assert!(known, "{name} artık kullanılmıyor; dosyayı yeniden yaz");
    }
}

fn source(name: &str) -> PathBuf {
    let home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("USERPROFILE").unwrap()).join(".cargo"));
    let folder = name.replace(' ', "-");
    std::fs::read_dir(home.join("registry/src"))
        .unwrap()
        .map(|d| d.unwrap().path().join(&folder))
        .find(|d| d.is_dir())
        .unwrap_or_else(|| panic!("{folder} indirilmemiş"))
}

fn read(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    let lines: Vec<&str> = text.trim_matches('\n').lines().map(str::trim_end).collect();
    lines.join("\n")
}

/// Kütüphanenin yanında gelen metinler. Seçenekli lisansta yalnızca seçtiğimiz alınır.
fn texts(name: &str, licence: &str) -> Vec<String> {
    let dir = source(name);
    let files = |dir: &Path, wanted: &dyn Fn(&str) -> bool| -> Vec<PathBuf> {
        let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut all: Vec<PathBuf> = all.map(|f| f.unwrap().path()).collect();
        all.retain(|f| {
            f.is_file() && wanted(&f.file_name().unwrap().to_string_lossy().to_uppercase())
        });
        all.sort();
        all
    };
    let mut found = files(&dir, &|f| {
        ["LICEN", "COPYING", "UNLICENSE", "COPYRIGHT"].iter().any(|w| f.starts_with(w))
    });
    if !licence.contains(" AND ") {
        for choice in ["MIT", "APACHE", "ZLIB", "BSD"] {
            let has = |f: &PathBuf| {
                f.file_name().unwrap().to_string_lossy().to_uppercase().contains(choice)
            };
            if found.iter().any(has) {
                found.retain(has);
                break;
            }
        }
    }
    found.extend(files(&dir, &|f| f.starts_with("NOTICE")));
    // egui'nin yazı tipleri kendi lisanslarını yanlarında taşır.
    found.extend(files(&dir.join("fonts"), &|f| f.ends_with(".TXT")));
    found.iter().map(|f| read(f)).collect()
}

#[test]
#[ignore = "dosyayı yeniden yazar"]
fn write_the_list() {
    let mut all = libraries();
    let rust = Command::new("rustc").arg("--version").output().unwrap().stdout;
    let rust = String::from_utf8(rust).unwrap();
    let version = rust.split(' ').nth(1).unwrap();
    all.insert(format!("Rust {version}"), "MIT OR Apache-2.0".into());

    let apache = all
        .keys()
        .filter(|n| !n.starts_with("Rust "))
        .map(|n| source(n).join("LICENSE-APACHE"))
        .find(|f| f.is_file() && read(f).contains("END OF TERMS AND CONDITIONS"))
        .map(|f| read(&f))
        .unwrap();
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, licence) in &all {
        let mut own = if name.starts_with("Rust ") { Vec::new() } else { texts(name, licence) };
        // Yanında lisans dosyası gelmeyenler, hepsinin izin verdiği Apache 2.0 ile kullanılır.
        if !own.iter().any(|t| t.contains("Permission") || t.contains("Apache License")) {
            let ours = own.iter().any(|t| t.contains("Redistribution") || t.contains("UNICODE"));
            if licence.contains("Apache-2.0") && !ours {
                own.push(apache.clone());
            }
        }
        assert!(!own.is_empty(), "{name} ({licence}) için lisans metni yok");
        for text in own {
            groups.entry(text).or_default().push(format!("- {name}: {licence}"));
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.1.cmp(&b.1)));
    let mut out = String::from(
        "# Üçüncü taraf lisansları\n\nProgramın içindeki kütüphaneler ve lisans metinleri. \
         `tests/lisanslar.rs` yazar ve denetler.\n\n*In English: the libraries inside the \
         program and their licence texts.*\n",
    );
    for (text, names) in groups {
        out += &format!("\n---\n\n{}\n\n````text\n{text}\n````\n", names.join("\n"));
    }
    std::fs::write(FILE, out).unwrap();
}
