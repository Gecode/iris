//! Every form in which a reader spec nests reads at the documented maximum
//! and stops one level above it. The forms are those of
//! `conformance/nesting.toml`, which the C++ tests read too.
//!
//! The library runs on a thread with a small stack: in a debug build with the
//! 2 MiB of a thread that Rust starts, and in a release build with the 512 KiB
//! of a secondary thread on macOS and 1 MiB elsewhere. The commands run in
//! their own processes: on Unix with the 1 MiB stack that the main thread has
//! on Windows.
use gecode_iris_core::{Data, Failure, HostError, LanguageVersion, Params, Spec};
use gecode_iris_syntax::{FormatOptions, format};
use lsp_server::{Message, Notification, Request};
use serde_json::{Value, json};
use std::{
    io::{BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

/// How many threads share the forms.
const THREADS: usize = 4;

/// The stack on which the library must handle every form.
const STACK_BYTES: usize = if cfg!(debug_assertions) {
    2 << 20
} else if cfg!(target_os = "macos") {
    512 << 10
} else {
    1 << 20
};

/// A form of nesting.
struct Form(toml::Table);

impl Form {
    fn text(&self, key: &str) -> &str {
        self.0
            .get(key)
            .map_or("", |value| value.as_str().expect("a string"))
    }
    fn name(&self) -> &str {
        self.text("name")
    }
    /// The deepest nesting that the maximum admits.
    fn deepest(&self) -> usize {
        let deepest = self.0["deepest"].as_integer().expect("an integer");
        usize::try_from(deepest).expect("a depth")
    }
    /// What comes of the deepest reader spec.
    fn result(&self) -> &str {
        match self.text("result") {
            "" => "reads",
            result => result,
        }
    }
    /// Whether the deepest reader spec is accepted.
    fn accepted(&self) -> bool {
        !self.result().starts_with("E-")
    }
    /// The reader spec nested `depth` deep.
    fn spec(&self, depth: usize) -> String {
        let part = |key: &str, at: usize| {
            self.text(key)
                .replace("$i", &at.to_string())
                .replace("$p", &at.saturating_sub(1).to_string())
                .replace("$n", &depth.to_string())
        };
        let repeated = |key: &str| (1..=depth).map(|at| part(key, at)).collect::<String>();
        [
            part("before", 0),
            repeated("open"),
            part("inner", 0),
            repeated("close"),
            part("after", 0),
            repeated("again"),
            part("end", 0),
        ]
        .concat()
    }
    /// The input of the reader spec nested `depth` deep.
    fn input(&self, depth: usize) -> String {
        self.text("header").repeat(depth) + self.text("input")
    }
}

/// The forms of the table.
fn forms() -> Vec<Form> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/nesting.toml");
    let table: toml::Table = std::fs::read_to_string(path).unwrap().parse().unwrap();
    let forms = table["form"].as_array().expect("forms");
    let forms: Vec<_> = forms
        .iter()
        .map(|form| Form(form.as_table().expect("a form").clone()))
        .collect();
    assert!(!forms.is_empty());
    forms
}

/// Run `check` on each of `forms`, on threads with a stack of `STACK_BYTES`.
fn each(forms: &[Form], check: impl Fn(&Form) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(STACK_BYTES)
                    .spawn_scoped(scope, || {
                        while let Some(form) = forms.get(next.fetch_add(1, Ordering::Relaxed)) {
                            check(form);
                        }
                    })
                    .unwrap()
            })
            .collect();
        for thread in threads {
            thread.join().expect("every form passes");
        }
    });
}

/// Whether preparing `source` stops for its nesting.
fn stops(source: &str) -> bool {
    match Spec::parse(source.as_bytes(), "deep.iris") {
        Err(Failure::Host(HostError::Nesting(stop))) => {
            assert!(stop.spec_location().is_some());
            stop.to_string().contains("nested too deeply")
        }
        _ => false,
    }
}

/// Use every export of `data`.
fn export(data: &Data) {
    assert!(!data.to_json().unwrap().is_empty());
    // Most of the data has no dzn form, which must not take the stack either.
    let _ = data.to_dzn();
}

