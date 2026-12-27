//! The folder for new projects, the banner that names it, and the usage text: platform-neutral words
//! and one product name.

use ecad_desktop::folder::{BANNER, default_folder};
use ecad_desktop::{Invocation, USAGE, parse_args};

#[test]
fn new_projects_go_in_an_ecadcraft_folder_and_the_words_are_neutral() {
    let folder = default_folder();
    assert_eq!(std::path::Path::new(&folder).file_name().unwrap(), "ECADCraft", "{folder}");
    assert!(BANNER.contains("ECADCraft"));
    assert!(!BANNER.contains("Linux"), "platform-neutral: {BANNER}");
    assert!(!USAGE.contains("Linux"), "platform-neutral: {USAGE}");
    for text in [BANNER, USAGE] {
        assert!(text.contains("ECAD") && !text.to_lowercase().contains("experiment"), "one product name: {text}");
    }
    assert_eq!(ecad_desktop::host::host().default_folder, folder);
}

#[test]
fn control_flag_parses_and_writes_nothing() {
    let ok = parse_args(["--control", "47823"].map(std::ffi::OsString::from)).unwrap();
    assert_eq!(ok, Invocation::Run { snapshots: None, project: None, control: Some(47823) });
    for bad in [&["--control"][..], &["--control", "x"][..], &["--control", "70000"][..], &["--control", "80"][..]] {
        assert!(parse_args(bad.iter().map(std::ffi::OsString::from)).is_err(), "{bad:?}");
    }
    assert!(USAGE.contains("--control"));
}

/// The command line never panics on odd arguments, and hands a `~` snapshots folder over as typed.
#[test]
fn odd_arguments_never_panic_and_a_tilde_folder_is_kept_as_typed() {
    use std::ffi::OsString;
    for args in [vec!["-"], vec!["--"], vec!["--snapshots", "--help"], vec!["--snapshots="], vec![""], vec!["", ""]] {
        let _ = parse_args(args.into_iter().map(OsString::from).collect::<Vec<_>>());
    }
    for typed in ["~/snaps", r"~\snaps2"] {
        let Ok(Invocation::Run { snapshots, .. }) = parse_args(vec![OsString::from("--snapshots"), OsString::from(typed)]) else { panic!("{typed}") };
        assert_eq!(snapshots, Some(std::path::PathBuf::from(typed)));
    }
}

/// Home's pictures are of a person's own projects: nobody else on the computer reads them.
#[test]
fn a_file_kept_private_is_for_this_person_only_and_is_replaced_whole() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings").join("pictures").join("a.png");
    let keep = ecad_desktop::host::host().keep_private;
    // What a session that stopped half way left there.
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path.with_extension("part"), "half").unwrap();
    for text in ["first", "second"] {
        keep(&path, text.as_bytes()).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        assert_eq!(std::fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "nothing left beside it");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&path), mode(path.parent().unwrap())), (0o600, 0o700));
    }
}

/// The samples lie beside the program, or in the checkout it was built in.
#[test]
fn the_samples_are_found_beside_the_program_or_in_its_checkout() {
    let dir = tempfile::tempdir().unwrap();
    let program = dir.path().join("target").join("release").join("ecad-desktop");
    let folder = |of: &std::path::Path| {
        let samples = of.join("samples");
        std::fs::create_dir_all(&samples).unwrap();
        std::fs::write(samples.join(ecad_engine::samples::LIST), "{}").unwrap();
        samples
    };
    let found = || ecad_desktop::host::samples_of(&program);
    // A folder of that name with no list in it is somebody else's.
    std::fs::create_dir_all(dir.path().join("samples")).unwrap();
    assert_eq!(found(), None);
    let checkout = folder(dir.path());
    assert_eq!(found(), Some(checkout));
    let beside = folder(program.parent().unwrap());
    assert_eq!(found(), Some(beside));
}
