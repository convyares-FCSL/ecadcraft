//! The library's own server as a PLC, on 127.0.0.1 and a free port, in a thread of its own; and what goes wrong between it and a client.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use ecad_opcua::{Identity, Keeper, OpcUaDriver};
use ecad_plc_link::access::{Access, Login, NotKept, Password, Security};
use ecad_plc_link::address::{Address, Approved};
use opcua::crypto::SecurityPolicy;
use opcua::nodes::{AccessLevel, DataTypeBuilder, ObjectBuilder, VariableBuilder};
use opcua::server::address_space::AddressSpace;
use opcua::server::diagnostics::NamespaceMetadata;
use opcua::server::node_manager::memory::{SimpleNodeManager, simple_node_manager};
use opcua::server::{ANONYMOUS_USER_TOKEN_ID, ServerBuilder, ServerHandle, ServerUserToken};
use opcua::types::*;
use tempfile::TempDir;
use tokio::runtime::Runtime;

pub(crate) const USER: &str = "tester";
pub(crate) const PASSWORD: &str = "only-for-the-test";
const PROGRAM: &str = "urn:test:program";
const OTHER: &str = "urn:test:other";

/// The folder of a server, which outlives it as that of a PLC does.
pub(crate) struct Plc {
    folder: TempDir,
    pub(crate) port: u16,
}

/// The server while it runs. Dropping it is pulling its plug.
pub(crate) struct Server {
    runtime: Option<Runtime>,
    pub(crate) handle: ServerHandle,
    manager: Arc<SimpleNodeManager>,
    ns: u16,
}

/// What a server is started with.
#[derive(Clone, Copy, Default)]
pub(crate) struct Set {
    pub(crate) trusts_clients: bool,
    pub(crate) only_open: bool,
    /// Nobody gets in without a login.
    pub(crate) wants_login: bool,
    /// Another namespace comes before that of the program.
    pub(crate) shifted: bool,
    /// How many nodes it takes in one request. 0: it does not say.
    pub(crate) most: usize,
}

impl Plc {
    pub(crate) fn new() -> Plc {
        // Asked for and let go: the next to ask gets another.
        let port = TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        Plc { folder: tempfile::tempdir().unwrap(), port }
    }

    pub(crate) fn at(&self) -> Address {
        at(self.port)
    }

    fn pki(&self) -> PathBuf {
        self.folder.path().join("pki")
    }

    /// The names of the certificates it refused, and trusts from now on, as a person does in the software of a PLC.
    pub(crate) fn trust_the_rejected(&self) -> Vec<String> {
        let (from, to) = (self.pki().join("rejected"), self.pki().join("trusted"));
        std::fs::create_dir_all(&to).unwrap();
        let moved = std::fs::read_dir(from).unwrap().flatten().map(|entry| {
            std::fs::rename(entry.path(), to.join(entry.file_name())).unwrap();
            entry.file_name().to_string_lossy().into_owned()
        });
        moved.collect()
    }

    pub(crate) fn start(&self, set: Set) -> Server {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let (handle, manager) = runtime.block_on(async { serve(&self.pki(), self.port, set).await });
        let ns = handle.get_namespace_index(PROGRAM).unwrap();
        fill(&mut manager.address_space().write(), ns);
        manager.inner().add_write_callback(NodeId::new(ns, "GVL_IO.iLimited"), |value, _| match value.value {
            Some(Variant::Int16(level)) if level > 100 => StatusCode::BadOutOfRange,
            _ => StatusCode::Good,
        });
        Server { runtime: Some(runtime), handle, manager, ns }
    }
}

async fn serve(pki: &Path, port: u16, set: Set) -> (ServerHandle, Arc<SimpleNodeManager>) {
    let who: &[&str] = if set.wants_login { &[USER] } else { &[ANONYMOUS_USER_TOKEN_ID, USER] };
    let space = |uri: &str, name| simple_node_manager(NamespaceMetadata { namespace_uri: uri.into(), ..Default::default() }, name);
    let mut builder = ServerBuilder::new()
        .application_name("PLC_1 OPC UA Server")
        .application_uri("urn:test:plc")
        .product_uri("urn:test:plc")
        .host("127.0.0.1")
        .port(port)
        .pki_dir(pki)
        .certificate_path("own/cert.der")
        .private_key_path("private/private.pem")
        .create_sample_keypair(true)
        .trust_client_certs(set.trusts_clients)
        .add_user_token(USER, ServerUserToken::user_pass(USER, PASSWORD))
        .add_endpoint("none", ("/", SecurityPolicy::None, MessageSecurityMode::None, who))
        .discovery_urls(vec!["/".into()]);
    if !set.only_open {
        builder = builder
            .add_endpoint("sign", ("/", SecurityPolicy::Basic256Sha256, MessageSecurityMode::Sign, who))
            .add_endpoint("both", ("/", SecurityPolicy::Basic256Sha256, MessageSecurityMode::SignAndEncrypt, who));
    }
    if set.shifted {
        builder = builder.with_node_manager(space(OTHER, "other"));
    }
    if set.most > 0 {
        let limits = &mut builder.limits_mut().operational;
        (limits.max_nodes_per_read, limits.max_nodes_per_write, limits.max_nodes_per_browse) = (set.most, set.most, set.most);
    }
    let (server, handle) = builder.with_node_manager(space(PROGRAM, "program")).build().unwrap();
    let manager = handle.node_managers().get_by_name::<SimpleNodeManager>("program").unwrap();
    // A server that was killed holds its port for a moment.
    let mut tries = 0;
    let listener = loop {
        match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            Ok(listener) => break listener,
            Err(why) if tries > 100 => panic!("{why}"),
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
        tries += 1;
    };
    tokio::spawn(async move { server.run_with(listener).await });
    (handle, manager)
}

