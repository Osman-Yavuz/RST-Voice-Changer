//! Dosyanın simgesini, sürüm bilgisini ve yetki beyanını programa koyar, DLL aramasını daraltır. Simge resim olarak depoda durmaz,
//! saatin yanındakini de çizen `src/icon.rs` ile burada çizilir.

#[path = "src/icon.rs"]
mod icon;

/// Windows'un kullandığı boylar.
const SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

fn main() {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=src/program.manifest");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    // DLL'ler yalnızca System32'den yüklenir; programın yanına konan sahte DLL çalışmaz.
    // Kalanını `main` içindeki `harden_dll_search` kapatır. opengl32, glu32'yi kendi arar;
    // bu yüzden arama yolu daraltıldıktan sonra yüklenir.
    // Brepro: derleme saati dosyaya yazılmaz, aynı kod aynı dosyayı üretir.
    for flag in ["/DEPENDENTLOADFLAG:0x800", "/DELAYLOAD:opengl32.dll", "delayimp.lib", "/Brepro"] {
        println!("cargo:rustc-link-arg-bins={flag}");
    }
    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("simge.ico");
    std::fs::write(&path, ico()).unwrap();
    // Programın ne olduğunu hem kullanıcıya hem güvenlik yazılımlarına söyler.
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set_manifest_file("src/program.manifest")
        .set("ProductName", "RST Voice Changer")
        .set("FileDescription", "RST Voice Changer")
        .set("InternalName", "RST-Voice-Changer")
        .set("OriginalFilename", "RST-Voice-Changer.exe")
        .set("LegalCopyright", "MIT")
        .set("Comments", env!("CARGO_PKG_REPOSITORY"))
        .compile()
        .unwrap();
}

/// Sıkıştırılmamış 32 bitlik resimlerden oluşan .ico dosyası.
fn ico() -> Vec<u8> {
    let images = SIZES.map(|size| {
        // BITMAPINFOHEADER; yükseklik, renkler ve saydamlık maskesi için iki katıdır.
        let mut out = Vec::new();
        for n in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            out.extend(n.to_le_bytes());
        }
        // Satırlar alttan üste, renkler mavi, yeşil, kırmızı sırasıyladır.
        let rgba = icon::rgba(size, [0xFF, 0xA0, 0x3A], [0x1E, 0x16, 0x2C], true);
        for row in rgba.chunks((size * 4) as usize).rev() {
            out.extend(row.chunks(4).flat_map(|c| [c[2], c[1], c[0], c[3]]));
        }
        // Saydamlık zaten renklerdedir, maske boş kalır.
        out.resize(out.len() + (size.div_ceil(32) * 4 * size) as usize, 0);
        out
    });
    let mut out = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
    let mut at = (6 + 16 * SIZES.len()) as u32;
    for (size, image) in SIZES.iter().zip(&images) {
        // 256, tek baytta 0 yazılır.
        out.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += image.len() as u32;
    }
    images.iter().for_each(|i| out.extend(i));
    out
}
