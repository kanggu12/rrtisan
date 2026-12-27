//! The program embeds the built web app. Without one it still builds, with a page that says how to get it. The Linux archives of a release
//! embed the helper for the graphics card too: see scripts/release/helper.sh.

use std::path::Path;

fn main() {
    let dist = Path::new("../../web/dist");
    if !dist.join("index.html").exists() {
        let page = "<!doctype html><title>rrtisan</title><p>This build has no web app. Run <code>make web</code> and build again.";
        std::fs::create_dir_all(dist).expect("web/dist can be created");
        std::fs::write(dist.join("index.html"), page).expect("web/dist can be written");
    }
    println!("cargo:rerun-if-changed=../../web/dist");

    println!("cargo:rustc-check-cfg=cfg(helper)");
    println!("cargo:rerun-if-env-changed=RRTISAN_HELPER");
    if let Ok(p) = std::env::var("RRTISAN_HELPER") {
        println!("cargo:rerun-if-changed={p}");
        println!("cargo:rustc-cfg=helper");
        println!("cargo:rustc-env=RRTISAN_HELPER={p}");
    }
}
