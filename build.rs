fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=studio/icons/icon.ico");
    #[cfg(windows)]
    {
        let mut res = tauri_winres::WindowsResource::new();
        res.set_icon("studio/icons/icon.ico").set("FileDescription", "Kalkan-RS").set("ProductName", "Kalkan-RS");
        res.compile().expect("ícone do kalkan-rs.exe");
    }
}
