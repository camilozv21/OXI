// Incrusta el ícono de Oxi en los .exe de Windows.
fn main() {
    println!("cargo:rerun-if-changed=recursos/oxi.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("recursos/oxi.ico");
        res.set("ProductName", "Oxi");
        res.set("FileDescription", "Oxi · Notas de reuniones");
        if let Err(e) = res.compile() {
            println!("cargo:warning=No se pudo incrustar el ícono: {e}");
        }
    }
}
