use lsp_server::{Message, Notification, Request, Response};
use serde_json::{Value, json};
use std::{
    io::{BufReader, Read},
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// A guard against a hung server, not a performance bound.
const TIMEOUT: Duration = Duration::from_secs(60);

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn iris_lsp_serves_framed_stdio_and_exits_cleanly() {
    let mut child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_iris"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut stdin = child.0.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
    let mut stderr = child.0.stderr.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    let reader = thread::spawn(move || {
        loop {
            let result = Message::read(&mut stdout).map_err(|error| error.to_string());
            let finished = !matches!(result, Ok(Some(_)));
            if sender.send(result).is_err() || finished {
                break;
            }
        }
    });
    let errors = thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let receive = || {
        receiver
            .recv_timeout(TIMEOUT)
            .expect("timed out waiting for framed stdout")
            .expect("stdout must contain only LSP frames")
            .expect("unexpected stdout EOF")
    };
    Message::from(Request::new(
        1.into(),
        "initialize".into(),
        json!({"capabilities": {}}),
    ))
    .write(&mut stdin)
    .unwrap();
    let Message::Response(response) = receive() else {
        panic!("expected initialize response")
    };
    assert_eq!(response.id, 1.into());
    let capabilities = response.response_result.unwrap();
    assert_eq!(capabilities["capabilities"]["positionEncoding"], "utf-16");
    Message::from(Notification::new("initialized".into(), json!({})))
        .write(&mut stdin)
        .unwrap();
    Message::from(Notification::new("textDocument/didOpen".into(), json!({
        "textDocument": {"uri": "untitled:stdio", "languageId": "iris", "version": 1, "text": "x:unknown"}
    }))).write(&mut stdin).unwrap();
    let Message::Notification(notification) = receive() else {
        panic!("expected diagnostics")
    };
    assert_eq!(notification.method, "textDocument/publishDiagnostics");
    assert_eq!(notification.params["version"], 1);
    assert_eq!(
        notification.params["diagnostics"][0]["code"],
        "E-SOURCE-NAME"
    );
    Message::from(Request::new(2.into(), "shutdown".into(), Value::Null))
        .write(&mut stdin)
        .unwrap();
    let Message::Response(response) = receive() else {
        panic!("expected shutdown response")
    };
    assert_eq!(response.id, 2.into());
    assert_eq!(response.response_result.unwrap(), Value::Null);
    Message::from(Notification::new("exit".into(), ()))
        .write(&mut stdin)
        .unwrap();
    drop(stdin);
    assert!(receiver.recv_timeout(TIMEOUT).unwrap().unwrap().is_none());
    let deadline = Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "server did not terminate after exit"
        );
        thread::yield_now();
    };
    assert!(status.success(), "{status}");
    reader.join().unwrap();
    assert!(errors.join().unwrap().is_empty());
}

/// `iris lsp` on framed stdio, with the messages it has sent but no test
/// has taken yet.
struct Server {
    child: ChildGuard,
    stdin: Option<ChildStdin>,
    receiver: mpsc::Receiver<Result<Option<Message>, String>>,
    reader: Option<JoinHandle<()>>,
    errors: Option<JoinHandle<Vec<u8>>>,
    pending: Vec<Message>,
    next_id: i32,
}

impl Server {
    fn start(capabilities: Value) -> (Self, Value) {
        let mut child = ChildGuard(
            Command::new(env!("CARGO_BIN_EXE_iris"))
                .arg("lsp")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let stdin = child.0.stdin.take();
        let mut stdout = BufReader::new(child.0.stdout.take().unwrap());
        let mut stderr = child.0.stderr.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        let reader = thread::spawn(move || {
            loop {
                let result = Message::read(&mut stdout).map_err(|error| error.to_string());
                let finished = !matches!(result, Ok(Some(_)));
                if sender.send(result).is_err() || finished {
                    break;
                }
            }
        });
        let errors = thread::spawn(move || {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).unwrap();
            bytes
        });
        let mut server = Self {
            child,
            stdin,
            receiver,
            reader: Some(reader),
            errors: Some(errors),
            pending: Vec::new(),
            next_id: 1,
        };
        let initialized = server.request("initialize", json!({"capabilities": capabilities}));
        server.notify("initialized", json!({}));
        (server, initialized.response_result.unwrap())
    }

