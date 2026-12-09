fn main() {
    println!("cargo:rustc-check-cfg=cfg(volt_catalog_signing)");
    println!("cargo:rustc-cfg=volt_catalog_signing");
}
