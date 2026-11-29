#![forbid(unsafe_code)]
//! `swell`, the shell of the engine (`docs/design/quality-and-comparison.md` § 7): runs one
//! script, from a file or from `-e`, or one module file with its static imports (`--module`),
//! and exits with a status per outcome. It is a host, not the engine: it reads the files,
//! writes standard output and standard error, answers the clock and interrupts a run after
//! `--timeout`; the engine keeps no ambient authority.
//!
//! `swell [flags] <file.js>`, `swell [flags] -e <source>` or `swell [flags] --module
//! <file.mjs>`. The flags and the exit statuses are [`args::USAGE`].

mod args;
mod shell;

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::thread;

use args::{Command, Script};
use shell::Program;

fn main() -> ExitCode {
    let command = match args::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => return usage_error(&message),
    };
    let options = match command {
        Command::Help => {
            print!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Command::Version => {
            println!("swell {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Command::Run(options) => options,
    };
    let program = match options.script {
        Script::Source(text) => Program::Script(text),
        Script::File(path) => match text(&path, std::fs::read(&path)) {
            Ok(text) => Program::Script(text),
            Err(code) => return code,
        },
        Script::ModuleFile(path) => match module(&path) {
            Ok(program) => program,
            Err(code) => return code,
        },
    };
    let (limits, timeout) = (options.limits, options.timeout);
    let stack = limits.min_stack_bytes();
    let spawned = thread::Builder::new()
        .name("swell".to_string())
        .stack_size(stack)
        .spawn(move || shell::run(&program, limits, timeout));
    let code = match spawned {
        Ok(handle) => match handle.join() {
            Ok(code) => code,
            Err(_) => {
                eprintln!("swell: the run panicked");
                shell::FAULT
            }
        },
        Err(error) => {
            return usage_error(&format!(
                "cannot start a thread with {stack} bytes of stack for these limits: {error}"
            ));
        }
    };
    ExitCode::from(code)
}

/// The module file `path` names, with its canonical path, which becomes the module's
/// [[HostDefined]] and the path the loader resolves its imports against. A path that does not
/// resolve is a file that cannot be read.
fn module(path: &Path) -> Result<Program, ExitCode> {
    let canonical = std::fs::canonicalize(path).map_err(|error| cannot_read(path, &error))?;
    let text = text(path, std::fs::read(&canonical))?;
    Ok(Program::Module {
        text,
        path: canonical,
    })
}

/// The text of the file `path` names, read as `bytes`; a file that cannot be read or is not
/// UTF-8 is a usage error.
fn text(path: &Path, bytes: io::Result<Vec<u8>>) -> Result<String, ExitCode> {
    let bytes = bytes.map_err(|error| cannot_read(path, &error))?;
    String::from_utf8(bytes).map_err(|_| usage_error(&format!("{} is not UTF-8", path.display())))
}

fn cannot_read(path: &Path, error: &io::Error) -> ExitCode {
    usage_error(&format!("cannot read {}: {error}", path.display()))
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("swell: {message}");
    eprintln!(
        "usage: swell [flags] <file.js> | swell [flags] -e <source> | swell [flags] --module <file.mjs>; swell --help names the flags"
    );
    ExitCode::from(args::USAGE_ERROR)
}
