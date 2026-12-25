//! The desktop program gives the app the system's own file pickers, so Open, Save As and every path field go
//! through the system's dialogs and the typed paths of headless runs never come back on the desktop.

#[test]
fn the_desktop_installs_the_systems_file_pickers() {
    ecad_engine::install();
    let mut app = ecad_app::shell::app::App::new(None).unwrap();
    assert!(app.typed_paths(), "without the program, paths are typed (headless runs and agents)");
    let _panels = ecad_desktop::host::install_pickers(&mut app, craft_host::Wake::none());
    assert!(app.can_pick(), "the desktop shows the system's dialogs");
    assert!(!app.typed_paths(), "no typed paths on the desktop");
}
