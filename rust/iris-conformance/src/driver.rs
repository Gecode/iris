use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::case::{Case, Operation, OutputFormat};
use crate::process::Driver;

#[derive(Debug)]
pub struct DriverCommand {
    words: Vec<String>,
}

#[derive(Debug)]
pub struct DriverOutput {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Debug)]
pub struct DriverFailure {
    pub message: String,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl DriverCommand {
    pub fn parse(command: &str) -> Result<Self, String> {
        let words = shell_words::split(command).map_err(|error| error.to_string())?;
        if words.first().is_none_or(String::is_empty) {
            return Err("driver command must name an executable".into());
        }
        Ok(Self { words })
    }

    pub fn invoke(
        &self,
        case: &Case,
        version: &str,
        timeout: Duration,
    ) -> Result<DriverOutput, DriverFailure> {
        let mut command = self.command();
        command.args(arguments(case, version));
        capture(&mut command, timeout)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.words[0]);
        command.args(&self.words[1..]);
        command
    }
}

/// The arguments of a driver for the request that `case` makes.
fn arguments(case: &Case, version: &str) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = vec![case.operation.as_str().into(), (&case.spec).into()];
    arguments.extend(case.input.iter().map(OsString::from));
    let mut option = |name: &str, value: OsString| arguments.extend([name.into(), value]);
    if let Some(params) = &case.params {
        option("--params", params.into());
    }
    let version = case.requested_version.as_deref().unwrap_or(version);
    option("--version", version.into());
    if let Some(selector) = &case.selector {
        let selector = serde_json::to_string(selector).expect("selector serializes");
        option("--selector", selector.into());
    }
    for library in &case.libraries {
        option("--library", library.into());
    }
    if case.operation == Operation::Catalog {
        let dzn = case.output == OutputFormat::Dzn;
        option("--format", if dzn { "dzn" } else { "json" }.into());
    }
    arguments
}

/// A driver process that answers many requests, for an implementation whose
/// start costs far more than a request, such as one on the JVM. It reads the
/// arguments of one request per line, as a JSON array of strings, and answers
/// each with one line of JSON: the `status` that the driver would exit with,
/// and what it would write to `stdout` and `stderr`. This is a convention of
/// the comparison alone and no part of the driver protocol.
///
/// The process starts with the first request, and again after one that it did
/// not answer in time.
#[derive(Debug)]
pub struct DriverServer<'a> {
    command: &'a DriverCommand,
    running: Option<Running>,
}

#[derive(Debug)]
struct Running {
    requests: ChildStdin,
    answers: mpsc::Receiver<std::io::Result<String>>,
    process: Driver,
}

/// What a [`DriverServer`] answers to one request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriverAnswer {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
}

impl<'a> DriverServer<'a> {
    pub fn new(command: &'a DriverCommand) -> Self {
        Self {
            command,
            running: None,
        }
    }

    pub fn invoke(
        &mut self,
        case: &Case,
        version: &str,
        timeout: Duration,
    ) -> Result<DriverAnswer, DriverFailure> {
        let answer = self.request(case, version, timeout);
        if answer.is_err() {
            // Dropping the process kills it.
            self.running = None;
        }
        answer.map_err(|message| DriverFailure {
            message,
            stdout: Vec::new(),
            stderr: Vec::new(),
        })
    }

    fn request(
        &mut self,
        case: &Case,
        version: &str,
        timeout: Duration,
    ) -> Result<DriverAnswer, String> {
        let arguments: Vec<String> = arguments(case, version)
            .into_iter()
            .map(|argument| argument.into_string().map_err(|_| "a path is not UTF-8"))
            .collect::<Result<_, _>>()?;
        let mut line = serde_json::to_string(&arguments).expect("strings serialize");
        line.push('\n');
        let running = match &mut self.running {
            Some(running) => running,
            none => none.insert(Running::start(self.command)?),
        };
        running
            .requests
            .write_all(line.as_bytes())
            .map_err(|error| format!("could not write to the driver: {error}"))?;
        match running.answers.recv_timeout(timeout) {
            Ok(Ok(answer)) => serde_json::from_str(&answer)
                .map_err(|error| format!("the driver's answer is invalid: {error}")),
            Ok(Err(error)) => Err(format!("could not read the driver's answer: {error}")),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                Err(format!("timeout after {} seconds", timeout.as_secs_f64()))
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                Err("the driver ended without an answer".into())
            }
        }
    }
}

