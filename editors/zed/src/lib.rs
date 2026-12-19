//! The Zed extension for Iris reader specs. Zed takes the grammars, the file
//! type and the queries from `extension.toml` and `languages/`; this crate
//! only tells Zed how to start the language server, `iris lsp`, and refuses
//! an `iris` that does not read Iris 1.0.

use zed_extension_api::{
    self as zed, Command, EnvVars, LanguageServerId, LanguageServerInstallationStatus, Result,
    Worktree,
    settings::{CommandSettings, LspSettings},
};

/// The language server's name in `extension.toml` and in Zed's `lsp` settings.
const SERVER: &str = "iris";

/// The language version that the grammars highlight and the server must read.
const LANGUAGE: &str = "1.0";

/// How to get a server, which ends both refusals.
const BUILD: &str = "Build it in rust/ of the Iris repository with \
    `cargo build --locked -p gecode-iris-cli --bin iris` and put it on PATH, \
    or set `lsp.iris.binary.path` in Zed's settings, then reopen the reader spec.";

/// What Zed shows when it finds no `iris` command to start.
fn missing_server() -> String {
    format!("The Iris language server needs the `iris` command, and none is on PATH. {BUILD}")
}

/// What Zed shows for an `iris` that does not read Iris 1.0; `answer` says
/// what `iris --version` did.
fn unsupported_server(command: &str, answer: &str) -> String {
    format!(
        "The Iris language server needs an `iris` that reads Iris {LANGUAGE}, \
         but `{command} --version` {answer}. {BUILD}"
    )
}

struct IrisExtension;

impl zed::Extension for IrisExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        // Unreadable settings count as none, so PATH is still searched.
        let configured = LspSettings::for_worktree(SERVER, worktree)
            .ok()
            .and_then(|settings| settings.binary);
        // Configured arguments mean a command that is not `iris` itself, such
        // as a wrapper, which `--version` would not describe.
        let check = configured
            .as_ref()
            .is_none_or(|binary| binary.arguments.is_none());
        let command = server_command(configured, || worktree.which("iris"), worktree.shell_env())
            .and_then(|command| {
                if check {
                    check_language(&command)?;
                }
                Ok(command)
            });
        let status = match &command {
            Ok(_) => LanguageServerInstallationStatus::None,
            Err(message) => LanguageServerInstallationStatus::Failed(message.clone()),
        };
        zed::set_language_server_installation_status(language_server_id, &status);
        command
    }
}

/// Runs `iris --version` in the server's environment, which the
/// `process:exec` capability in `extension.toml` allows, and refuses an
/// `iris` that does not list Iris 1.0.
fn check_language(server: &Command) -> Result<()> {
    let output = zed::process::Command::new(&server.command)
        .arg("--version")
        .envs(server.env.clone())
        .output()
        .map_err(|error| unsupported_server(&server.command, &format!("could not run: {error}")))?;
    match output.status {
        Some(0) => accept_version(&server.command, &String::from_utf8_lossy(&output.stdout)),
        Some(status) => Err(unsupported_server(
            &server.command,
            &format!("exited with status {status}"),
        )),
        None => Err(unsupported_server(
            &server.command,
            "was stopped by a signal",
        )),
    }
}

/// Accepts the output of `iris --version` when it lists Iris 1.0.
fn accept_version(command: &str, output: &str) -> Result<()> {
    if listed_languages(output).contains(&LANGUAGE) {
        return Ok(());
    }
    let answer = match output.lines().map(str::trim).find(|line| !line.is_empty()) {
        Some(line) => format!("printed `{line}`"),
        None => "printed nothing".to_owned(),
    };
    Err(unsupported_server(command, &answer))
}

