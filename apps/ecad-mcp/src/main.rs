//! `ecad-mcp`: ECAD over MCP on stdin and stdout, headless.
//!
//! Usage: `ecad-mcp --automation-read-root <dir> --automation-write-root <dir> [--write] [--agent <name>] [--connect <port>]
//! [--launch] [--create] [<project.ecad>]`. Logs go to stderr only; stdout carries JSON-RPC. See
//! `docs/user/quick-start.md`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::process::ExitCode;

use ecad_canvas::file_access;
use ecad_mcp::EcadMcp;
use ecad_mcp::args::{Invocation, USAGE, parse_args};

fn main() -> ExitCode {
    // Verify mode: the model reads no environment, so the program passes the switch in.
    ecad_model::document::ledger::set_verify_invariants(ecad_model::document::ledger::verify_switch_on(
        std::env::var_os("ECAD_VERIFY_INVARIANTS").as_deref(),
    ));
    let (project, create, roots, options, connect, launch) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Invocation::Serve { project, create, read_root, write_root, options, connect, launch }) => {
            (project, create, (read_root, write_root), options, connect, launch)
        }
        Ok(Invocation::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Version) => {
            println!("ecad-mcp {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // Every file the server touches lies in the automation roots. The agent's commands name no file (file and
    // document commands are refused to agents), so the files are the project, what saving writes beside it, and the drawings of
    // panels from 3D, read by their fixed names under the read root. The project is checked here, before it is opened.
    let read_root = roots.0.clone();
    let roots = match file_access::AutomationRoots::new(Some(std::path::Path::new(&roots.0)), Some(std::path::Path::new(&roots.1))) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ecad-mcp: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(p) = &project {
        let checked =
            file_access::confine(roots.as_ref(), || if options.write || create { file_access::check_write(p) } else { file_access::check_read(p) });
        if let Err(e) = checked {
            eprintln!("ecad-mcp: the project {p} is outside the automation roots: {e}");
            return ExitCode::from(2);
        }
    }
    if let Some(port) = connect {
        // One server, headless until the window answers on the port. The headless
        // project is opened only at the first headless call, so a file the window has open is
        // never locked here first.
        if let Some(p) = &project {
            ecad_mcp::launch::set_project(p);
        }
        let write = options.write;
        let mut server = match EcadMcp::connect(port, launch, ecad_mcp::opener(project, create, write), options) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ecad-mcp: {e}");
                return ExitCode::FAILURE;
            }
        };
        if let Err(e) = server.set_exchange_folder(std::path::Path::new(&read_root)) {
            eprintln!("ecad-mcp: {e}");
            return ExitCode::FAILURE;
        }
        let writes = if write { "allowed" } else { "off" };
        eprintln!("ecad-mcp: live on 127.0.0.1:{port} when the ECAD window answers, headless until then; writes {writes}");
        return match server.serve(std::io::BufReader::new(std::io::stdin()), std::io::stdout().lock()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("ecad-mcp: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let opened = match (&project, create) {
        (Some(p), true) => EcadMcp::create(p, options).map(|s| (s, format!("Created {p}."))),
        (Some(p), false) => EcadMcp::open(p, options),
        (None, _) => {
            EcadMcp::in_memory("Untitled", ecad_engine::session_seed(), options).map(|s| (s, "A new project in memory, with no file.".to_string()))
        }
    };
    let mut server = match opened {
        Ok((s, summary)) => {
            eprintln!("ecad-mcp: {summary}");
            s
        }
        Err(e) => {
            eprintln!("ecad-mcp: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = server.set_exchange_folder(std::path::Path::new(&read_root)) {
        eprintln!("ecad-mcp: {e}");
        return ExitCode::FAILURE;
    }
    eprintln!("ecad-mcp: writes {}", if server.writes() { "on" } else { "off" });
    match server.serve(std::io::BufReader::new(std::io::stdin()), std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ecad-mcp: {e}");
            ExitCode::FAILURE
        }
    }
}