    fn send(&mut self, message: Message) {
        message.write(self.stdin.as_mut().unwrap()).unwrap();
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.into(), params).into());
    }

    fn request(&mut self, method: &str, params: Value) -> Response {
        let id = self.next_id;
        self.next_id += 1;
        self.send(Request::new(id.into(), method.into(), params).into());
        match self.receive(|message| matches!(message, Message::Response(r) if r.id == id.into())) {
            Message::Response(response) => response,
            _ => unreachable!(),
        }
    }

    fn diagnostics(&mut self, version: i32) -> Vec<Value> {
        let Message::Notification(notification) = self.receive(|message| {
            matches!(message, Message::Notification(n)
                if n.method == "textDocument/publishDiagnostics" && n.params["version"] == version)
        }) else {
            unreachable!()
        };
        notification.params["diagnostics"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn receive(&mut self, wanted: impl Fn(&Message) -> bool) -> Message {
        if let Some(index) = self.pending.iter().position(&wanted) {
            return self.pending.remove(index);
        }
        loop {
            let message = self
                .receiver
                .recv_timeout(TIMEOUT)
                .expect("timed out waiting for framed stdout")
                .expect("stdout must contain only LSP frames")
                .expect("unexpected stdout EOF");
            if wanted(&message) {
                return message;
            }
            self.pending.push(message);
        }
    }

    /// Shut down and exit, and require a clean exit without stderr output.
    fn shutdown(mut self) {
        let response = self.request("shutdown", Value::Null);
        assert_eq!(response.response_result.unwrap(), Value::Null);
        self.notify("exit", Value::Null);
        self.stdin.take();
        assert!(
            self.receiver
                .recv_timeout(TIMEOUT)
                .unwrap()
                .unwrap()
                .is_none()
        );
        let deadline = Instant::now() + TIMEOUT;
        let status = loop {
            if let Some(status) = self.child.0.try_wait().unwrap() {
                break status;
            }
            assert!(
                Instant::now() < deadline,
                "server did not terminate after exit"
            );
            thread::sleep(Duration::from_millis(10));
        };
        assert!(status.success(), "{status}");
        self.reader.take().unwrap().join().unwrap();
        let errors = self.errors.take().unwrap().join().unwrap();
        assert!(errors.is_empty(), "{}", String::from_utf8_lossy(&errors));
    }
}

fn file_uri(path: &Path) -> String {
    use std::fmt::Write;
    let path = path.to_str().unwrap();
    #[cfg(windows)]
    let path = path.replace('\\', "/");
    let mut uri = if cfg!(windows) { "file:///" } else { "file://" }.to_owned();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            write!(&mut uri, "%{byte:02X}").unwrap();
        }
    }
    uri
}

/// The UTF-16 position of byte `offset` of `text`.
fn position(text: &str, offset: usize) -> Value {
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let column = before.rsplit('\n').next().unwrap().encode_utf16().count();
    json!({"line": line, "character": column})
}

#[test]
fn iris_lsp_reads_a_bad_sample_and_navigates_through_a_partial_edit() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bad"), "1\n2 0 5 7 6\n").unwrap();
    std::fs::write(dir.path().join("good"), "1\n2 0 5 1 6\n").unwrap();
    let uri = file_uri(&dir.path().join("jobs é.iris"));
    let spec = include_str!(
        "../../../conformance/cases/1.0/spec-examples/README--opening-jobshop/spec.iris"
    );
    let text = format!("# iris: sample bad\n{spec}");
    let (mut server, _) = Server::start(json!({}));
    server.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": uri, "languageId": "iris", "version": 1, "text": text}}),
    );
    // The bad sample's error is at the bound in the spec, with the token in
    // the sample file as related information.
    let diagnostics = server.diagnostics(1);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let bound = text.find("0..<m").unwrap();
    assert_eq!(diagnostics[0]["code"], "E-INPUT-BOUNDS");
    assert_eq!(
        diagnostics[0]["range"],
        json!({"start": position(&text, bound), "end": position(&text, bound + 5)})
    );
    let related = &diagnostics[0]["relatedInformation"][0]["location"];
    assert_eq!(related["uri"], file_uri(&dir.path().join("bad")));
    assert_eq!(
        related["range"],
        json!({"start": {"line": 1, "character": 6}, "end": {"line": 1, "character": 7}})
    );
    // A partial edit: navigation keeps working before and after the
    // diagnostics are republished.
    let end = position(&text, text.len());
    server.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": uri, "version": 2}, "contentChanges": [
            {"range": {"start": end, "end": end}, "text": "check jobs."}
        ]}),
    );
    let partial = format!("{text}check jobs.");
    let declaration = partial.find("jobs:").unwrap();
    let definition = server.request(
        "textDocument/definition",
        json!({"textDocument": {"uri": uri}, "position": position(&partial, partial.len() - 3)}),
    );
    assert_eq!(
        definition.response_result.unwrap(),
        json!([{"uri": uri, "range": {
            "start": position(&partial, declaration),
            "end": position(&partial, declaration + 4)
        }}])
    );
    let completion = server.request(
        "textDocument/completion",
        json!({"textDocument": {"uri": uri}, "position": position(&partial, partial.len())}),
    );
    let labels: Vec<_> = completion
        .response_result
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect();
    assert!(labels.contains(&"steps".to_owned()), "{labels:?}");
    let diagnostics = server.diagnostics(2);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0]["code"], "E-SOURCE-SYNTAX");
    // The correction: the spec is whole again and the sample is good.
    let corrected = format!("# iris: sample good\n{spec}");
    server.notify(
        "textDocument/didChange",
        json!({"textDocument": {"uri": uri, "version": 3}, "contentChanges": [{"text": corrected}]}),
    );
    // The syntax error clears at once, and the sample read publishes again
    // with its outcome.
    assert_eq!(server.diagnostics(3), Vec::<Value>::new());
    assert_eq!(server.diagnostics(3), Vec::<Value>::new());
    let hints = server.request(
        "textDocument/inlayHint",
        json!({"textDocument": {"uri": uri}, "range": {
            "start": {"line": 0, "character": 0}, "end": {"line": 1, "character": 0}
        }}),
    );
    let hints = hints.response_result.unwrap();
    assert_eq!(hints[0]["position"], json!({"line": 0, "character": 19}));
    assert!(
        hints[0]["label"].as_str().unwrap().contains("2 fields"),
        "{hints}"
    );
    server.shutdown();
}