#[test]
fn every_form_reads_at_the_maximum_and_stops_above_it() {
    let forms = forms();
    each(&forms, |form| {
        let name = form.name();
        let deepest = form.deepest();
        let source = form.spec(deepest);
        format(
            source.as_bytes(),
            "deep.iris",
            LanguageVersion::SUPPORTED,
            FormatOptions::default(),
        )
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        match Spec::parse(source.as_bytes(), "deep.iris") {
            Ok(spec) => {
                assert!(form.accepted(), "{name} is not rejected");
                let params = Params::new();
                let input = form.input(deepest);
                if form.result() == "reads all" {
                    let instances = spec.read_all(input.as_bytes(), "input", &params);
                    let instances = instances.unwrap_or_else(|error| panic!("{name}: {error}"));
                    assert!(!instances.to_json().unwrap().is_empty());
                } else {
                    let data = spec.read(input.as_bytes(), "input", &params);
                    export(&data.unwrap_or_else(|error| panic!("{name}: {error}")));
                    // A read that fails unwinds from the innermost reader.
                    let _ = spec.read(format!("{input} 1 z").as_bytes(), "input", &params);
                }
            }
            Err(Failure::Language(error)) => {
                assert_eq!(error.code.as_str(), form.result(), "{name}: {error}");
            }
            Err(error) => panic!("{name}: {error}"),
        }
        assert!(stops(&form.spec(deepest + 1)), "{name} at the next level");
        assert!(stops(&form.spec(2_000)), "{name} far above the maximum");
    });
    println!("{} forms of nesting passed", forms.len());
}

/// The command line `program ARGUMENTS`. On Unix its main thread gets the
/// 1 MiB stack that a main thread has on Windows, where this changes nothing.
fn command(program: &str, arguments: &[&str]) -> Command {
    let mut command = if cfg!(unix) {
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", "ulimit -s 1024 && exec \"$0\" \"$@\"", program]);
        shell
    } else {
        Command::new(program)
    };
    command.args(arguments);
    command
}

/// The output of `program ARGUMENTS`, which must exit with `status`.
fn run(name: &str, program: &str, arguments: &[&str], status: i32) -> Output {
    let output = command(program, arguments).output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(status),
        "{name}: {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

const CLI: &str = env!("CARGO_BIN_EXE_iris-cli-under-test");
const DRIVER: &str = env!("CARGO_BIN_EXE_iris-driver");

#[test]
fn the_commands_run_the_deepest_specs_on_a_main_thread() {
    let directory = tempfile::tempdir().unwrap();
    each(&forms(), |form| {
        let name = form.name();
        let file = |suffix: &str, text: &str| -> PathBuf {
            let path = directory.path().join(name.replace(' ', "-") + suffix);
            std::fs::write(&path, text).unwrap();
            path
        };
        let deepest = form.deepest();
        let spec = file(".iris", &form.spec(deepest));
        let spec = spec.to_str().unwrap();
        let input = file(".txt", &form.input(deepest));
        let input = input.to_str().unwrap();
        let accepted = i32::from(!form.accepted());
        run(name, CLI, &["check", spec], accepted);
        // The status tells whether the layout changes.
        let formatted = command(CLI, &["fmt", "--check", spec]).output().unwrap();
        assert!(matches!(formatted.status.code(), Some(0 | 1)), "{name}");
        run(name, CLI, &["gen", "--lang", "rust", spec], accepted);
        run(name, DRIVER, &["parse", spec], accepted);
        if form.accepted() {
            let all = form.result() == "reads all";
            let selection: &[&str] = if all { &["--all"] } else { &[] };
            let read = ["read", spec, input, "--json"];
            let output = run(name, CLI, &[&read, selection].concat(), 0);
            assert!(!output.stdout.is_empty(), "{name}");
            let operation = if all { "read_all" } else { "read" };
            run(name, DRIVER, &[operation, spec, input], 0);
        }
        let above = file("-above.iris", &form.spec(deepest + 1));
        let above = above.to_str().unwrap();
        let output = run(name, CLI, &["check", above], 1);
        let message = String::from_utf8_lossy(&output.stderr);
        assert!(message.contains("nested too deeply"), "{name}: {message}");
        run(name, DRIVER, &["parse", above], 3);
    });
}

/// `iris lsp` on a main thread of 1 MiB, in a process of its own.
struct Server {
    child: std::process::Child,
    stdin: Option<std::process::ChildStdin>,
    stdout: BufReader<std::process::ChildStdout>,
    requests: i32,
}

impl Server {
    fn start() -> Self {
        let mut child = command(CLI, &["lsp"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut server = Self {
            stdin: child.stdin.take(),
            stdout: BufReader::new(child.stdout.take().unwrap()),
            child,
            requests: 0,
        };
        server.request("initialize", json!({"capabilities": {}}));
        server.notify("initialized", json!({}));
        server
    }
    fn send(&mut self, message: Message) {
        let stdin = self.stdin.as_mut().unwrap();
        message.write(stdin).unwrap();
        stdin.flush().unwrap();
    }
    fn receive(&mut self) -> Message {
        Message::read(&mut self.stdout)
            .unwrap()
            .expect("the server runs")
    }
    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.into(), params).into());
    }
    /// The result of the request `method`, which must succeed.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.requests += 1;
        let id = self.requests.into();
        self.send(Request::new(self.requests.into(), method.into(), params).into());
        loop {
            if let Message::Response(response) = self.receive() {
                assert_eq!(response.id, id);
                return response.response_result.unwrap_or_else(|error| {
                    panic!("{method}: {error:?}");
                });
            }
        }
    }
    /// The diagnostics of `uri`, which it publishes on each change.
    fn diagnostics(&mut self) -> Vec<Value> {
        loop {
            if let Message::Notification(notification) = self.receive()
                && notification.method == "textDocument/publishDiagnostics"
            {
                return notification.params["diagnostics"]
                    .as_array()
                    .unwrap()
                    .clone();
            }
        }
    }
}

