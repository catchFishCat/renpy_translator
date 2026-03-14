fn main() {
    #[cfg(windows)]
    {
        let icon_path = std::path::PathBuf::from("icons/icon.ico");
        if icon_path.exists() {
            tauri_build::build();
        } else {
            println!("cargo:warning=No icon found, skipping Windows resource compilation");
        }
    }
    #[cfg(not(windows))]
    {
        tauri_build::build();
    }
}
