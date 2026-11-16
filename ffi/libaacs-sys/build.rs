fn main() {
    // Phase 0 : les bindings seront générés ici via bindgen + pkg-config
    // Pour l'instant, compilation sans linking pour permettre cargo check
    println!("cargo:rustc-cfg=ffi_placeholder");
}