#[test]
fn the_language_server_serves_the_deepest_specs_on_a_main_thread() {
    let mut server = Server::start();
    for (index, form) in forms().iter().enumerate() {
        let name = form.name();
        let deepest = form.deepest();
        for (depth, uri) in [
            (deepest, format!("untitled:deepest-{index}")),
            (deepest + 1, format!("untitled:above-{index}")),
        ] {
            let text = form.spec(depth);
            let end = text.lines().count();
            server.notify(
                "textDocument/didOpen",
                json!({"textDocument":
                    {"uri": uri, "languageId": "iris", "version": 1, "text": text}}),
            );
            let diagnostics = server.diagnostics();
            if depth > deepest {
                assert_eq!(diagnostics.len(), 1, "{name}: {diagnostics:?}");
                assert_eq!(diagnostics[0]["code"], "nesting-limit", "{name}");
            } else if form.accepted() {
                assert!(diagnostics.is_empty(), "{name}: {diagnostics:?}");
            } else {
                assert_eq!(diagnostics[0]["code"], form.result(), "{name}");
            }
            let document = json!({"uri": uri});
            let position = json!({"line": 0, "character": 0});
            let options = json!({"tabSize": 4, "insertSpaces": true});
            let range = json!({"start": position, "end": {"line": end, "character": 0}});
            for (method, params) in [
                (
                    "textDocument/documentSymbol",
                    json!({"textDocument": document}),
                ),
                (
                    "textDocument/foldingRange",
                    json!({"textDocument": document}),
                ),
                (
                    "textDocument/semanticTokens/full",
                    json!({"textDocument": document}),
                ),
                (
                    "textDocument/hover",
                    json!({"textDocument": document, "position": position}),
                ),
                (
                    "textDocument/completion",
                    json!({"textDocument": document, "position": position}),
                ),
                (
                    "textDocument/inlayHint",
                    json!({"textDocument": document, "range": range}),
                ),
                (
                    "textDocument/formatting",
                    json!({"textDocument": document, "options": options}),
                ),
            ] {
                server.request(method, params);
            }
            server.notify(
                "textDocument/didClose",
                json!({"textDocument": {"uri": uri}}),
            );
            assert!(server.diagnostics().is_empty(), "{name}");
        }
    }
    server.request("shutdown", Value::Null);
    server.notify("exit", Value::Null);
    drop(server.stdin.take());
    assert!(server.child.wait().unwrap().success());
}
