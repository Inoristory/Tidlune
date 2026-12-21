#![windows_subsystem = "windows"]

mod app;
mod backup;
mod center;
mod dialog;
mod domain;
mod fence;
mod i18n;
mod keep;
mod layered;
mod mail;
mod message;
mod perf;
mod prefs;
mod prompt;
mod render;
mod report;
mod rules;
mod search;
mod seaside;
mod settings;
mod shell;
mod store;
mod tray;
mod trial;
mod undo;
mod uninstall;
mod update;
mod visibility;
mod whatsnew;
mod win;
mod studio;

fn main() {
    unsafe { std::env::remove_var("ELECTRON_RUN_AS_NODE") };
    let arg = std::env::args().nth(1);
    if matches!(arg.as_deref(), Some("--preview" | "--summary" | "--summary-default")) {
        return trial::inspect(arg.as_deref() != Some("--preview"), arg.as_deref() == Some("--summary-default"));
    }
    app::run();
}
