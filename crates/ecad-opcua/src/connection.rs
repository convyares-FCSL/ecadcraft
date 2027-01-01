//! The driver, and one connection to a server.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ecad_plc_link::access::{Access, Login, NotKept, Security, ServerCertificate};
use ecad_plc_link::address::{Address, Approved, OpcUaAddress};
use ecad_plc_link::plc::{Assignment, Channel, PlcConnection, PlcDriver, PlcReader, PlcState, Trouble, Variable};
use ecad_plc_link::value::{Value, ValueType};
use opcua::client::{Client, ClientBuilder, IdentityToken, Session};
use opcua::crypto::{CertificateValidationContext, SecurityPolicy, X509};
use opcua::types::{
    Array, AttributeId, DataValue, EndpointDescription, Error, MessageSecurityMode, NumericRange, StatusCode, UserTokenType, VariableId, Variant,
    VariantScalarTypeId, WriteValue,
};

use crate::identity::{Identity, shown};
use crate::names::{Most, Node, Place, attribute, names, read_all};
use crate::own_thread::OwnThread;
use crate::pulse::Pulse;
use crate::trouble::{failed, of_variable, trouble};

/// How long one request may take, connecting, which is several, and reading the names, which can be hundreds.
const LIMIT: Duration = Duration::from_secs(2);
const LIMIT_CONNECT: Duration = Duration::from_secs(5);
const LIMIT_NAMES: Duration = Duration::from_secs(30);
/// How long a server is told goodbye.
const LIMIT_END: Duration = Duration::from_millis(500);
/// The most nodes asked for in one request, where the server does not say that it takes fewer.
const MOST: Most = Most { read: 1000, write: 1000, browse: 100 };
const PRODUCT: &str = "urn:ECADCraft";
/// The most that is taken of a server in one message.
const LARGEST_MESSAGE: usize = 16 << 20;

/// Who keeps the certificates on this computer.
pub trait Keeper: Send + Sync {
    /// ECADCraft's own, made where there is none yet.
    ///
    /// # Errors
    /// Why there is none.
    fn identity(&self) -> Result<Identity, NotKept>;

    /// Whether a person trusts the server whose certificate has this SHA-256.
    fn is_trusted(&self, sha256: &[u8; 32]) -> bool;
}

/// The way to the OPC UA servers of PLCs.
pub struct OpcUaDriver {
    access: Access,
    keeper: Arc<dyn Keeper>,
    pulse: Arc<Mutex<Pulse>>,
}

impl OpcUaDriver {
    /// It connects as `access` says, with the certificates of `keeper`. Nothing is done yet.
    pub fn new(access: Access, keeper: Arc<dyn Keeper>) -> OpcUaDriver {
        OpcUaDriver { access, keeper, pulse: Arc::default() }
    }

    fn reach(&self, at: Address) -> Result<Connection, Trouble> {
        let Address::OpcUa(url) = &at else { return Err(Trouble::NoRoute(at)) };
        let thread = OwnThread::start()?;
        // Nobody is told anything of ECADCraft before a person knows who is there.
        let endpoint = thread.call(LIMIT_CONNECT, offered(url.clone(), at.clone(), self.access.security()))?;
        let identity = match self.access.security() {
            Security::Open => None,
            Security::Signed | Security::SignedAndEncrypted => {
                let certificate = X509::from_byte_string(&endpoint.server_certificate).map_err(failed)?;
                if !self.keeper.is_trusted(&certificate.sha256_fingerprint()) {
                    return Err(Trouble::UnknownServer(Box::new(shown(&certificate))));
                }
                Some(self.keeper.identity().map_err(|why| Trouble::NoCertificate(why.0))?)
            }
        };
        let work = connect(endpoint, self.access.login().clone(), identity, Arc::clone(&self.keeper));
        let Opened { session, most, namespaces } = thread.call(LIMIT_CONNECT, work)?;
        let pulse = self.access.shows_run().map(|name| (name.to_owned(), Arc::clone(&self.pulse)));
        Ok(Connection { thread, session, most, namespaces, places: HashMap::new(), pulse })
    }
}

impl PlcDriver for OpcUaDriver {
    fn connect(&mut self, to: &Approved) -> Result<Box<dyn PlcConnection>, Trouble> {
        Ok(Box::new(self.reach(to.address())?))
    }

    fn look(&mut self, at: Address) -> Result<Box<dyn PlcReader>, Trouble> {
        Ok(Box::new(self.reach(at)?))
    }
}

