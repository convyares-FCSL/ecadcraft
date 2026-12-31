//! Whether the program was built with OPC UA, and what it keeps for that on this computer.

#[cfg(not(feature = "opcua"))]
#[test]
fn a_program_without_the_feature_has_no_way_to_an_opc_ua_server() {
    assert!(ecad_desktop::opcua::way().is_none());
}

#[cfg(feature = "opcua")]
mod built_in {
    use ecad_app::plc_link::way::OpcUaWay;
    use ecad_desktop::opcua::keep::{Folder, Way};
    use ecad_opcua::Keeper as _;
    use ecad_plc_link::access::{Access, Login, Security, ServerCertificate};
    use ecad_plc_link::plc::Trouble;

    fn server(name: &str, sha256: u8) -> ServerCertificate {
        ServerCertificate { name: name.into(), made_by: None, valid_to: None, fingerprint: [1; 20], sha256: [sha256; 32] }
    }

    #[test]
    fn the_certificate_is_made_once_and_the_key_is_this_persons_alone() {
        let folder = tempfile::tempdir().unwrap();
        let way = || Way::in_folder(Folder::at(folder.path().join("opc-ua")));
        let own = way().own_certificate().unwrap();
        assert!(own.name.starts_with("ECADCraft on ") && !own.der.is_empty());
        assert_eq!(way().own_certificate().unwrap(), own, "the same after a restart");
        let key = folder.path().join("opc-ua").join("ecadcraft-key.pem");
        assert!(std::fs::read_to_string(&key).unwrap().starts_with("-----BEGIN PRIVATE KEY-----"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let rights = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!((rights(&key), rights(key.parent().unwrap())), (0o600, 0o700));
        }
        // One that is broken is made anew.
        std::fs::write(&key, "nothing").unwrap();
        assert_ne!(way().own_certificate().unwrap(), own);
    }

    #[test]
    fn a_server_stays_trusted_and_its_name_can_add_no_line() {
        let folder = tempfile::tempdir().unwrap();
        let way = || Way::in_folder(Folder::at(folder.path()));
        let evil = format!("PLC\n{}", "09".repeat(32));
        way().trust(&server(&evil, 7)).unwrap();
        way().trust(&server("PLC 2", 8)).unwrap();
        way().trust(&server("PLC 2", 8)).unwrap();
        let kept = ecad_desktop::opcua::keep::Kept::of(Folder::at(folder.path()));
        assert_eq!([7, 8, 9].map(|of| kept.is_trusted(&[of; 32])), [true, true, false]);
        assert_eq!(std::fs::read_to_string(folder.path().join("trusted-servers.txt")).unwrap().lines().count(), 2);
    }

    #[test]
    fn without_a_folder_it_says_why() {
        let nowhere = Way::in_folder(Folder::of_person(|_| None));
        assert!(nowhere.own_certificate().is_err() && nowhere.trust(&server("PLC", 7)).is_err());
        let access = Access::new(Security::Open, Login::Nobody, None).unwrap();
        let other = nowhere.driver(access).look("10.0.0.1.1.1:851".parse().unwrap()).err();
        assert!(matches!(other, Some(Trouble::NoRoute(_))));
    }

    #[test]
    fn it_stays_on_this_computer_unless_a_folder_is_named() {
        let named = |of: &'static str| move |name: &str| (name == of).then(|| std::env::temp_dir().join("ecad-opcua-named").into_os_string());
        let folder = |var: &'static str| Folder::of_person(named(var)).path().map(std::path::Path::to_path_buf);
        let base = std::env::temp_dir().join("ecad-opcua-named");
        assert_eq!(folder("ECAD_SETTINGS_DIR"), Some(base.join("opc-ua")));
        #[cfg(windows)]
        assert_eq!(folder("LOCALAPPDATA"), Some(base.join("ECAD").join("opc-ua")));
        #[cfg(not(windows))]
        assert_eq!(folder("XDG_CONFIG_HOME"), Some(base.join("ecad").join("opc-ua")));
    }
}
