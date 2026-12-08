#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    #[cfg(debug_assertions)]
    if std::env::args().any(|arg| arg == "--export-bindings") {
        if let Err(err) = runa_desktop_lib::export_bindings_to_default_path() {
            eprintln!("export bindings échoué: {err}");
            std::process::exit(1);
        }
        return;
    }

    runa_desktop_lib::run();
}
