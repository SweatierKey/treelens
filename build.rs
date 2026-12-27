fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "TreeLens");
        res.set(
            "FileDescription",
            "TreeLens — Fast, Open-Source Disk Space Analyzer (GPL-3.0)",
        );
        res.set("LegalCopyright", "GPL-3.0-only — TreeLens Contributors");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon/resources: {e}");
        }
    }
}
