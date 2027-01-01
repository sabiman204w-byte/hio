//! Erstellt das App-Symbol als mehrstufiges ICO und bindet es über das
//! installierte Windows SDK ein. Das Programm bleibt ohne SDK-Symbol baubar.
use std::{env, fs, path::PathBuf, process::Command};

fn bitmap(n: usize, capture: bool) -> Vec<u8> {
    let mut v = vec![];
    for x in [40, n as u32, n as u32 * 2, 0x200001, 0, 0, 0, 0, 0, 0] {
        v.extend(x.to_le_bytes())
    }
    for y in (0..n).rev() {
        for x in 0..n {
            let mut px = [0.; 4];
            for dy in 0..4 {
                for dx in 0..4 {
                    let norm =
                        |a: usize, b: usize| (a as f32 + (b as f32 + 0.5) / 4.) / n as f32 - 0.5;
                    let (u, w) = (norm(x, dx), norm(y, dy));
                    let dist = |(x, y): (f32, f32)| x * x + y * y;
                    if dist(((u.abs() - 0.25).max(0.), (w.abs() - 0.25).max(0.))) > 0.24 * 0.24 {
                        continue;
                    }
                    let f = w + 0.5;
                    let mut color = [255. - 22. * f, 211. - 139. * f, 79. - 61. * f];
                    for j in -1..=1 {
                        let p = u - (j as f32) * 0.20;
                        let t = ((p * 0.15 - w * 0.4) / 0.1825).clamp(-0.5, 0.5);
                        if dist((p - 0.15 * t, w + 0.4 * t)) < 0.0058 {
                            let alpha = 1. - (j + 1) as f32 * 0.17;
                            for c in &mut color {
                                *c = 255. * alpha + *c * (1. - alpha)
                            }
                        }
                    }
                    if capture {
                        let lens = dist((u, w - 0.015));
                        color = if dist((u - 0.26, w + 0.145)) < 0.035 * 0.035 {
                            [255.; 3]
                        } else if dist((u - 0.032, w + 0.028)) < 0.048 * 0.048 {
                            [244., 255., 177.]
                        } else if lens < 0.111 * 0.111 {
                            [174., 115., 35.]
                        } else if lens < 0.168 * 0.168 {
                            [68., 40., 18.]
                        } else if lens < 0.209 * 0.209 {
                            [255.; 3]
                        } else if dist((
                            (u.abs() - 0.255).max(0.),
                            ((w - 0.015).abs() - 0.14).max(0.),
                        )) < 0.115 * 0.115
                            || dist((
                                (u.abs() - 0.095).max(0.),
                                ((w + 0.23).abs() - 0.015).max(0.),
                            )) < 0.065 * 0.065
                        {
                            [60., 40., 17.]
                        } else {
                            [218. - 31. * f, 255. - 96. * f, 120. - 114. * f]
                        };
                    }
                    for k in 0..3 {
                        px[k] += color[k]
                    }
                    px[3] += 255.;
                }
            }
            for c in px {
                v.push((c / 16.) as u8)
            }
        }
    }
    v.resize(v.len() + n * n.div_ceil(32) * 4, 0);
    v
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for bin in ["Luma", "LumaCapture"] {
        icon(&out, bin)
    }
}
fn icon(out: &std::path::Path, bin: &str) {
    let sizes = [16, 24, 32, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut pixels = vec![];
    for n in sizes {
        let b = bitmap(n, bin == "LumaCapture");
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((b.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + pixels.len()) as u32).to_le_bytes());
        pixels.extend(b)
    }
    ico.extend(pixels);
    fs::write(out.join(format!("{bin}.ico")), ico).unwrap();
    fs::write(
        out.join(format!("{bin}.rc")),
        format!("1 ICON \"{bin}.ico\"\r\n"),
    )
    .unwrap();
    let kit = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = fs::read_dir(kit)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap_or_else(|| PathBuf::from("rc.exe"));
    if Command::new(rc)
        .current_dir(out)
        .args([
            "/nologo",
            "/fo",
            &format!("{bin}.res"),
            &format!("{bin}.rc"),
        ])
        .status()
        .is_ok_and(|s| s.success())
    {
        println!(
            "cargo:rustc-link-arg-bin={bin}={}",
            out.join(format!("{bin}.res")).display()
        );
    } else {
        println!("cargo:warning=rc.exe fehlt, kein App-Symbol")
    }
}