/// What a client of the library is made with, whoever it is.
fn builder() -> ClientBuilder {
    ClientBuilder::new()
        .application_name("ECADCraft")
        .product_uri(PRODUCT)
        .session_retry_limit(0)
        .request_timeout(LIMIT)
        .keep_alive_interval(Duration::from_secs(5))
        .session_timeout(30_000)
        .max_array_length(100_000)
        .max_message_size(LARGEST_MESSAGE)
        .max_chunk_count(1000)
        // With a certificate in hand, or none needed, the library writes no file.
        .create_sample_keypair(false)
}

fn made(builder: ClientBuilder) -> Result<Client, Trouble> {
    builder.client().map_err(|why| Trouble::NotUnderstood(why.join("; ")))
}

const PROTECTIONS: [Security; 3] = [Security::SignedAndEncrypted, Security::Signed, Security::Open];

/// How the library calls it.
fn protection(of: Security) -> (SecurityPolicy, MessageSecurityMode) {
    match of {
        Security::Open => (SecurityPolicy::None, MessageSecurityMode::None),
        Security::Signed => (SecurityPolicy::Basic256Sha256, MessageSecurityMode::Sign),
        Security::SignedAndEncrypted => (SecurityPolicy::Basic256Sha256, MessageSecurityMode::SignAndEncrypt),
    }
}

/// The endpoint of the server that is protected as `wanted`.
async fn offered(url: OpcUaAddress, at: Address, wanted: Security) -> Result<EndpointDescription, Trouble> {
    let client = made(builder().application_uri(PRODUCT))?;
    let offers = client.get_server_endpoints_from_url(url.url()).await.map_err(|error| match trouble(error.status()) {
        Trouble::GoneAway => Trouble::NoRoute(at),
        why => why,
    })?;
    let has = |offer: &EndpointDescription, of: Security| {
        let (policy, mode) = protection(of);
        offer.security_mode == mode && offer.security_policy_uri.as_ref() == policy.to_uri()
    };
    let Some(mut endpoint) = offers.iter().find(|offer| has(offer, wanted)).cloned() else {
        let offers = PROTECTIONS.into_iter().filter(|of| offers.iter().any(|offer| has(offer, *of))).collect();
        return Err(Trouble::NotOffered { wanted, offers });
    };
    // A server can call itself by a name that this computer does not know: the address of the person stands.
    endpoint.endpoint_url = url.url().into();
    Ok(endpoint)
}

struct Opened {
    session: Arc<Session>,
    most: Most,
    /// The addresses of the namespaces, by their numbers.
    namespaces: Vec<String>,
}

async fn connect(endpoint: EndpointDescription, login: Login, identity: Option<Identity>, keeper: Arc<dyn Keeper>) -> Result<Opened, Trouble> {
    // The library asks again at each step, also of a server that shows another certificate by now.
    let unknown: Arc<Mutex<Option<ServerCertificate>>> = Arc::default();
    let seen = Arc::clone(&unknown);
    let mut builder = builder().certificate_validator(move |certificate: &X509, _: &CertificateValidationContext<'_>| {
        if keeper.is_trusted(&certificate.sha256_fingerprint()) {
            return Ok(());
        }
        *seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(shown(certificate));
        Err(Error::new(StatusCode::BadCertificateUntrusted, "a person has to trust it first"))
    });
    builder = match identity {
        Some(identity) => {
            let (certificate, key) = identity.pair();
            builder.application_uri(identity.uri()).application_certificate(certificate, key)
        }
        None => builder.application_uri(PRODUCT),
    };
    let mut client = made(builder)?;
    let why = |status: StatusCode| match unknown.lock().unwrap_or_else(PoisonError::into_inner).take() {
        Some(shown) => Trouble::UnknownServer(Box::new(shown)),
        None => trouble(status),
    };
    // The library finds no kind of login that fits then, and says so in words of its own.
    let takes_anybody =
        endpoint.user_identity_tokens.as_ref().is_none_or(|all| all.is_empty() || all.iter().any(|one| one.token_type == UserTokenType::Anonymous));
    if matches!(login, Login::Nobody) && !takes_anybody {
        return Err(Trouble::WantsLogin);
    }
    let login = match login {
        Login::Nobody => IdentityToken::Anonymous,
        Login::User { name, password } => IdentityToken::UserName(name, password.reveal().into()),
    };
    let (session, events) = client.connect_to_endpoint_directly(endpoint, login).map_err(|error| why(error.status()))?;
    session.disable_reconnects();
    let running = events.spawn();
    if !session.wait_for_connection().await {
        return Err(why(running.await.unwrap_or(StatusCode::BadConnectionClosed)));
    }
    let asked = [
        VariableId::Server_NamespaceArray,
        VariableId::Server_ServerCapabilities_OperationLimits_MaxNodesPerRead,
        VariableId::Server_ServerCapabilities_OperationLimits_MaxNodesPerWrite,
        VariableId::Server_ServerCapabilities_OperationLimits_MaxNodesPerBrowse,
    ];
    // One after the other: how many it takes at once is what is asked.
    let said = read_all(&session, &asked.map(|id| attribute(&id.into(), AttributeId::Value, None)), 1).await?;
    let said = |at: usize| said.get(at).and_then(|answer| answer.value.as_ref());
    let namespaces = match said(0) {
        Some(Variant::Array(all)) => {
            all.values.iter().map(|one| if let Variant::String(one) = one { one.to_string() } else { String::new() }).collect()
        }
        _ => Vec::new(),
    };
    let most = |at: usize, ours: usize| match said(at) {
        Some(Variant::UInt32(most)) if *most > 0 => ours.min(usize::try_from(*most).unwrap_or(ours)),
        _ => ours,
    };
    Ok(Opened { session, most: Most { read: most(1, MOST.read), write: most(2, MOST.write), browse: most(3, MOST.browse) }, namespaces })
}