/// The variables of a program, as a PLC has them.
fn fill(space: &mut AddressSpace, ns: u16) {
    let id = |text: &str| NodeId::new(ns, text.to_owned());
    space.add_folder(&id("PLC"), QualifiedName::new(ns, "PLC_1"), "PLC_1", &ObjectId::ObjectsFolder.into());
    for list in ["GVL_IO", "GVL_Const"] {
        space.add_folder(&id(list), QualifiedName::new(ns, list), list, &id("PLC"));
    }
    DataTypeBuilder::new(&id("WORD"), QualifiedName::new(ns, "WORD"), "WORD").subtype_of(DataTypeId::UInt16).insert(space);
    DataTypeBuilder::new(&id("ST_Motor"), QualifiedName::new(ns, "ST_Motor"), "ST_Motor").subtype_of(DataTypeId::Structure).insert(space);
    let mut one = |node: &str, parent: &str, name: &str, kind: NodeId, value: Variant, can_write: bool| {
        let made = VariableBuilder::new(&id(node), QualifiedName::new(ns, name), name).data_type(kind).value(value).organized_by(id(parent));
        if can_write { made.writable() } else { made }.insert(space);
    };
    one("GVL_IO.bStart", "GVL_IO", "bStart", DataTypeId::Boolean.into(), false.into(), true);
    one("GVL_IO.iLevel", "GVL_IO", "iLevel", DataTypeId::Int16.into(), 7i16.into(), true);
    // Its own rule: up to 100.
    one("GVL_IO.iLimited", "GVL_IO", "iLimited", DataTypeId::Int16.into(), 7i16.into(), true);
    one("GVL_IO.rTemp", "GVL_IO", "rTemp", DataTypeId::Float.into(), 21.5f32.into(), true);
    one("GVL_IO.wStatus", "GVL_IO", "wStatus", id("WORD"), 5u16.into(), true);
    one("GVL_IO.sName", "GVL_IO", "sName", DataTypeId::String.into(), "text".into(), true);
    one("GVL_IO.bPump", "GVL_IO", "bPump", DataTypeId::Boolean.into(), true.into(), false);
    one("GVL_IO.nCycles", "GVL_IO", "nCycles", DataTypeId::UInt32.into(), 1u32.into(), false);
    one("GVL_Const.MAX", "GVL_Const", "MAX", DataTypeId::Int16.into(), 1500i16.into(), false);
    // Two that a program can't tell apart.
    one("first", "GVL_IO", "twice", DataTypeId::Boolean.into(), false.into(), true);
    one("second", "GVL_IO", "Twice", DataTypeId::Boolean.into(), false.into(), true);
    one("GVL_IO.stMotor", "GVL_IO", "stMotor", id("ST_Motor"), Variant::Empty, false);
    one("GVL_IO.stMotor.bRun", "GVL_IO.stMotor", "bRun", DataTypeId::Boolean.into(), true.into(), true);
    let mut array = |name: &str, rank: i32, sizes: &[u32], values: Vec<i16>| {
        let made = VariableBuilder::new(&id(name), QualifiedName::new(ns, name), name).data_type(DataTypeId::Int16).value_rank(rank);
        made.array_dimensions(sizes).value(values).writable().organized_by(id("GVL_IO")).insert(space);
    };
    array("aRaw", 1, &[4], vec![10, 11, 12, 13]);
    array("aEndless", 1, &[u32::MAX], vec![1]);
    array("aRows", 2, &[2, 2], vec![1, 2, 3, 4]);
    ObjectBuilder::new(&id("PRG"), QualifiedName::new(ns, "PRG_Main"), "PRG_Main").is_folder().organized_by(id("PLC")).insert(space);
    // A second way to the same list, and one round in a circle.
    space.insert_reference(&id("PRG"), &id("GVL_IO"), ReferenceTypeId::Organizes);
    space.insert_reference(&id("GVL_IO"), &id("PLC"), ReferenceTypeId::Organizes);
}

