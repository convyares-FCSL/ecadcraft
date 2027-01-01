//! The command line of `ecad-mcp`.

use std::ffi::OsString;

use crate::Options;

/// Command-line usage.
pub const USAGE: &str = "usage: ecad-mcp --automation-read-root <dir> --automation-write-root <dir> [--write] [--agent <name>]\n\
                 [--connect <port>] [--launch] [--create] [--script <file> [--keep-going]] [<project.ecadproj>]\n\
       ecad-mcp --check-library <folder or file.ecadlib>... [--missing]\n\
       ecad-mcp --build-library <folder> <file.ecadlib>\n\
       ecad-mcp --write-library <file.ecadlib> <new folder>\n\n\
ECAD over MCP (JSON-RPC on stdin and stdout). Headless (no window) opens <project.ecadproj>; with no\n\
project, a new project that is never saved. Read-only unless --write is given.\n\
  --automation-read-root <dir>   the folder the agent's files may be read from (required). Drawings of panels from 3D\n\
                                 are read there, as in the folder for the 3D link\n\
  --automation-write-root <dir>  the folder the agent's files may be written to (required); with --write or\n\
                                 --create the project must lie in it, else in either root\n\
  --write          let the agent change the project through ECAD commands and save it\n\
  --agent <name>   record the agent's changes as `agent <name>` (default: the client's own name)\n\
  --connect <port> live: drive the ECAD window listening on 127.0.0.1:<port> (agent access on);\n\
                   headless until it answers, then bridged (ecad_connection says which)\n\
  --launch         with --connect: open the ECAD window when nothing answers\n\
  --create         create <project.ecadproj> (it must not exist yet) and save it before serving\n\
  --script <file>  run the commands of <file> (- for stdin) instead of serving, and end: one a line, its name\n\
                   and then its values as one JSON object (newpage {\"title\": \"Pumps\"}); # starts a comment.\n\
                   Each answers one line of JSON. Stops at the first refusal. The changes are `agent script`'s\n\
  --keep-going     with --script: go on after a refusal\n\
  --check-library <folder or file>...   check libraries, each with the others, print what is wrong, and end.\n\
                   Nothing is changed. --missing also counts what the parts do not give\n\
  --build-library <folder> <file>       check the source folder of a library, and make one file of it\n\
  --write-library <file> <folder>       write a library file out as text, to a folder that is new or empty\n\n\
A script's exit code: 0 every command ran; 1 ECAD could not do it (the project does not open, or\n\
a file cannot be read or written); 2 the command line is wrong; 3 a command was refused.\n\
The exit code for a library: 0 nothing is wrong, or only notes; 1 it cannot be opened or written; 2 the command\n\
line is wrong; 3 a library is refused, or something in it is left out.\n\n\
See docs/user/quick-start.md, and docs/agents/scripts.md for scripts.";

/// Refused: a root left out.
pub const ROOTS_NEEDED: &str = "ecad-mcp needs --automation-read-root <dir> and --automation-write-root <dir>: the folders the \
agent's project may be read from and written to";

/// The commands `--script` runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    /// Their file; `None` reads stdin (`-`).
    pub file: Option<String>,
    /// `--keep-going`: go on after a refused command.
    pub keep_going: bool,
}

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    /// Serve: open (or with `create`, create) `project` if given, else an unsaved project.
    Serve {
        project: Option<String>,
        create: bool,
        /// `--automation-read-root`: the folder files may be read from.
        read_root: String,
        /// `--automation-write-root`: the folder files may be written to.
        write_root: String,
        options: Options,
        /// `--connect <port>`: headless until the window answers, then bridged.
        connect: Option<u16>,
        /// `--launch`: open the window when nothing answers (needs `--connect`).
        launch: bool,
        /// `--script <file>`: run these commands instead of serving.
        script: Option<Script>,
    },
    /// Check libraries together, each a source folder or a file, and end.
    CheckLibrary {
        libraries: Vec<String>,
        /// `--missing`: say what the parts do not give, too.
        missing: bool,
    },
    /// Make the file `to` of the source folder `from`, and end.
    BuildLibrary {
        from: String,
        to: String,
    },
    /// Write the library file `from` out as text to the folder `to`, and end.
    WriteLibrary {
        from: String,
        to: String,
    },
    Help,
    Version,
}

