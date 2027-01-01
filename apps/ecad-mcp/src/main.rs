//! `ecad-mcp`: ECAD over MCP on stdin and stdout, headless.
//!
//! Usage: `ecad-mcp --automation-read-root <dir> --automation-write-root <dir> [--write] [--agent <name>] [--connect <port>]
//! [--launch] [--create] [--script <file> [--keep-going]] [<project.ecadproj>]`, or one of `--check-library`,
//! `--build-library` and `--write-library`, which go alone. Logs go to stderr only; stdout carries JSON-RPC, or
//! a script's answers. See `docs/user/quick-start.md` and `docs/agents/scripts.md`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::io::{BufRead, BufReader};
use std::process::ExitCode;
use std::sync::Arc;

use ecad_canvas::file_access;
use ecad_engine::agent::{ErrorKind, Refused};
use ecad_mcp::EcadMcp;
use ecad_mcp::args::{Invocation, Script, USAGE, parse_args};
use ecad_mcp::script;

fn main() -> ExitCode {
    // Verify mode: the model reads no environment, so the program passes the switch in.
    ecad_model::document::ledger::set_verify_invariants(ecad_model::document::ledger::verify_switch_on(
        std::env::var_os("ECAD_VERIFY_INVARIANTS").as_deref(),
    ));
    let (project, create, roots, mut options, connect, launch, script) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Invocation::Serve { project, create, read_root, write_root, options, connect, launch, script }) => {
            (project, create, (read_root, write_root), options, connect, launch, script)
        }
        Ok(Invocation::CheckLibrary { libraries, missing }) => return ecad_mcp::library::check(&libraries, missing),
        Ok(Invocation::BuildLibrary { from, to }) => return ecad_mcp::library::build(&from, &to),
        Ok(Invocation::WriteLibrary { from, to }) => return ecad_mcp::library::write_out(&from, &to),
        Ok(Invocation::Help) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Ok(Invocation::Version) => {
            println!("ecad-mcp {}", env!("ECAD_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("{e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    // Every file the server touches lies in the automation roots: the project, what saving writes beside it, the drawings of
    // panels from 3D, read by their fixed names under the read root, and the PDF `printbook` writes under the write root, the one file
    // an agent's command names. The project is checked here, before it is opened.
    let read_root = roots.0.clone();
    let roots = match file_access::AutomationRoots::new(Some(std::path::Path::new(&roots.0)), Some(std::path::Path::new(&roots.1))) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ecad-mcp: {e}");
            return ExitCode::from(2);
        }
    };
    let settings = ecad_engine::cables::views::Settings::for_user(|k| std::env::var_os(k));
    options.settings = settings.clone();
    // What the person set in the window counts beside the roots, here and at every call.
    if let Some(p) = &project
        && let whole = ecad_engine::normalize(p).unwrap_or_else(|_| p.clone())
        && let Err(e) = ecad_engine::agent::access::load(&settings).folders.check(std::path::Path::new(&whole))
    {
        eprintln!("ecad-mcp: {e}");
        return ExitCode::from(2);
    }
    if let Some(p) = &project {
        let checked =
            file_access::confine(roots.as_ref(), || if options.write || create { file_access::check_write(p) } else { file_access::check_read(p) });
        if let Err(e) = checked {
            eprintln!("ecad-mcp: the project {p} is outside the automation roots: {e}");
            return ExitCode::from(2);
        }
    }
    // A script's file lies in the roots too, and is opened before the project is, so a wrong name changes nothing.
    let script = match script.map(|s| lines_of(&s, roots.as_ref()).map(|lines| (lines, s.keep_going))).transpose() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ecad-mcp: {e}");
            return ExitCode::from(2);
        }
    };
    if script.is_some() {
        options.agent.get_or_insert_with(|| script::AUTHOR.into());
    }
    if let Some(port) = connect {
        // One server, headless until the window answers on the port. The headless
        // project is opened only at the first headless call, so a file the window has open is
        // never locked here first.
        if let Some(p) = &project {
            ecad_mcp::launch::set_project(p);
        }
        let write = options.write;
        // A script without a project of its own is for the window's: with no window there is nothing to change.
        let open: ecad_mcp::Opener = if script.is_some() && project.is_none() {
            Box::new(move || Err(Refused::new(ErrorKind::Failed, format!("no ECAD window answers on 127.0.0.1:{port}, and no project was given"))))
        } else {
            ecad_mcp::opener(project, create, write, settings.clone())
        };
        let mut server = match EcadMcp::connect(port, launch, open, options) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ecad-mcp: {e}");
                return ExitCode::FAILURE;
            }
        };
        if let Err(e) = server
            .set_exchange_folder(std::path::Path::new(&read_root))
            .and_then(|()| server.set_roots(roots.clone()))
            .and_then(|()| server.use_settings(settings))
        {
            eprintln!("ecad-mcp: {e}");
            return ExitCode::FAILURE;
        }
        let writes = if write { "allowed" } else { "off" };
        eprintln!("ecad-mcp: live on 127.0.0.1:{port} when the ECAD window answers, headless until then; writes {writes}");
        return run(&mut server, script);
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
    if let Err(e) = server
        .set_exchange_folder(std::path::Path::new(&read_root))
        .and_then(|()| server.set_roots(roots.clone()))
        .and_then(|()| server.use_settings(settings))
    {
        eprintln!("ecad-mcp: {e}");
        return ExitCode::FAILURE;
    }
    eprintln!("ecad-mcp: writes {}", if server.writes() { "on" } else { "off" });
    run(&mut server, script)
}

type Lines = Box<dyn BufRead + Send>;

/// The lines of a script: its file, inside the automation roots, or stdin.
fn lines_of(script: &Script, roots: Option<&Arc<file_access::AutomationRoots>>) -> Result<Lines, String> {
    let Some(file) = &script.file else { return Ok(Box::new(BufReader::new(std::io::stdin()))) };
    file_access::confine(roots, || file_access::check_read(file)).map_err(|e| format!("the script {file} is outside the automation roots: {e}"))?;
    let opened = std::fs::File::open(file).map_err(|e| format!("the script {file} cannot be read: {e}"))?;
    Ok(Box::new(BufReader::new(opened)))
}

/// Run the script, or with none serve a client until its input closes.
fn run(server: &mut EcadMcp, script: Option<(Lines, bool)>) -> ExitCode {
    let ended = match script {
        None => server.serve(BufReader::new(std::io::stdin()), std::io::stdout().lock()).map(|()| ExitCode::SUCCESS),
        Some((lines, keep_going)) => server.run_script(lines, std::io::stdout().lock(), keep_going).map(|done| {
            let ran = if done.ran == 1 { "1 command ran".to_string() } else { format!("{} commands ran", done.ran) };
            match (done.refused, done.stopped_at) {
                (0, _) => eprintln!("ecad-mcp: {ran}"),
                (_, Some(line)) => eprintln!("ecad-mcp: {ran}; stopped at line {line}, which was refused"),
                (n, None) => eprintln!("ecad-mcp: {ran}; {n} refused"),
            }
            if done.refused == 0 { ExitCode::SUCCESS } else { ExitCode::from(script::REFUSED) }
        }),
    };
    ended.unwrap_or_else(|e| {
        eprintln!("ecad-mcp: {e}");
        ExitCode::FAILURE
    })
}
