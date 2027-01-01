//! Who may talk to whom: the protection of a connection, the login, and the trust on both sides.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;

use ecad_plc_link::access::{Login, Security};
use ecad_plc_link::plc::{PlcDriver, PlcState, Trouble};

use super::server::{Door, Kept, PASSWORD, Plc, Set, at, driver, open, user};

#[test]
fn an_open_connection_needs_nothing_and_shows_no_certificate() {
    let plc = Plc::new();
    let _server = plc.start(Set::default());
    let kept = Arc::new(Kept::default());
    let mut open = driver(Security::Open, Login::Nobody, &kept);
    assert_eq!(open.look(plc.at()).unwrap().state(), Ok(PlcState::Running));
    assert_eq!(kept.asked.load(SeqCst), 0);
}

/// As a person goes through it: the server is not known, is trusted, does not know ECADCraft, and is told to trust it.
#[test]
fn a_server_is_trusted_by_a_person_first_and_then_trusts_ecadcraft() {
    let plc = Plc::new();
    let _server = plc.start(Set::default());
    let kept = Arc::new(Kept::default());
    for security in [Security::SignedAndEncrypted, Security::Signed] {
        let Some(Trouble::UnknownServer(shown)) = driver(security, Login::Nobody, &kept).look(plc.at()).err() else { panic!("it is asked") };
        assert_eq!((shown.name.as_str(), &shown.made_by), ("PLC_1 OPC UA Server", &None));
        assert!(shown.valid_to.is_some() && shown.fingerprint != [0; 20]);
    }
    assert_eq!(kept.asked.load(SeqCst), 0, "nothing of ECADCraft was shown to it");
    // That another server is trusted is no help.
    kept.trusted.lock().unwrap().push([7; 32]);
    let mut sealed = driver(Security::SignedAndEncrypted, Login::Nobody, &kept);
    let Some(Trouble::UnknownServer(shown)) = sealed.look(plc.at()).err() else { panic!("it is asked") };

    kept.trusted.lock().unwrap().push(shown.sha256);
    assert_eq!(sealed.look(plc.at()).err(), Some(Trouble::NotTrustedThere));
    let rejected = plc.trust_the_rejected();
    assert!(rejected.len() == 1 && rejected[0].contains("WORKSHOP-PC"), "{rejected:?}");
    assert_eq!(sealed.look(plc.at()).unwrap().state(), Ok(PlcState::Running));
    assert_eq!(driver(Security::Signed, Login::Nobody, &kept).look(plc.at()).unwrap().state(), Ok(PlcState::Running));

    kept.fails.store(true, SeqCst);
    assert_eq!(sealed.look(plc.at()).err(), Some(Trouble::NoCertificate("the folder is full".into())));
}

#[test]
fn a_password_opens_and_never_goes_over_as_it_is_typed() {
    let plc = Plc::new();
    let _server = plc.start(Set { trusts_clients: true, ..Set::default() });
    let (door, port) = Door::to(plc.port);
    let kept = Arc::new(Kept::default());
    let Some(Trouble::UnknownServer(shown)) = driver(Security::Signed, Login::Nobody, &kept).look(at(port)).err() else { panic!("it is asked") };
    kept.trusted.lock().unwrap().push(shown.sha256);
    let look = |password: &str| driver(Security::SignedAndEncrypted, user(password), &kept).look(at(port)).map(|mut plc| plc.state());
    assert_eq!(look(PASSWORD).ok(), Some(Ok(PlcState::Running)));
    assert_eq!(look("wrong").err(), Some(Trouble::LoginRefused));
    assert!(!door.saw_password.load(SeqCst));
}

/// A server on this computer is known by its greeting. What is no server, or says nothing, is not taken for one.
#[test]
fn a_server_on_this_computer_is_known_by_its_greeting() {
    let plc = Plc::new();
    let url = format!("opc.tcp://localhost:{}", plc.port);
    assert!(!ecad_opcua::greets(plc.port, &url), "nothing is there yet");
    let server = plc.start(Set::default());
    assert!(ecad_opcua::greets(plc.port, &url));
    drop(server);
    let silent = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let began = std::time::Instant::now();
    assert!(!ecad_opcua::greets(silent.local_addr().unwrap().port(), &url) && began.elapsed().as_secs() < 5);
}

/// As TwinCAT's server is once it is set up.
#[test]
fn a_server_that_wants_a_login_says_so() {
    let plc = Plc::new();
    let _server = plc.start(Set { trusts_clients: true, wants_login: true, ..Set::default() });
    let kept = Arc::new(Kept::default());
    let look = |login: Login| driver(Security::SignedAndEncrypted, login, &kept).look(plc.at()).map(|mut plc| plc.state());
    let Some(Trouble::UnknownServer(shown)) = look(user(PASSWORD)).err() else { panic!("it is asked") };
    kept.trusted.lock().unwrap().push(shown.sha256);
    assert_eq!(look(Login::Nobody).err(), Some(Trouble::WantsLogin));
    assert!(Trouble::WantsLogin.needs_a_person(), "it is not tried again by itself");
    assert_eq!(look(user(PASSWORD)).ok(), Some(Ok(PlcState::Running)));
}

#[test]
fn a_server_without_that_protection_says_what_it_has() {
    let plc = Plc::new();
    let _server = plc.start(Set { only_open: true, ..Set::default() });
    let asked = driver(Security::SignedAndEncrypted, Login::Nobody, &Arc::default()).look(plc.at()).err();
    assert_eq!(asked, Some(Trouble::NotOffered { wanted: Security::SignedAndEncrypted, offers: vec![Security::Open] }));
    assert!(matches!(open().look("10.0.0.1.1.1:851".parse().unwrap()).err(), Some(Trouble::NoRoute(_))));
}