/// Parse the command line (without the program name).
///
/// # Errors
/// A usage error, in words: an unknown option, `--agent` without a name, `--connect` without a
/// port from 1024 to 65535, `--launch` without `--connect`, `--create` without a project, `--script` without
/// a file, `--keep-going` without `--script`, more
/// than one project, `--check-library` with another option than `--missing`, `--build-library` or `--write-library` with anything but two names, a name that is not valid Unicode, or either automation root left out.
pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Invocation, String> {
    let mut project: Option<String> = None;
    let mut create = false;
    let mut options = Options::default();
    let mut connect = None;
    let mut launch = false;
    let (mut script, mut keep_going) = (None, false);
    let (mut read_root, mut write_root): (Option<String>, Option<String>) = (None, None);
    let mut args = args.into_iter().peekable();
    if args.next_if(|a| a == "--check-library").is_some() {
        return check_library(args);
    }
    if args.next_if(|a| a == "--build-library").is_some() {
        let [from, to] = two(args, "--build-library", "a folder and the file to make of it")?;
        return Ok(Invocation::BuildLibrary { from, to });
    }
    if args.next_if(|a| a == "--write-library").is_some() {
        let [from, to] = two(args, "--write-library", "a library file and a new folder")?;
        return Ok(Invocation::WriteLibrary { from, to });
    }
    while let Some(a) = args.next() {
        let Some(s) = a.to_str() else {
            return Err(format!("the argument {:?} is not valid Unicode", a.to_string_lossy()));
        };
        // `--automation-read-root <dir>` or `--automation-read-root=<dir>`, and the same for the write root.
        let root = |flag: &str, args: &mut dyn Iterator<Item = OsString>| -> Result<Option<String>, String> {
            let value = if s == flag {
                args.next().and_then(|n| n.into_string().ok())
            } else if let Some(v) = s.strip_prefix(flag).and_then(|r| r.strip_prefix('=')) {
                Some(v.to_string())
            } else {
                return Ok(None);
            };
            value.filter(|v| !v.trim().is_empty()).map(Some).ok_or_else(|| format!("{flag} needs a folder"))
        };
        if let Some(d) = root("--automation-read-root", &mut args)? {
            read_root = Some(d);
            continue;
        }
        if let Some(d) = root("--automation-write-root", &mut args)? {
            write_root = Some(d);
            continue;
        }
        match s {
            "--write" => options.write = true,
            "--create" => create = true,
            "--launch" => launch = true,
            "--keep-going" => keep_going = true,
            "--script" => match args.next().and_then(|n| n.into_string().ok()) {
                Some(f) if !f.trim().is_empty() => script = Some(f),
                _ => return Err("--script needs a file, or - for stdin".into()),
            },
            "--connect" => match args.next().and_then(|n| n.into_string().ok()).and_then(|n| n.trim().parse::<u16>().ok()) {
                Some(p) if p >= 1024 => connect = Some(p),
                _ => return Err("--connect needs a port from 1024 to 65535".into()),
            },
            "--agent" => match args.next().and_then(|n| n.into_string().ok()) {
                Some(n) if !n.trim().is_empty() => options.agent = Some(n),
                _ => return Err("--agent needs a name".into()),
            },
            "--check-library" | "--missing" => return Err(format!("{s} is for checking libraries: --check-library <folder or file>... goes alone")),
            "--build-library" | "--write-library" => return Err(format!("{s} goes alone, with what to read and what to write")),
            "--help" | "-h" => return Ok(Invocation::Help),
            "--version" | "-V" => return Ok(Invocation::Version),
            other if other.starts_with('-') => return Err(format!("unknown argument {other:?}")),
            path if project.is_none() => project = Some(path.to_string()),
            extra => return Err(format!("only one project file can be opened ({extra:?})")),
        }
    }
    if create && project.is_none() {
        return Err("--create needs a project file".into());
    }
    if launch && connect.is_none() {
        return Err("--launch needs --connect <port>".into());
    }
    if keep_going && script.is_none() {
        return Err("--keep-going needs --script <file>".into());
    }
    let script = script.map(|f| Script { file: (f != "-").then_some(f), keep_going });
    let (Some(read_root), Some(write_root)) = (read_root, write_root) else { return Err(ROOTS_NEEDED.into()) };
    Ok(Invocation::Serve { project, create, read_root, write_root, options, connect, launch, script })
}

/// The two arguments of `option`, which takes `what`.
fn two(args: impl Iterator<Item = OsString>, option: &str, what: &str) -> Result<[String; 2], String> {
    let args: Result<Vec<String>, OsString> = args.map(OsString::into_string).collect();
    let args = args.map_err(|a| format!("the argument {:?} is not valid Unicode", a.to_string_lossy()))?;
    if let Some(a) = args.iter().find(|a| a.starts_with('-') || a.trim().is_empty()) {
        return Err(format!("{option} takes {what}, not {a:?}"));
    }
    args.try_into().map_err(|_| format!("{option} needs {what}"))
}

fn check_library(args: impl Iterator<Item = OsString>) -> Result<Invocation, String> {
    let (mut libraries, mut missing) = (Vec::new(), false);
    for a in args {
        match a.into_string() {
            Err(a) => return Err(format!("the argument {:?} is not valid Unicode", a.to_string_lossy())),
            Ok(a) if a == "--missing" => missing = true,
            Ok(a) if a.starts_with('-') || a.trim().is_empty() => return Err(format!("--check-library takes libraries and --missing, not {a:?}")),
            Ok(a) => libraries.push(a),
        }
    }
    if libraries.is_empty() { Err("--check-library needs a folder or a file".into()) } else { Ok(Invocation::CheckLibrary { libraries, missing }) }
}
