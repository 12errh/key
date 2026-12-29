use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "key-cli-it-{}-{}-{}",
        tag,
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn command(args: &[&str], home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_key"));
    cmd.args(args)
        .env_remove("NO_COLOR")
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"));
    cmd
}

fn run(args: &[&str], home: &Path) -> Output {
    command(args, home).output().expect("run key")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn help_lists_flags_and_fits_eighty_columns() {
    let home = temp_dir("help");
    let output = run(&["--help"], &home);
    assert!(output.status.success(), "{}", stderr(&output));
    let help = stdout(&output);
    for flag in [
        "--theme",
        "--mode",
        "--time",
        "--words",
        "--quote",
        "--punctuation",
        "--numbers",
        "--live-stats",
        "--no-live-stats",
        "--animations",
        "--no-animations",
        "--text",
        "--file",
        "--no-save",
        "--themes",
        "--version",
    ] {
        assert!(help.contains(flag), "missing {flag}");
    }
    assert!(
        help.lines().all(|line| line.chars().count() <= 80),
        "help has a line wider than 80 columns"
    );
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn version_and_themes_work_without_a_terminal() {
    let home = temp_dir("info");
    let version = run(&["--version"], &home);
    assert!(version.status.success());
    assert_eq!(
        stdout(&version),
        format!("key {}\n", env!("CARGO_PKG_VERSION"))
    );

    let themes = run(&["--themes"], &home);
    assert!(themes.status.success());
    let text = stdout(&themes);
    assert!(!text.contains('\x1b'), "piped output must not contain ANSI");
    for theme in key::themes::THEMES {
        assert!(text.contains(theme.id), "missing theme {}", theme.id);
    }
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn invalid_arguments_exit_with_usage_code_two() {
    let home = temp_dir("errors");
    for args in [
        vec!["--bogus"],
        vec!["--mode", "zen"],
        vec!["--time", "17"],
        vec!["--words", "3"],
        vec!["--text"],
        vec!["--text", "one", "--file", "words.txt"],
        vec!["--text", "héllo"],
        vec!["--text", "   "],
    ] {
        let output = run(&args, &home);
        assert_eq!(
            output.status.code(),
            Some(2),
            "args {args:?}: {}",
            stderr(&output)
        );
        let err = stderr(&output);
        assert!(err.contains("Try 'key --help'."), "{args:?}: {err}");
    }
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn missing_custom_file_fails_cleanly_before_starting_the_tui() {
    let home = temp_dir("missing-file");
    let missing = home.join("does-not-exist.txt");
    let output = run(&["--file", missing.to_str().unwrap()], &home);
    assert_eq!(output.status.code(), Some(1));
    let err = stderr(&output);
    assert!(err.contains("cannot read --file"), "{err}");
    assert!(!err.contains("terminal"), "{err}");
    fs::remove_dir_all(&home).unwrap();
}

#[test]
fn empty_or_non_ascii_files_and_stdin_are_rejected_before_the_tui() {
    let home = temp_dir("bad-file");
    let file = home.join("notes.txt");

    fs::write(&file, "   \n\t  ").unwrap();
    let output = run(&["--file", file.to_str().unwrap()], &home);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("empty"), "{}", stderr(&output));

    fs::write(&file, "café").unwrap();
    let output = run(&["--file", file.to_str().unwrap()], &home);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("ASCII"), "{}", stderr(&output));

    let mut child = command(&["--file", "-"], &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("snowman ☃".as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("ASCII"), "{}", stderr(&output));
    assert!(!stderr(&output).contains("terminal"), "{}", stderr(&output));

    fs::remove_dir_all(&home).unwrap();
}
