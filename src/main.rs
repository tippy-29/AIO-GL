#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod categories;
mod discovery;
mod navigation;
mod overrides;
mod pages;
mod platforms;
mod settings;
mod steam_handoff;
mod theme;

fn main() -> eframe::Result<()> {
    if std::env::args().any(|arg| arg == "--diagnose-steam-tools") {
        let mut tools: Vec<_> = discovery::steam_types::installed_tools()
            .into_iter()
            .collect();
        tools.sort();
        println!("Confirmed Steam tool IDs: {}", tools.join(", "));
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--diagnose-artwork") {
        match discovery::cache::path().and_then(|p| discovery::cache::load(&p).ok()) {
            Some(library) => pages::artwork::diagnose(&library),
            None => eprintln!("Library cache could not be loaded."),
        }
        return Ok(());
    }
    if std::env::args().any(|arg| arg == "--diagnose-epic") {
        use crate::platforms::Platform;
        println!(
            "Epic launcher availability: {:?}",
            crate::platforms::epic::Epic.availability()
        );
        match crate::platforms::epic::Epic.discover() {
            Some(result) => {
                println!("Epic discovery: {:?}", result.outcome);
                for warning in result.warnings {
                    println!("{warning}");
                }
                for game in result.observations {
                    println!(
                        "{} | {} | {:?} | {:?}",
                        game.title, game.key.external_id, game.status, game.path
                    );
                }
            }
            None => println!("Epic discovery is supported on Windows only."),
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([800.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native(
        "AIO GL",
        options,
        Box::new(|cc| Ok(Box::new(app::Launcher::new(cc)))),
    )
}
