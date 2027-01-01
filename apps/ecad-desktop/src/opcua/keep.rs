//! What is kept for OPC UA on this computer, and the way that uses it.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ecad_app::plc_link::way::{OpcUaWay, OwnCertificate};
use ecad_opcua::{Identity, Keeper, OpcUaDriver};
use ecad_plc_link::access::{Access, NotKept, ServerCertificate};
use ecad_plc_link::plc::PlcDriver;

use crate::host::keep_private;

const FOLDER: &str = "opc-ua";
const CERTIFICATE: &str = "ecadcraft.der";
const KEY: &str = "ecadcraft-key.pem";
const TRUSTED: &str = "trusted-servers.txt";
/// The largest file that is read.
const LARGEST: u64 = 1 << 20;

/// The folder with ECADCraft's certificate, its key and the servers that are trusted.
///
/// # Semantics
/// - Its files are this person's alone: on Linux by their rights, on Windows as the folder is within the person's own.
/// - Each trusted server is a line: the SHA-256 of its certificate, and its name for whoever reads the file.
/// - The certificate and the key are made together, when the first server asks for them. A pair that can't be used, or whose time is over, is made anew,
///   and has to be trusted anew in the PLC.
pub struct Folder {
    /// `None`: the person has none, so nothing is kept.
    at: Option<PathBuf>,
    /// Held while something is made or added, so that two that ask at once get the same.
    works: Mutex<()>,
}

impl Folder {
    pub fn at(folder: impl Into<PathBuf>) -> Folder {
        Folder { at: Some(folder.into()), works: Mutex::new(()) }
    }

    /// The folder of this person, by the environment `var`. On Windows it is that of this computer, not the one that goes with the person to others, as
    /// the key is that of ECADCraft here.
    pub fn of_person(var: impl Fn(&str) -> Option<OsString>) -> Folder {
        let here = if cfg!(windows) {
            var("LOCALAPPDATA").filter(|folder| !folder.is_empty()).map(|folder| PathBuf::from(folder).join("ECAD"))
        } else {
            None
        };
        // A folder that was named for the settings counts first, as for these.
        let named = var(ecad_engine::cables::views::SETTINGS_ENV).is_some_and(|folder| !folder.is_empty());
        let settings = ecad_engine::cables::views::Settings::for_user(var).dir().map(PathBuf::from);
        let folder = here.filter(|_| !named).or(settings);
        Folder { at: folder.map(|folder| folder.join(FOLDER)), works: Mutex::new(()) }
    }

    /// Where it is.
    pub fn path(&self) -> Option<&std::path::Path> {
        self.at.as_deref()
    }

    fn file(&self, name: &str) -> Result<PathBuf, NotKept> {
        self.at.as_ref().map(|folder| folder.join(name)).ok_or_else(|| NotKept("there is no folder for the settings of this person".to_owned()))
    }

    /// What a file holds. `None`: there is none.
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, NotKept> {
        let file = self.file(name)?;
        let said = |why: std::io::Error| NotKept(format!("{}: {why}", file.display()));
        match std::fs::metadata(&file) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(why) => return Err(said(why)),
            Ok(of) if of.len() > LARGEST => return Err(NotKept(format!("{}: too large", file.display()))),
            Ok(_) => {}
        }
        std::fs::read(&file).map(Some).map_err(said)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), NotKept> {
        let file = self.file(name)?;
        keep_private(&file, bytes).map_err(|why| NotKept(format!("{}: {why}", file.display())))
    }

    fn identity(&self) -> Result<Identity, NotKept> {
        let _works = self.works.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(certificate), Some(key)) = (self.read(CERTIFICATE)?, self.read(KEY)?)
            && let Some(kept) = Identity::read(&certificate, &key)
        {
            return Ok(kept);
        }
        let made = Identity::make(&computer()).ok_or_else(|| NotKept("a new one could not be made".to_owned()))?;
        let (Some(certificate), Some(key)) = (made.certificate(), made.key()) else {
            return Err(NotKept("a new one could not be written".to_owned()));
        };
        self.write(KEY, key.as_bytes())?;
        self.write(CERTIFICATE, &certificate)?;
        Ok(made)
    }

    fn trusted(&self) -> Result<String, NotKept> {
        Ok(self.read(TRUSTED)?.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default())
    }

    fn is_trusted(&self, sha256: &[u8; 32]) -> bool {
        let wanted = hex(sha256);
        // One that can't be read trusts nobody.
        self.trusted().is_ok_and(|all| all.lines().any(|line| line.split_whitespace().next() == Some(wanted.as_str())))
    }

    fn trust(&self, shown: &ServerCertificate) -> Result<(), NotKept> {
        let _works = self.works.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_trusted(&shown.sha256) {
            return Ok(());
        }
        let mut all = self.trusted()?;
        if !all.is_empty() && !all.ends_with('\n') {
            all.push('\n');
        }
        // The server chose its name: it stays in its line.
        let name: String = shown.name.chars().filter(|c| !c.is_control()).collect();
        all.push_str(&format!("{} {name}\n", hex(&shown.sha256)));
        self.write(TRUSTED, all.as_bytes())
    }
}

fn hex(of: &[u8]) -> String {
    of.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What this computer is called, for the name in the certificate.
fn computer() -> String {
    let named = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).ok();
    let linux = || std::fs::read_to_string("/etc/hostname").ok();
    let name = named.or_else(linux).map(|name| name.trim().to_owned()).filter(|name| !name.is_empty());
    name.unwrap_or_else(|| "this-computer".to_owned())
}

/// Hands what is in the folder to a connection.
pub struct Kept(Arc<Folder>);

impl Kept {
    pub fn of(folder: Folder) -> Kept {
        Kept(Arc::new(folder))
    }
}

impl Keeper for Kept {
    fn identity(&self) -> Result<Identity, NotKept> {
        self.0.identity()
    }

    fn is_trusted(&self, sha256: &[u8; 32]) -> bool {
        self.0.is_trusted(sha256)
    }
}

/// The way to OPC UA servers, with what is kept in a folder.
pub struct Way(Arc<Folder>);

impl Way {
    pub fn in_folder(folder: Folder) -> Way {
        Way(Arc::new(folder))
    }
}

impl OpcUaWay for Way {
    fn driver(&self, access: Access) -> Box<dyn PlcDriver> {
        Box::new(OpcUaDriver::new(access, Arc::new(Kept(Arc::clone(&self.0)))))
    }

    fn here(&self) -> Option<String> {
        ecad_opcua::here()
    }

    fn own_certificate(&self) -> Result<OwnCertificate, NotKept> {
        let own = self.0.identity()?;
        let der = own.certificate().ok_or_else(|| NotKept("it could not be written".to_owned()))?;
        Ok(OwnCertificate { name: own.name().to_owned(), der })
    }

    fn trust(&self, shown: &ServerCertificate) -> Result<(), NotKept> {
        self.0.trust(shown)
    }
}
