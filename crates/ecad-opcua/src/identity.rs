//! The certificate by which a server knows ECADCraft on this computer, with its key, and what a person is told of the certificate of a server.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{Datelike, Utc};
use ecad_plc_link::access::ServerCertificate;
use opcua::crypto::{PrivateKey, X509, X509Data};
use opcua::types::ApplicationDescription;
use x509_cert::Certificate;
use x509_cert::der::{Decode, SliceReader};
use x509_cert::name::Name;

use crate::own_thread::apart;

/// How long a certificate is valid, and how strong its key is: what Basic256Sha256 takes.
const DAYS: u32 = 3650;
const KEY_BITS: u32 = 2048;
/// What its name begins with, before the name of the computer.
const BEGINS: &str = "ECADCraft on ";
/// The most of a name in a certificate that is shown.
const LONGEST: usize = 100;

/// ECADCraft's own certificate and its key.
#[derive(Clone)]
pub struct Identity {
    certificate: X509,
    key: PrivateKey,
    name: String,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity").field("name", &self.name).finish_non_exhaustive()
    }
}

impl Identity {
    /// A new one for the computer of that name. It takes a while. `None`: it could not be made.
    pub fn make(computer: &str) -> Option<Identity> {
        let computer: String = computer.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '-' }).collect();
        let name = format!("{BEGINS}{computer}");
        let (certificate, key) = apart({
            let name = name.clone();
            move || {
                let uri = uri_of(&name);
                let about =
                    ApplicationDescription { application_uri: uri.as_str().into(), application_name: name.as_str().into(), ..Default::default() };
                let mut data = X509Data::from(about);
                // The library would fill in a country, a town and the addresses of the computer.
                (data.country, data.state, data.organizational_unit) = Default::default();
                data.organization = "ECADCraft".to_owned();
                data.alt_host_names = X509Data::alt_host_names(&uri, Some(vec![computer]), false, false, false);
                (data.key_size, data.certificate_duration_days) = (KEY_BITS, DAYS);
                X509::cert_and_pkey(&data)
            }
        })?
        .ok()?;
        Some(Identity { certificate, key, name })
    }

    /// The one that was kept. `None`: it is none, or its time is over.
    pub fn read(certificate: &[u8], key: &[u8]) -> Option<Identity> {
        let (certificate, key) = (certificate.to_vec(), key.to_vec());
        apart(move || {
            let (certificate, key) = (X509::from_der(&certificate).ok()?, PrivateKey::from_pem(&key).ok()?);
            certificate.is_time_valid(&Utc::now()).ok()?;
            let name = without_cn(&certificate.common_name().ok()?);
            Some(Identity { certificate, key, name })
        })?
    }

    /// The name that a server lists it by.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The certificate as a file has it (DER).
    pub fn certificate(&self) -> Option<Vec<u8>> {
        self.certificate.to_der().ok()
    }

    /// The key as a file has it (PEM). It is this person's alone.
    pub fn key(&self) -> Option<String> {
        let der = self.key.to_der().ok()?;
        let text = STANDARD.encode(der.as_bytes());
        let mut pem = "-----BEGIN PRIVATE KEY-----\n".to_owned();
        for line in text.as_bytes().chunks(64) {
            pem.push_str(&String::from_utf8_lossy(line));
            pem.push('\n');
        }
        pem.push_str("-----END PRIVATE KEY-----\n");
        Some(pem)
    }

    pub(crate) fn uri(&self) -> String {
        uri_of(&self.name)
    }

    pub(crate) fn pair(&self) -> (X509, PrivateKey) {
        (self.certificate.clone(), self.key.clone())
    }
}

/// What the program is known by to a server. A certificate has the same.
fn uri_of(name: &str) -> String {
    format!("urn:{}:ECADCraft", name.strip_prefix(BEGINS).unwrap_or(name))
}

/// What a person is told of the certificate of a server.
pub(crate) fn shown(of: &X509) -> ServerCertificate {
    let mut fingerprint = [0; 20];
    let thumbprint = of.thumbprint();
    fingerprint.iter_mut().zip(thumbprint.value()).for_each(|(to, from)| *to = *from);
    ServerCertificate {
        name: of.common_name().map(|name| without_cn(&name)).unwrap_or_else(|_| shortened(&of.subject_name())),
        made_by: made_by(of),
        valid_to: of.not_after().ok().map(|day| (day.year(), day.month(), day.day())),
        fingerprint,
        sha256: of.sha256_fingerprint(),
    }
}

/// Who made it. `None`: whoever has it.
fn made_by(of: &X509) -> Option<String> {
    let der = of.to_der().ok()?;
    let certificate = Certificate::decode(&mut SliceReader::new(&der).ok()?).ok()?;
    let (issuer, subject) = (certificate.tbs_certificate().issuer(), certificate.tbs_certificate().subject());
    (issuer != subject).then(|| name_in(issuer))
}

/// The name in it, or all it says where it has none.
fn name_in(of: &Name) -> String {
    let parts = of.iter().map(ToString::to_string).find(|part| part.starts_with("CN="));
    parts.map_or_else(|| shortened(&of.to_string()), |part| without_cn(&part))
}

fn without_cn(name: &str) -> String {
    shortened(name.strip_prefix("CN=").unwrap_or(name))
}

/// Whoever made a certificate chose the text in it: no control characters, and not endless.
fn shortened(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(LONGEST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_same_after_it_was_kept() {
        let made = Identity::make("WORK SHOP,PC").unwrap();
        assert_eq!((made.name(), made.uri().as_str()), ("ECADCraft on WORK-SHOP-PC", "urn:WORK-SHOP-PC:ECADCraft"));
        let (certificate, key) = (made.certificate().unwrap(), made.key().unwrap());
        let read = Identity::read(&certificate, key.as_bytes()).unwrap();
        assert_eq!((read.name(), read.certificate().unwrap(), read.key().unwrap()), (made.name(), certificate.clone(), key.clone()));
        assert!(read.pair().0.is_application_uri_valid(&read.uri()).is_ok());
        assert!(!format!("{read:?}").contains(key.lines().nth(1).unwrap()));
        for (certificate, key) in [(&certificate[..], &b"nothing"[..]), (&b"nothing"[..], key.as_bytes()), (&certificate[..40], key.as_bytes())] {
            assert!(Identity::read(certificate, key).is_none());
        }
        let shown = shown(&made.pair().0);
        assert_eq!((shown.name.as_str(), &shown.made_by), ("ECADCraft on WORK-SHOP-PC", &None));
        assert!(shown.valid_to.is_some_and(|(year, ..)| year >= 2035) && shown.fingerprint != [0; 20]);
    }
}
