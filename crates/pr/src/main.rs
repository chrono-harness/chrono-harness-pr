#![allow(unexpected_cfgs)]

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {

pub(crate) enum WriteStep<E> {
    Advance(usize),
    Flush,
    WriteZero,
    Retry,
    Failed(E),
}

/// File::write never reports more bytes than the supplied suffix.
pub(crate) fn write_step<E>(
    total: usize, written: usize, observation: Result<usize, (bool, E)>,
) -> (step: WriteStep<E>)
    requires
        written <= total,
        match observation { Ok(n) => n <= total - written, Err(_) => true },
    ensures
        match observation {
            Ok(n) => if written + n == total { step is Flush }
                else if n == 0 { step is WriteZero }
                else { step == WriteStep::<E>::Advance((written + n) as usize) },
            Err((interrupted, error)) => if interrupted { step is Retry }
                else { step == WriteStep::<E>::Failed(error) },
        },
        match step { WriteStep::Advance(next) => written < next < total, _ => true },
{
    match observation {
        Ok(n) => {
            let next = written + n;
            if next == total { WriteStep::Flush }
            else if n == 0 { WriteStep::WriteZero }
            else { WriteStep::Advance(next) }
        }
        Err((true, _)) => WriteStep::Retry,
        Err((false, error)) => WriteStep::Failed(error),
    }
}

pub(crate) fn publication_exit(business: u8, published: bool) -> (code: u8)
    ensures code == (if published { business } else { 2u8 }),
{
    if published { business } else { 2 }
}

/// Only the verifier owns --mock-gh. Without a receipt path the verifier
/// itself diagnoses the malformed invocation. None enters ordinary output.
pub(crate) fn offline<E, V: FnOnce() -> Result<(), E>, R: FnOnce() -> Result<u8, E>>(
    verify: bool, mock: bool, count: usize, check: V, replay: R,
) -> (out: Option<(u8, Option<E>)>)
    requires
        verify && (!mock || count < 3) ==> check.requires(()),
        verify && mock && count >= 3 ==> replay.requires(()),
    ensures
        out.is_none() == !verify,
        verify && mock && count >= 3 ==> match out {
            Some((code, None)) => replay.ensures((), Ok(code)),
            Some((code, Some(e))) => code == 1 && replay.ensures((), Err(e)),
            None => false,
        },
        verify && (!mock || count < 3) ==> exists|r: Result<(), E>| #[trigger] check.ensures((), r)
            && out == match r {
                Ok(()) => Some((0u8, None)),
                Err(e) => Some((1u8, Some(e))),
            },
{
    if !verify { return None; }
    if mock && count >= 3 {
        let result = replay();
        assert(replay.ensures((), result));
        match result {
            Ok(code) => Some((code, None)),
            Err(e) => Some((1, Some(e))),
        }
    } else {
        let result = check();
        assert(check.ensures((), result));
        match result {
            Ok(()) => Some((0, None)),
            Err(e) => Some((1, Some(e))),
        }
    }
}

pub(crate) enum Progress<E> {
    Continue(usize),
    Complete(usize, Result<(),E>),
}

/// One iteration of the real output loop. The OS may repeatedly interrupt
/// a write; only its successful byte counts can advance the cursor.
pub(crate) fn publish_step<E, Z:FnOnce() -> E, F:FnOnce() -> Result<(),E>>(
    total: usize, written: usize, observation: Result<usize,(bool,E)>, zero: Z, flush: F,
) -> (out: Progress<E>)
    requires written <= total, zero.requires(()), flush.requires(()),
        match observation { Ok(n) => n <= total - written, Err(_) => true },
    ensures match observation {
        Ok(n) => if written + n == total {
            match out { Progress::Complete(done,r) => done == total && flush.ensures((),r), _ => false }
        } else if n == 0 {
            match out { Progress::Complete(done,Err(e)) => done == written && zero.ensures((),e), _ => false }
        } else { out == Progress::<E>::Continue((written + n) as usize) },
        Err((true,_)) => out == Progress::<E>::Continue(written),
        Err((false,e)) => out == Progress::<E>::Complete(written, Err(e)),
    },
    match out {
        Progress::Continue(next) => written <= next <= total,
        Progress::Complete(done,r) => written <= done <= total && (r.is_ok() ==> done == total),
    },
{
    match write_step(total, written, observation) {
        WriteStep::Advance(next) => Progress::Continue(next),
        WriteStep::Retry => Progress::Continue(written),
        WriteStep::Flush => Progress::Complete(total, flush()),
        WriteStep::WriteZero => Progress::Complete(written, Err(zero())),
        WriteStep::Failed(error) => Progress::Complete(written, Err(error)),
    }
}

pub(crate) struct Failure<E> {
    pub(crate) business: u8,
    pub(crate) total: usize,
    pub(crate) written: usize,
    pub(crate) error: E,
}

pub(crate) fn finish<E>(business:u8, total:usize, written:usize, result:Result<(),E>)
    -> (out:(u8,Option<Failure<E>>))
    ensures match result {
        Ok(()) => out == (business, None),
        Err(e) => out == (2u8, Some(Failure { business, total, written, error:e })),
    },
{
    let code = publication_exit(business, result.is_ok());
    let failure = match result {
        Ok(()) => None,
        Err(error) => Some(Failure { business, total, written, error }),
    };
    (code, failure)
}

/// An early number failure owns the diagnostic even if there is no
/// trailing output. In all other cases publish the ordinary response.
pub(crate) fn final_output<E, F: FnOnce() -> (usize, Result<(), E>)>(
    number_failure: Option<(usize, usize, E)>, total: usize, publish: F,
) -> (out: (usize, usize, Result<(), E>))
    requires publish.requires(()),
    ensures match number_failure {
        Some((size, done, e)) => out == (size, done, Err(e)),
        None => out.0 == total && publish.ensures((), (out.1, out.2)),
    },
{
    match number_failure {
        Some((size, done, e)) => (size, done, Err(e)),
        None => {
            let (done, result) = publish();
            (total, done, result)
        }
    }
}
}