struct Connection {
    thread: OwnThread,
    session: Arc<Session>,
    most: Most,
    namespaces: Vec<String>,
    /// Where each name is that can be used, as last listed.
    places: HashMap<String, Place>,
    /// The variable that shows that the program runs, and what is known of it.
    pulse: Option<(String, Arc<Mutex<Pulse>>)>,
}

impl Connection {
    fn place(&self, name: &str, wanted: ValueType) -> Result<Place, Trouble> {
        let place = self.places.get(name).ok_or_else(|| Trouble::NoSuchName(name.to_owned()))?;
        if place.kind != wanted {
            return Err(Trouble::WrongType { name: name.to_owned(), wanted, found: place.kind.to_string() });
        }
        Ok(place.clone())
    }

    /// The value of a variable of the server itself.
    fn of_server(&self, id: VariableId, and: Option<opcua::types::ReadValueId>) -> Result<Vec<DataValue>, Trouble> {
        let (session, most) = (Arc::clone(&self.session), self.most.read);
        let asked: Vec<_> = [attribute(&id.into(), AttributeId::Value, None)].into_iter().chain(and).collect();
        self.thread.call(LIMIT, async move { read_all(&session, &asked, most).await })
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        // Without a goodbye the server keeps the session until its time is up.
        let session = Arc::clone(&self.session);
        let _ = self.thread.call(LIMIT_END, async move { session.disconnect().await.map_err(failed) });
    }
}

impl PlcReader for Connection {
    fn state(&mut self) -> Result<PlcState, Trouble> {
        let node = self.pulse.as_ref().and_then(|(_, pulse)| pulse.lock().unwrap_or_else(PoisonError::into_inner).node.clone());
        let answers = self.of_server(VariableId::Server_ServerStatus_State, node.and_then(|node| node.value(&self.namespaces)))?;
        // The states of a server in the standard.
        let state = match answers.first().and_then(|answer| answer.value.as_ref()) {
            Some(Variant::Int32(0)) => PlcState::Running,
            Some(Variant::Int32(2)) => PlcState::NoProgram,
            Some(Variant::Int32(3)) => PlcState::Stopped,
            Some(Variant::Int32(other)) => PlcState::Other(u16::try_from(*other).unwrap_or(u16::MAX)),
            _ => return Err(Trouble::NotUnderstood("the server does not tell its state".to_owned())),
        };
        let shows = answers.get(1).and_then(|answer| answer.value.as_ref()).and_then(value);
        if let (PlcState::Running, Some((_, pulse)), Some(shows)) = (state, &self.pulse, shows)
            && !pulse.lock().unwrap_or_else(PoisonError::into_inner).beats(shows.to_bytes(), Instant::now())
        {
            return Ok(PlcState::Stopped);
        }
        Ok(state)
    }

    fn names(&mut self) -> Result<Vec<Variable>, Trouble> {
        let (list, places) = self.thread.call(LIMIT_NAMES, names(Arc::clone(&self.session), self.most))?;
        self.places = places;
        if let Some((name, pulse)) = &self.pulse {
            let node = self.places.get(name).and_then(|place| Node::of(place, &self.namespaces));
            pulse.lock().unwrap_or_else(PoisonError::into_inner).node = node;
        }
        Ok(list)
    }

