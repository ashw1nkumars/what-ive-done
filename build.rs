//! Embeds the built web app. `web/dist/index.html` is a single self-contained
//! file (`npm run build` in `web/`); without it a stub page is embedded so the
//! Rust crate still builds and tests run on a machine with no Node.
use std::{env, fs, path::Path};

const STUB: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>what-ive-done</title></head><body style=\"font-family:sans-serif;padding:2rem\">\
<h1>Web UI not built</h1><p>Run <code>npm ci &amp;&amp; npm run build</code> in <code>web/</code>, \
then rebuild wid. The JSON API under <code>/api/sessions</code> works without it.</p></body></html>";

fn main() {
    let dist = Path::new("web/dist/index.html");
    println!("cargo:rerun-if-changed={}", dist.display());
    println!("cargo:rerun-if-changed=build.rs");
    let page = fs::read_to_string(dist).unwrap_or_else(|_| STUB.to_owned());
    let out = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("index.html");
    fs::write(out, page).expect("write embedded page");
}
