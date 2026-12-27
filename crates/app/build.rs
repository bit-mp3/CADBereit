// Windows resources for the portable Studio launcher. The same four polygons
// as studio/logo.svg are rasterised at native taskbar and Explorer sizes.
use std::{env, fs, path::PathBuf, process::Command};

fn inside(x: f64, y: f64, poly: &[(i16, i16)]) -> bool {
    let mut result = false;
    for (i, &(x1, y1)) in poly.iter().enumerate() {
        let (x2, y2) = poly[(i + 1) % poly.len()];
        let (a, b, c, d) = (f64::from(x1), f64::from(y1), f64::from(x2), f64::from(y2));
        if (b > y) != (d > y) && x < (c - a) * (y - b) / (d - b) + a {
            result = !result;
        }
    }
    result
}

fn bitmap(n: usize) -> Vec<u8> {
    let polygons: &[(&[(i16, i16)], [u32; 3])] = &[
        (
            &[
                (88, 25),
                (46, 1),
                (4, 25),
                (4, 75),
                (46, 99),
                (88, 75),
                (72, 66),
                (46, 81),
                (20, 66),
                (20, 34),
                (46, 19),
                (72, 34),
            ],
            [229, 64, 51],
        ),
        (&[(46, 31), (62, 40), (46, 49), (30, 40)], [229, 64, 51]),
        (&[(46, 49), (46, 69), (62, 60), (62, 40)], [171, 34, 27]),
        (&[(30, 40), (30, 60), (46, 69), (46, 49)], [243, 112, 92]),
    ];
    let mut data = Vec::new();
    for num in [
        40,
        n as u32,
        2 * n as u32,
        0x00200001,
        0,
        4 * (n * n) as u32,
        0,
        0,
        0,
        0,
    ] {
        data.extend(num.to_le_bytes());
    }
    let stride = n.div_ceil(32) * 4;
    let mut mask = vec![0u8; stride * n];
    for row in 0..n {
        for col in 0..n {
            let mut rgb = [0u32; 3];
            let mut hits = 0;
            for k in 0..16 {
                let x = (col as f64 + ((k % 4) as f64 + 0.5) / 4.) * 100. / n as f64 - 4.;
                let y = ((n - 1 - row) as f64 + ((k / 4) as f64 + 0.5) / 4.) * 100. / n as f64;
                for (p, colour) in polygons {
                    if inside(x, y, p) {
                        for i in 0..3 {
                            rgb[i] += colour[i];
                        }
                        hits += 1;
                        break;
                    }
                }
            }
            if hits == 0 {
                mask[row * stride + col / 8] |= 0x80 >> (col % 8);
            }
            for i in [2, 1, 0] {
                data.push((rgb[i] / hits.max(1)) as u8);
            }
            data.push(((hits * 255 + 8) / 16) as u8);
        }
    }
    data.extend(mask);
    data
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sizes = [16, 24, 32, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for n in sizes {
        let bytes = bitmap(n);
        let offset = 6 + sizes.len() * 16 + images.len();
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((bytes.len() as u32).to_le_bytes());
        ico.extend((offset as u32).to_le_bytes());
        images.extend(bytes);
    }
    ico.extend(images);
    fs::write(out.join("studio.ico"), ico).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    // VERSIONINFO needs numeric components even for prerelease builds.
    let fields = version.split(['-', '+']).next().unwrap().replace('.', ",");
    let script = format!(
        r#"1 ICON "studio.ico"
1 VERSIONINFO
FILEVERSION {fields},0
PRODUCTVERSION {fields},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "CADBereit Studio"
   VALUE "FileVersion", "{version}"
   VALUE "InternalName", "cadbereit-studio"
   VALUE "OriginalFilename", "CADBereit.exe"
   VALUE "ProductName", "CADBereit"
   VALUE "ProductVersion", "{version}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
    );
    fs::write(out.join("studio.rc"), script).unwrap();
    match Command::new("rc.exe")
        .current_dir(&out)
        .args(["/nologo", "/fo", "studio.res", "studio.rc"])
        .status()
    {
        Ok(status) if status.success() => println!(
            "cargo:rustc-link-arg-bin=cadbereit-studio={}",
            out.join("studio.res").display()
        ),
        _ => println!(
            "cargo:warning=rc.exe unavailable, building the launcher without Windows resources"
        ),
    }
}