impl Server {
    /// Takes a variable away while the server runs.
    pub(crate) fn remove(&self, node: &str) {
        self.manager.address_space().write().delete(&NodeId::new(self.ns, node.to_owned()), true);
    }

    /// Gives a variable a value, as the program does.
    pub(crate) fn set(&self, node: &str, value: impl Into<Variant>) {
        let mut space = self.manager.address_space().write();
        let found = space.find_mut(&NodeId::new(self.ns, node.to_owned()));
        let Some(opcua::nodes::NodeType::Variable(variable)) = found else { panic!("no {node}") };
        variable.set_value(&NumericRange::None, value.into()).unwrap();
    }

    /// Lets nobody read a variable.
    pub(crate) fn hide(&self, node: &str) {
        let mut space = self.manager.address_space().write();
        let found = space.find_mut(&NodeId::new(self.ns, node.to_owned()));
        let Some(opcua::nodes::NodeType::Variable(variable)) = found else { panic!("no {node}") };
        variable.set_access_level(AccessLevel::empty());
        variable.set_user_access_level(AccessLevel::empty());
    }

    pub(crate) fn is_in(&self, state: ServerState) {
        self.handle.set_server_state(state);
    }

    /// Stops it in order.
    pub(crate) fn stop(&self) {
        self.handle.cancel();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

/// Keeps certificates in memory.
#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) trusted: Mutex<Vec<[u8; 32]>>,
    identity: Mutex<Option<Identity>>,
    /// How often ECADCraft's own was asked for.
    pub(crate) asked: AtomicUsize,
    pub(crate) fails: AtomicBool,
}

impl Keeper for Kept {
    fn identity(&self) -> Result<Identity, NotKept> {
        self.asked.fetch_add(1, SeqCst);
        if self.fails.load(SeqCst) {
            return Err(NotKept("the folder is full".into()));
        }
        Ok(self.identity.lock().unwrap().get_or_insert_with(|| Identity::make("WORKSHOP-PC").unwrap()).clone())
    }

    fn is_trusted(&self, sha256: &[u8; 32]) -> bool {
        self.trusted.lock().unwrap().contains(sha256)
    }
}

pub(crate) fn driver(security: Security, login: Login, kept: &Arc<Kept>) -> OpcUaDriver {
    OpcUaDriver::new(Access::new(security, login, None).unwrap(), kept.clone())
}

pub(crate) fn open() -> OpcUaDriver {
    driver(Security::Open, Login::Nobody, &Arc::default())
}

pub(crate) fn user(password: &str) -> Login {
    Login::User { name: USER.into(), password: Password::new(password) }
}

pub(crate) fn at(port: u16) -> Address {
    format!("opc.tcp://127.0.0.1:{port}").parse().unwrap()
}

pub(crate) fn approved(port: u16) -> Approved {
    Approved::by_person(at(port), &at(port).to_string()).unwrap()
}

/// Stands between a client and a server: counts who comes, and can hold everything back or note what goes by.
#[derive(Default)]
pub(crate) struct Door {
    pub(crate) came: AtomicUsize,
    pub(crate) is_shut: AtomicBool,
    /// The password went by as it is typed.
    pub(crate) saw_password: AtomicBool,
}

impl Door {
    pub(crate) fn to(port: u16) -> (Arc<Door>, u16) {
        let door = Arc::new(Door::default());
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let own = listener.local_addr().unwrap().port();
        let seen = door.clone();
        std::thread::spawn(move || {
            for from in listener.incoming().flatten() {
                seen.came.fetch_add(1, SeqCst);
                let Ok(to) = TcpStream::connect(("127.0.0.1", port)) else { continue };
                for (from, to) in [(from.try_clone().unwrap(), to.try_clone().unwrap()), (to, from)] {
                    let door = seen.clone();
                    std::thread::spawn(move || door.pass(from, to));
                }
            }
        });
        (door, own)
    }

    fn pass(&self, mut from: TcpStream, mut to: TcpStream) {
        let mut room = [0; 65536];
        while let Ok(many @ 1..) = from.read(&mut room) {
            while self.is_shut.load(SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            if room[..many].windows(PASSWORD.len()).any(|part| part == PASSWORD.as_bytes()) {
                self.saw_password.store(true, SeqCst);
            }
            if to.write_all(&room[..many]).is_err() {
                break;
            }
        }
        let _ = (from.shutdown(Shutdown::Both), to.shutdown(Shutdown::Both));
    }
}

/// Something at a port that is no OPC UA server: it answers whoever comes with `answer` and says no more.
pub(crate) fn nonsense(answer: Vec<u8>) -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (ready, is_ready) = mpsc::channel();
    std::thread::spawn(move || {
        ready.send(()).unwrap();
        let mut kept = Vec::new();
        for mut from in listener.incoming().flatten() {
            let _ = from.read(&mut [0; 1024]);
            let _ = from.write_all(&answer);
            kept.push(from);
        }
    });
    is_ready.recv().unwrap();
    port
}
