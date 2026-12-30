//! What a caller sees of TwinCAT on this computer. No PLC is talked to.

use twincat_ads::{NotFound, TwinCat};

#[test]
#[cfg(not(windows))]
fn there_is_no_twincat_but_on_windows() {
    assert_eq!(TwinCat::find().err(), Some(NotFound::NotWindows));
}

/// Asks only the router of this computer, which tells the same address each time.
#[test]
#[cfg(windows)]
#[ignore = "needs a TwinCAT that runs on this computer"]
fn the_router_tells_the_address_of_this_computer() {
    let twincat = match TwinCat::find() {
        Ok(twincat) => twincat,
        Err(missing @ (NotFound::NotWindows | NotFound::NoEntry(_) | NotFound::NoLibrary(_))) => return eprintln!("NOT RUN: {missing}"),
    };
    let limit = std::time::Duration::from_secs(2);
    let own = twincat.local_net_id(limit).unwrap();
    assert_ne!(own, [0; 6]);
    assert_eq!(twincat.local_net_id(limit), Ok(own));
}
