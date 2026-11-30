//! Issue #250: the example `examples/neural.bas` trains a neural network on
//! 3 shapes and saves the networks to a JSON file. This test runs the text
//! view from an empty temporary directory, with the full path of the
//! program. Thus INSTALL must find `lib/` beside the program (issue #253),
//! and the JSON file does not go in the repository.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The SOUND queue sets the pace of the program, also with `--no-sound`
const TIME_LIMIT: Duration = Duration::from_secs(30);

/// Make an empty directory for the run
fn empty_temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_example_neural_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    dir
}

/// Run the binary in `dir` with no audio device, and give its stdout
fn run_in(dir: &Path, input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bbc-basic-interpreter"))
        .arg("--no-sound")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("binary starts");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input.as_bytes())
        .expect("input is written");
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        stdout
            .read_to_string(&mut text)
            .expect("stdout is readable");
        text
    });
    let deadline = Instant::now() + TIME_LIMIT;
    while child.try_wait().expect("child status").is_none() {
        if Instant::now() > deadline {
            child.kill().expect("child is killed");
            panic!("the example ran for more than {TIME_LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    reader.join().expect("reader thread ends")
}

/// The accuracy in percent on the results line of `shape`
fn accuracy(output: &str, shape: &str) -> f64 {
    let results = output.split("\nResults\n").nth(1).expect("a results table");
    let line = results
        .lines()
        .find(|line| line.split_whitespace().next() == Some(shape))
        .unwrap_or_else(|| panic!("no result for {shape}:\n{output}"));
    line.split_whitespace()
        .nth(1)
        .and_then(|value| value.trim_end_matches('%').parse().ok())
        .unwrap_or_else(|| panic!("no accuracy on {line:?}"))
}

#[test]
fn test_neural_example_learns_each_shape_and_reloads_the_model() {
    let dir = empty_temp_dir();
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/neural.bas");

    let output = run_in(&dir, &format!("CHAIN \"{}\"\n1\nEXIT\n", program.display()));

    assert!(!output.contains("Error"), "the example stopped:\n{output}");
    for shape in ["ring", "xor", "moons"] {
        let value = accuracy(&output, shape);
        assert!(
            value >= 95.0,
            "{shape} has an accuracy of {value}%:\n{output}"
        );
    }
    assert!(
        output.contains("The file has 3 models: ring xor moons"),
        "{output}"
    );
    assert!(
        output.contains("The loss is the same as before the save."),
        "{output}"
    );

    let text = std::fs::read_to_string(dir.join("neural_models.json")).expect("the file is there");
    let models: serde_json::Value = serde_json::from_str(&text).expect("the file is JSON");
    for shape in ["ring", "xor", "moons"] {
        let model = &models[shape];
        assert_eq!(model["w1"].as_array().map(Vec::len), Some(24), "{text}");
        assert_eq!(model["w2"].as_array().map(Vec::len), Some(8), "{text}");
        assert!(model["b2"].is_number(), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
