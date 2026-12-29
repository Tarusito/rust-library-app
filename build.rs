fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/camera.m");
        cc::Build::new()
            .file("src/camera.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("book_camera");
        for framework in [
            "AVFoundation",
            "Foundation",
            "CoreMedia",
            "CoreVideo",
            "Vision",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        // cargo run needs the same camera usage description as the .app.
        println!("cargo:rerun-if-changed=packaging/Info.plist");
        println!("cargo:rustc-link-arg=-Wl,-sectcreate,__TEXT,__info_plist,packaging/Info.plist");
    }
    // The icon that Windows shows for the .exe file.
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=packaging/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("packaging/icon.ico")
            .compile()
            .expect("No se pudo incluir el icono");
    }
}
