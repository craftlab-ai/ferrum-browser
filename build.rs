fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/craftlab.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/craftlab.ico");
        res.set("ProductName", "Ferrum Browser");
        res.set("FileDescription", "Ferrum Browser — CraftLab Edition");
        res.set("CompanyName", "CraftLab AI");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Falha ao embutir recurso Win32: {err}");
        }
    }
}
