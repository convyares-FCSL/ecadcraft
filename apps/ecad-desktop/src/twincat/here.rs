//! What a route in a PLC needs to know of this computer, and the runtimes that are set up on it.
//!
//! # Semantics
//! - It only reads: the name of the computer and its addresses from the system, its AMS NetId from the router of TwinCAT, and the NetId of each
//!   runtime from the settings file in the runtime's own folder. No PLC and no runtime is asked, nothing is sent and nothing is written.
//! - What can't be read is left out. A runtime is listed whether it runs or not.

use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ecad_app::simulation::plc_link::way::{Runtime, ThisComputer};
use ecad_plc_link::plc::Trouble;
use twincat_ads::{Fault, TwinCat};

/// How long the router may take to tell the NetId.
const LIMIT: Duration = Duration::from_secs(2);
/// The largest settings file that is read.
const LARGEST: u64 = 1 << 20;
/// An address that belongs to nobody: the system says which of its own it would go out from, and sends nothing.
const NOWHERE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 9);

/// What is known of this computer.
pub(super) fn here() -> ThisComputer {
    let name = std::env::var("COMPUTERNAME").ok().filter(|name| !name.is_empty());
    let runtimes = std::env::var_os("ProgramData").map(PathBuf::from).filter(|folder| folder.is_absolute());
    ThisComputer {
        ips: name.as_deref().map(ips).unwrap_or_default(),
        name,
        net_id: net_id(),
        runtimes: runtimes.map(|folder| runtimes_in(&folder.join("Beckhoff").join("TwinCAT").join("3.1").join("Runtimes"))).unwrap_or_default(),
    }
}

fn net_id() -> Result<[u8; 6], Trouble> {
    let twincat = TwinCat::find().map_err(|missing| Trouble::NotInstalled { looked_for: missing.to_string() })?;
    twincat.local_net_id(LIMIT).map_err(|fault| match fault {
        Fault::NoRouter | Fault::TimedOut => Trouble::NotStarted,
        Fault::NoMachine
        | Fault::NoPort
        | Fault::NoSuchName(_)
        | Fault::Restarted
        | Fault::OtherSize { .. }
        | Fault::Number { .. }
        | Fault::NotUnderstood(_)
        | Fault::TooLarge => Trouble::NotUnderstood(fault.to_string()),
    })
}

/// The addresses of the computer called `name`, that of its usual way out first.
fn ips(name: &str) -> Vec<[u8; 4]> {
    let of = |ip: IpAddr| match ip {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        IpAddr::V4(_) | IpAddr::V6(_) => None,
    };
    let way_out = || {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect(NOWHERE).ok()?;
        of(socket.local_addr().ok()?.ip())
    };
    let own = (name, 0).to_socket_addrs().into_iter().flatten().filter_map(|address| of(address.ip()));
    let mut all: Vec<[u8; 4]> = Vec::new();
    for ip in way_out().into_iter().chain(own).map(|ip| ip.octets()) {
        if !all.contains(&ip) {
            all.push(ip);
        }
    }
    all
}

/// The runtimes that have a folder of their own in `folder`, by name.
fn runtimes_in(folder: &Path) -> Vec<Runtime> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let runtime = |folder: PathBuf| {
        let settings = folder.join("3.1").join("TcRegistry.xml");
        if std::fs::metadata(&settings).ok()?.len() > LARGEST {
            return None;
        }
        let net_id = net_id_in(&std::fs::read_to_string(settings).ok()?)?;
        Some(Runtime { name: folder.file_name()?.to_string_lossy().into_owned(), net_id })
    };
    let mut all: Vec<Runtime> = entries.filter_map(Result::ok).filter_map(|entry| runtime(entry.path())).collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// The NetId in the settings of a runtime: `<Value Name="AmsNetId" Type="BIN">0A0000010101</Value>`.
fn net_id_in(settings: &str) -> Option<[u8; 6]> {
    let (_, after) = settings.split_once("Name=\"AmsNetId\"")?;
    let (_, after) = after.split_once('>')?;
    let digits = after.split_once('<')?.0.trim();
    if digits.len() != 12 || !digits.is_ascii() {
        return None;
    }
    let mut id = [0; 6];
    for (at, part) in id.iter_mut().enumerate() {
        *part = u8::from_str_radix(digits.get(2 * at..2 * at + 2)?, 16).ok()?;
    }
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS: &str = r#"<Key Name="System">
        <Value Name="RunAsDevice" Type="DW">1</Value>
        <Value Name="AmsNetId" Type="BIN">0A0000010101</Value>
        <Value Name="DefaultTransportAmsNetId" Type="BIN">0A0000020101</Value>"#;

    #[test]
    fn a_runtime_is_listed_with_the_net_id_of_its_settings_and_one_without_is_not() {
        assert_eq!(net_id_in(SETTINGS), Some([10, 0, 0, 1, 1, 1]));
        for broken in [
            "",
            "<Value Name=\"AmsNetId\" Type=\"BIN\">",
            &SETTINGS.replace("0A0000010101", "0A00"),
            &SETTINGS.replace("0A0000010101", "0A00000101ü"),
        ] {
            assert_eq!(net_id_in(broken), None, "{broken}");
        }
        let folder = tempfile::tempdir().unwrap();
        for (name, settings) in [("Second", Some(SETTINGS)), ("First", Some(SETTINGS)), ("Empty", None)] {
            let own = folder.path().join(name).join("3.1");
            std::fs::create_dir_all(&own).unwrap();
            if let Some(settings) = settings {
                std::fs::write(own.join("TcRegistry.xml"), settings).unwrap();
            }
        }
        let names: Vec<String> = runtimes_in(folder.path()).into_iter().map(|runtime| runtime.name).collect();
        assert_eq!(names, ["First", "Second"]);
        assert!(runtimes_in(&folder.path().join("none")).is_empty());
    }
}
