// Ajoute l'icône et les informations de version au .exe.
// Seulement quand on compile sous Windows pour Windows : une vérification croisée
// depuis Linux (cargo check --target …-windows-msvc) n'a pas de compilateur de ressources.
fn main() {
    println!("cargo:rerun-if-changed=assets/notch.ico");
    println!("cargo:rerun-if-changed=build.rs");

    let target_is_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if !(target_is_windows && cfg!(windows)) {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/notch.ico")
        .set("FileDescription", "Notch, pastille dynamique pour Windows")
        .set("ProductName", "Notch")
        .set("OriginalFilename", "notch.exe")
        .set_language(0x040c);
    if let Err(e) = res.compile() {
        panic!("compilation des ressources Windows impossible : {e}");
    }
}