    /// When the server began, for the standard has no number for a program. A server that lists others without beginning anew is not noticed.
    fn program(&mut self) -> Result<u64, Trouble> {
        let answers = self.of_server(VariableId::Server_ServerStatus_StartTime, None)?;
        match answers.first().and_then(|answer| answer.value.as_ref()) {
            Some(Variant::DateTime(at)) => Ok(at.ticks().unsigned_abs()),
            _ => Err(Trouble::NotUnderstood("the server does not tell when it began".to_owned())),
        }
    }

    fn read(&mut self, wanted: &[Channel]) -> Result<Vec<Value>, Trouble> {
        let places = wanted.iter().map(|one| self.place(&one.name, one.kind)).collect::<Result<Vec<_>, _>>()?;
        let asked: Vec<_> = places.iter().map(|place| attribute(&place.node, AttributeId::Value, place.index)).collect();
        let (session, most) = (Arc::clone(&self.session), self.most.read);
        let answers = self.thread.call(LIMIT, async move { read_all(&session, &asked, most).await })?;
        let value = |(answer, wanted): (&DataValue, &Channel)| {
            if let Some(status) = answer.status.filter(StatusCode::is_bad) {
                return Err(of_variable(&wanted.name, status));
            }
            let found = answer.value.as_ref().and_then(value);
            let found = found.ok_or_else(|| Trouble::Refused { name: wanted.name.clone(), why: "it has no value".to_owned() })?;
            if found.kind() == wanted.kind {
                Ok(found)
            } else {
                Err(Trouble::WrongType { name: wanted.name.clone(), wanted: wanted.kind, found: found.kind().to_string() })
            }
        };
        answers.iter().zip(wanted).map(value).collect()
    }
}

impl PlcConnection for Connection {
    fn write(&mut self, values: &[Assignment]) -> Result<(), Trouble> {
        let places = values.iter().map(|one| self.place(&one.name, one.value.kind())).collect::<Result<Vec<_>, _>>()?;
        let given: Vec<WriteValue> = places.iter().zip(values).map(|(place, given)| written(place, given.value)).collect();
        let (session, most) = (Arc::clone(&self.session), self.most.write.max(1));
        let said = self.thread.call(LIMIT, async move {
            let mut all = Vec::with_capacity(given.len());
            for part in given.chunks(most) {
                all.extend(session.write(part).await.map_err(failed)?);
            }
            Ok(all)
        })?;
        if said.len() != values.len() {
            return Err(Trouble::NotUnderstood("not every value written was answered".to_owned()));
        }
        match said.iter().zip(values).find(|(status, _)| status.is_bad()) {
            Some((status, given)) => Err(of_variable(&given.name, *status)),
            None => Ok(()),
        }
    }
}

/// The request to write `value` there.
fn written(place: &Place, value: Value) -> WriteValue {
    let value = variant(value);
    let (index_range, value) = match place.index {
        None => (NumericRange::None, value),
        Some(at) => {
            // An element goes as an array of one.
            let kind = value.scalar_type_id().unwrap_or(VariantScalarTypeId::Boolean);
            (NumericRange::Index(at), Array::new(kind, vec![value]).map_or(Variant::Empty, Variant::from))
        }
    };
    // The value alone: a server may refuse a time or a status beside it.
    WriteValue { node_id: place.node.clone(), attribute_id: AttributeId::Value as u32, index_range, value: DataValue::value_only(value) }
}

fn value(of: &Variant) -> Option<Value> {
    Some(match of {
        Variant::Boolean(v) => Value::Bool(*v),
        Variant::SByte(v) => Value::Sint(*v),
        Variant::Byte(v) => Value::Usint(*v),
        Variant::Int16(v) => Value::Int(*v),
        Variant::UInt16(v) => Value::Uint(*v),
        Variant::Int32(v) => Value::Dint(*v),
        Variant::UInt32(v) => Value::Udint(*v),
        Variant::Int64(v) => Value::Lint(*v),
        Variant::UInt64(v) => Value::Ulint(*v),
        Variant::Float(v) => Value::Real(*v),
        Variant::Double(v) => Value::Lreal(*v),
        Variant::Array(array) => match array.values.as_slice() {
            [Variant::Array(_)] => return None,
            [one] => return value(one),
            _ => return None,
        },
        _ => return None,
    })
}

fn variant(of: Value) -> Variant {
    match of {
        Value::Bool(v) | Value::Bit(v) => v.into(),
        Value::Sint(v) => v.into(),
        Value::Usint(v) => v.into(),
        Value::Int(v) => v.into(),
        Value::Uint(v) => v.into(),
        Value::Dint(v) => v.into(),
        Value::Udint(v) => v.into(),
        Value::Lint(v) => v.into(),
        Value::Ulint(v) => v.into(),
        Value::Real(v) => v.into(),
        Value::Lreal(v) => v.into(),
    }
}
