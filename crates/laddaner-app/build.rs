fn main() {
    println!("cargo:rerun-if-changed=../../build/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("../../build/icon.ico")
            .set("ProductName", "Laddaner")
            .set("FileDescription", "Laddaner")
            .set("InternalName", "laddaner")
            .set("OriginalFilename", "laddaner.exe")
            .set("CompanyName", "Chipi Chapa Corp")
            .compile()
            .expect("compile Laddaner Windows icon and version resources");
    }
}