/// The language versions that `iris --version` lists, as in
/// `iris 0.2.0 (languages: 0.1, 1.0)`; empty without a list.
fn listed_languages(output: &str) -> Vec<&str> {
    const OPENING: &str = "(languages: ";
    output
        .lines()
        .find_map(|line| {
            let start = line.find(OPENING)? + OPENING.len();
            let length = line[start..].find(')')?;
            Some(&line[start..start + length])
        })
        .map(|list| {
            list.split(',')
                .map(str::trim)
                .filter(|version| !version.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The command that starts the server: the configured binary, or else `iris`
/// on PATH, with the argument `lsp` unless the settings give others, and the
/// worktree's shell environment with the configured variables in place.
fn server_command(
    configured: Option<CommandSettings>,
    on_path: impl FnOnce() -> Option<String>,
    shell_env: EnvVars,
) -> Result<Command> {
    let (path, arguments, env) = match configured {
        Some(CommandSettings {
            path,
            arguments,
            env,
        }) => (path, arguments, env.unwrap_or_default()),
        None => (None, None, Default::default()),
    };
    let command = path.or_else(on_path).ok_or_else(missing_server)?;
    let mut variables = shell_env;
    variables.retain(|(name, _)| !env.contains_key(name));
    let mut configured_variables: EnvVars = env.into_iter().collect();
    configured_variables.sort();
    variables.extend(configured_variables);
    Ok(Command {
        command,
        args: arguments.unwrap_or_else(|| vec!["lsp".to_owned()]),
        env: variables,
    })
}

zed::register_extension!(IrisExtension);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn shell() -> EnvVars {
        vec![
            ("HOME".to_owned(), "/home/user".to_owned()),
            ("PATH".to_owned(), "/usr/bin".to_owned()),
        ]
    }

    fn pair(name: &str, value: &str) -> (String, String) {
        (name.to_owned(), value.to_owned())
    }

    #[test]
    fn starts_iris_lsp_from_path() {
        let command =
            server_command(None, || Some("/usr/local/bin/iris".to_owned()), shell()).unwrap();
        assert_eq!(command.command, "/usr/local/bin/iris");
        assert_eq!(command.args, ["lsp"]);
        assert_eq!(command.env, shell());
    }

    #[test]
    fn a_configured_binary_takes_precedence_over_path() {
        let configured = CommandSettings {
            path: Some("/opt/iris/bin/iris".to_owned()),
            arguments: None,
            env: Some(HashMap::from([
                pair("RUST_LOG", "debug"),
                pair("PATH", "/opt/iris/bin"),
            ])),
        };
        let command = server_command(
            Some(configured),
            || panic!("PATH is not searched when a path is configured"),
            shell(),
        )
        .unwrap();
        assert_eq!(command.command, "/opt/iris/bin/iris");
        assert_eq!(command.args, ["lsp"]);
        assert_eq!(
            command.env,
            [
                pair("HOME", "/home/user"),
                pair("PATH", "/opt/iris/bin"),
                pair("RUST_LOG", "debug"),
            ]
        );
    }

    #[test]
    fn configured_arguments_replace_lsp() {
        // For example a wrapper that starts the server itself.
        let configured = CommandSettings {
            path: Some("/usr/bin/env".to_owned()),
            arguments: Some(vec!["iris".to_owned(), "lsp".to_owned()]),
            env: None,
        };
        let command = server_command(Some(configured), || None, shell()).unwrap();
        assert_eq!(command.command, "/usr/bin/env");
        assert_eq!(command.args, ["iris", "lsp"]);
    }

    #[test]
    fn a_missing_server_explains_how_to_provide_one() {
        let error = server_command(None, || None, shell()).unwrap_err();
        assert_eq!(error, missing_server());
        for part in [
            "`iris`",
            "PATH",
            "cargo build --locked -p gecode-iris-cli --bin iris",
            "lsp.iris.binary.path",
        ] {
            assert!(error.contains(part), "the message lacks {part}");
        }
    }

    #[test]
    fn the_version_lists_the_languages() {
        assert_eq!(listed_languages("iris 0.2.0 (languages: 1.0)"), ["1.0"]);
        assert_eq!(listed_languages("iris 0.1.0 (languages: 0.1)"), ["0.1"]);
        assert_eq!(
            listed_languages("iris 0.2.0 (languages: 0.1, 1.0)\n"),
            ["0.1", "1.0"]
        );
        assert!(listed_languages("iris 0.1.0").is_empty());
        assert!(listed_languages("(languages: 1.0\n)").is_empty());
        assert!(listed_languages("\u{0}garbage\u{7f}").is_empty());
    }

    #[test]
    fn an_iris_that_reads_1_0_is_accepted() {
        assert_eq!(
            accept_version("iris", "iris 0.2.0 (languages: 1.0)\n"),
            Ok(())
        );
        assert_eq!(
            accept_version("iris", "iris 0.2.0 (languages: 0.1, 1.0)"),
            Ok(())
        );
    }

    #[test]
    fn an_iris_that_does_not_read_1_0_is_refused() {
        let error = accept_version(
            "/home/user/.cargo/bin/iris",
            "iris 0.1.0 (languages: 0.1)\n",
        )
        .unwrap_err();
        assert_eq!(
            error,
            unsupported_server(
                "/home/user/.cargo/bin/iris",
                "printed `iris 0.1.0 (languages: 0.1)`"
            )
        );
        for part in [
            "reads Iris 1.0",
            "`/home/user/.cargo/bin/iris --version` printed `iris 0.1.0 (languages: 0.1)`",
            "cargo build --locked -p gecode-iris-cli --bin iris",
            "lsp.iris.binary.path",
        ] {
            assert!(error.contains(part), "the message lacks {part}");
        }
        for output in ["iris 0.3.0 (languages: 1.0.1)", "iris 0.1.0", "garbage"] {
            assert!(
                accept_version("iris", output).is_err(),
                "{output} is accepted"
            );
        }
        assert!(
            accept_version("iris", "")
                .unwrap_err()
                .contains("printed nothing")
        );
    }
}
