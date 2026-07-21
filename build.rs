//! Discover GSettings schema *data dirs* for Nix/cargo runs.
//!
//! wrapGAppsHook collects dirs into `GSETTINGS_SCHEMAS_PATH`, then at wrap
//! time prefixes them onto **`XDG_DATA_DIRS`**. GLib looks for
//! `$XDG_DATA_DIR/glib-2.0/schemas/gschemas.compiled` — it does **not** use
//! `GSETTINGS_SCHEMAS_PATH` as a runtime env var on Nix-patched GLib.
//!
//! Static glibc would not help: this is data lookup, not libc linking.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn is_valid_data_dir(p: &Path) -> bool {
    p.join("glib-2.0/schemas/gschemas.compiled").is_file()
}

fn push_unique(out: &mut Vec<PathBuf>, p: PathBuf) {
    if is_valid_data_dir(&p) && !out.iter().any(|x| x == &p) {
        out.push(p);
    }
}

fn collect_under_prefix(prefix: &Path, out: &mut Vec<PathBuf>) {
    let schemas = prefix.join("share/gsettings-schemas");
    let Ok(rd) = fs::read_dir(schemas) else {
        return;
    };
    for entry in rd.flatten() {
        push_unique(out, entry.path());
    }
}

fn main() {
    println!("cargo:rerun-if-env-changed=GSETTINGS_SCHEMAS_PATH");
    println!("cargo:rerun-if-env-changed=XDG_DATA_DIRS");
    println!("cargo:rerun-if-env-changed=LIBRARY_PATH");
    println!("cargo:rerun-if-env-changed=LD_LIBRARY_PATH");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");

    let mut dirs: Vec<PathBuf> = Vec::new();

    // wrapGApps accumulates schema data dirs into this var at build time.
    if let Ok(p) = env::var("GSETTINGS_SCHEMAS_PATH") {
        for part in p.split(':').filter(|s| !s.is_empty()) {
            push_unique(&mut dirs, PathBuf::from(part));
        }
    }

    if let Ok(xdg) = env::var("XDG_DATA_DIRS") {
        for part in xdg.split(':').filter(|s| !s.is_empty()) {
            push_unique(&mut dirs, PathBuf::from(part));
        }
    }

    for var in ["LIBRARY_PATH", "LD_LIBRARY_PATH"] {
        if let Ok(lp) = env::var(var) {
            for part in lp.split(':').filter(|s| !s.is_empty()) {
                if let Some(root) = Path::new(part).parent() {
                    collect_under_prefix(root, &mut dirs);
                }
            }
        }
    }

    if let Ok(pc) = env::var("PKG_CONFIG_PATH") {
        for part in pc.split(':').filter(|s| !s.is_empty()) {
            let p = Path::new(part);
            if let Some(root) = p.parent().and_then(|lib| lib.parent()) {
                collect_under_prefix(root, &mut dirs);
            }
        }
    }

    let joined = dirs
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(":");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(
        Path::new(&out_dir).join("gsettings_data_dirs.txt"),
        &joined,
    )
    .expect("write schema data dirs");

    if !joined.is_empty() {
        // Used at runtime to prefix XDG_DATA_DIRS (not GSETTINGS_SCHEMAS_PATH).
        println!("cargo:rustc-env=NIX_GSETTINGS_DATA_DIRS={joined}");
        println!("cargo:warning=baked schema XDG data dirs: {joined}");
    } else {
        println!(
            "cargo:warning=no gschemas.compiled found at build time; \
             runtime will try /proc/self/maps near libgtk-4"
        );
    }
}