#[cfg(not(verus_keep_ghost))]
// verus-boundary c01649cbac43b36674989e9a7f81a9092551b53268b589e56b235a1938fc0c14 Open process streams and emit CLI output under the publication policy.
fn main() -> std::process::ExitCode {
    use std::fs::File;
    use std::io::{self, Write};
    use std::os::fd::AsFd;
    use std::process::ExitCode;

    let mut argv = std::env::args_os();
    chrono_pr::offline_contract::dispatch_fixture(&argv.next().unwrap());
    let args = argv.collect::<Vec<_>>();
    if let Some((code, diagnostic)) = offline(
        args.first()
            .is_some_and(|name| name == "verify-contribution-queue"),
        args.get(1).is_some_and(|mode| mode == "--mock-gh"),
        args.len(),
        || chrono_pr::offline_contract::verify(&args[1..]),
        || {
            let forwarded: Vec<_> = args[3..]
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            chrono_pr::offline_contract::replay_mock(&forwarded, std::path::Path::new(&args[2]))
                .map(|code| code as u8)
        },
    ) {
        if let Some(error) = diagnostic {
            eprintln!("{error}");
        }
        return ExitCode::from(code);
    }

    // Stdout's standard wrapper can silently accept a bad descriptor. Both
    // the early number and the final output need the actual write result.
    let publish = |bytes: &[u8]| -> (usize, io::Result<()>) {
        let descriptor = io::stdout().as_fd().try_clone_to_owned().map(File::from);
        let mut stdout = match descriptor {
            Ok(file) => file,
            Err(error) => return (0, Err(error)),
        };
        let mut written = 0;
        loop {
            let observation = stdout
                .write(&bytes[written..])
                .map_err(|error| (error.kind() == io::ErrorKind::Interrupted, error));
            match publish_step(
                bytes.len(),
                written,
                observation,
                || io::ErrorKind::WriteZero.into(),
                || stdout.flush(),
            ) {
                Progress::Continue(next) => written = next,
                Progress::Complete(done, result) => return (done, result),
            }
        }
    };
    let mut number_failure = None;
    let result = chrono_pr::run_with_open_number(&args, |number| {
        let text = format!("{number}\n");
        let (written, status) = publish(text.as_bytes());
        status.map_err(|error| {
            let diagnostic = io::Error::other(error.to_string());
            number_failure = Some((text.len(), written, error));
            diagnostic
        })
    });
    let (total, written, status) = final_output(number_failure, result.stdout.len(), || {
        publish(result.stdout.as_bytes())
    });
    if !result.stderr.is_empty() {
        let _ = io::stderr().lock().write_all(result.stderr.as_bytes());
    }
    let (exit, failure) = finish(result.exit_code, total, written, status);
    if let Some(failure) = failure {
        let event = serde_json::json!({"event":"pr.output_publication_failed",
            "stream":"stdout","published_bytes":failure.written,"output_bytes":failure.total,
            "operation_exit_code":failure.business,"native_code":failure.error.raw_os_error(),"error":failure.error.to_string()});
        let _ = writeln!(io::stderr().lock(), "{event}");
    }
    ExitCode::from(exit)
}