impl Running {
    fn start(command: &DriverCommand) -> Result<Self, String> {
        // What the process itself says, such as why it cannot start, is for
        // whoever runs the comparison.
        let mut process = Driver::spawn(
            command
                .command()
                .stdin(Stdio::piped())
                .stdout(Stdio::piped()),
        )
        .map_err(|error| format!("could not spawn driver: {error}"))?;
        let requests = process.child.stdin.take().expect("stdin is piped");
        let output = BufReader::new(process.child.stdout.take().expect("stdout is piped"));
        let (sender, answers) = mpsc::channel();
        thread::spawn(move || {
            for line in output.lines() {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        Ok(Self {
            requests,
            answers,
            process,
        })
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.process.kill();
    }
}

#[derive(Clone, Copy)]
enum Stream {
    Stdout,
    Stderr,
}

enum PipeEvent {
    Bytes(Stream, Vec<u8>),
    Finished(Stream, Result<(), String>),
}

fn spawn_pipe_reader(
    mut pipe: impl Read + Send + 'static,
    stream: Stream,
    sender: mpsc::Sender<PipeEvent>,
) {
    thread::spawn(move || {
        let mut buffer = [0; 8192];
        let result = loop {
            match pipe.read(&mut buffer) {
                Ok(0) => break Ok(()),
                Ok(count) => {
                    if sender
                        .send(PipeEvent::Bytes(stream, buffer[..count].to_vec()))
                        .is_err()
                    {
                        return;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => break Err(error.to_string()),
            }
        };
        let _ = sender.send(PipeEvent::Finished(stream, result));
    });
}

fn capture(command: &mut Command, timeout: Duration) -> Result<DriverOutput, DriverFailure> {
    let started = Instant::now();
    let mut driver = Driver::spawn(
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .map_err(|error| DriverFailure {
        message: format!("could not spawn driver: {error}"),
        stdout: Vec::new(),
        stderr: Vec::new(),
    })?;
    let child = &mut driver.child;
    let (sender, receiver) = mpsc::channel();
    spawn_pipe_reader(
        child.stdout.take().expect("stdout configured as piped"),
        Stream::Stdout,
        sender.clone(),
    );
    spawn_pipe_reader(
        child.stderr.take().expect("stderr configured as piped"),
        Stream::Stderr,
        sender,
    );
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut finished = [false; 2];
    let mut status = None;
    let failure = loop {
        match child.try_wait() {
            Ok(result) => status = result.or(status),
            Err(error) => break format!("could not wait for driver: {error}"),
        }
        let remaining = timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            break format!(
                "timeout after {} seconds (including pipe completion)",
                timeout.as_secs_f64()
            );
        }
        if let Some(status) = status
            && finished == [true, true]
        {
            return Ok(DriverOutput {
                status,
                stdout,
                stderr,
            });
        }
        match receiver.recv_timeout(remaining.min(Duration::from_millis(5))) {
            Ok(PipeEvent::Bytes(Stream::Stdout, bytes)) => stdout.extend(bytes),
            Ok(PipeEvent::Bytes(Stream::Stderr, bytes)) => stderr.extend(bytes),
            Ok(PipeEvent::Finished(stream, result)) => {
                let index = match stream {
                    Stream::Stdout => 0,
                    Stream::Stderr => 1,
                };
                finished[index] = true;
                if let Err(error) = result {
                    break format!(
                        "could not read {}: {error}",
                        if index == 0 { "stdout" } else { "stderr" }
                    );
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // Both streams have completed; avoid spinning while the child exits.
                thread::sleep(remaining.min(Duration::from_millis(5)));
            }
        }
    };
    let mut message = failure;
    // A driver that ended can leave a descendant that holds its pipes.
    if let Err(error) = driver.kill()
        && status.is_none()
    {
        message.push_str(&format!("; could not kill the driver: {error}"));
    }
    // Reader threads own their pipes. Never join a descendant-held pipe after the deadline.
    Err(DriverFailure {
        message,
        stdout,
        stderr,
    })
}
