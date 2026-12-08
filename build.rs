//! On Windows, put the icon and version details into the program file, so Explorer, the
//! Start menu and the task bar show them. Other systems take the icon from the window
//! (and from the .desktop file on Linux or the .app bundle on macOS).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico")
        .set("ProductName", "Mandelbrot Studio")
        .set("FileDescription", "Mandelbrot Studio – esploratore dell'insieme di Mandelbrot")
        .set("LegalCopyright", "GNU GPL v3 o successiva");
    // A missing resource compiler must not stop the build: the program works without it,
    // only Explorer then shows a generic icon.
    if let Err(e) = res.compile() {
        println!("cargo:warning=Icona di Windows non inserita nel programma: {e}");
    }
}
