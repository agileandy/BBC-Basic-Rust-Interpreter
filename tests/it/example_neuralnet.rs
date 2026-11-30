//! The example `examples/neuralnet.bas` trains a neural network with a shape
//! from the user: the number of inputs, the hidden layers, the outputs and
//! the activation of each layer. The program writes the code of the layers
//! to a temporary library and installs it. These tests run the program in a
//! temporary directory with a link to `examples`, and give the answers to
//! its prompts on stdin.

use std::path::{Path, PathBuf};

use crate::common::run_in_dir;

/// Make an empty directory with a link to the examples of the repository
fn temp_dir_with_examples(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bbc_example_neuralnet_{name}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    std::os::unix::fs::symlink(examples, dir.join("examples")).expect("link is made");
    dir
}

/// Run the program with the answers, and give its output. The directory
/// must have only the link to `examples` after the run.
fn run_program(name: &str, answers: &[&str]) -> String {
    let dir = temp_dir_with_examples(name);
    let mut commands = vec!["CHAIN \"examples/neuralnet.bas\""];
    commands.extend_from_slice(answers);
    commands.push("EXIT");
    let (_, output) = run_in_dir(&dir, &commands);
    let left: Vec<_> = std::fs::read_dir(&dir)
        .expect("temp dir is readable")
        .map(|entry| entry.expect("entry").file_name())
        .collect();
    assert_eq!(left, ["examples"], "the run left files:\n{output}");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!output.contains("Error"), "the program stopped:\n{output}");
    output
}

/// The number after `label` on the result line
fn result_value(output: &str, label: &str) -> f64 {
    let line = output
        .lines()
        .find(|line| line.contains("Result:"))
        .unwrap_or_else(|| panic!("no result line:\n{output}"));
    let mut words = line.split_whitespace();
    words
        .find(|word| *word == label)
        .and_then(|_| words.next())
        .and_then(|value| value.trim_end_matches('%').parse().ok())
        .unwrap_or_else(|| panic!("no {label} on {line:?}"))
}

#[test]
fn test_neuralnet_learns_parity_with_the_default_network() {
    let output = run_program("parity", &["1", "", "", ""]);

    assert!(
        output.contains("Network: 6 -> 24 tanh -> 1 sigmoid"),
        "{output}"
    );
    assert_eq!(result_value(&output, "accuracy"), 100.0, "{output}");
}

#[test]
fn test_neuralnet_learns_a_spiral_of_3_classes_with_a_softmax_output() {
    let output = run_program("spiral", &["2", "2 12:tanh 3:softmax", "0.05", "200"]);

    assert!(output.contains("-> 3 softmax"), "{output}");
    assert!(result_value(&output, "accuracy") >= 95.0, "{output}");
}

#[test]
fn test_neuralnet_fits_a_sine_curve_with_a_linear_output() {
    let output = run_program("sine", &["3", "1 8:tanh 8:tanh 1:linear", "0.03", "300"]);

    assert!(output.contains("-> 1 linear"), "{output}");
    assert!(result_value(&output, "loss") < 0.01, "{output}");
}

#[test]
fn test_neuralnet_trains_a_shape_from_the_user_with_3_hidden_layers() {
    let output = run_program(
        "custom",
        &["1", "5 24:relu 12:sigmoid 8:tanh 1:sigmoid", "0.02", "400"],
    );

    assert!(
        output.contains("Network: 5 -> 24 relu -> 12 sigmoid -> 8 tanh -> 1 sigmoid"),
        "{output}"
    );
    assert!(
        output.contains("32 examples"),
        "parity of 5 bits has 32 examples:\n{output}"
    );
    assert_eq!(result_value(&output, "accuracy"), 100.0, "{output}");
}

#[test]
fn test_neuralnet_asks_again_after_a_bad_activation_name() {
    let output = run_program("bad", &["1", "6 24:tanx 1:sigmoid", "", "", ""]);

    assert!(output.contains("Unknown activation: tanx"), "{output}");
    assert!(
        output.contains("Network: 6 -> 24 tanh -> 1 sigmoid"),
        "{output}"
    );
}

/// Make an empty directory with no link to `examples`
fn empty_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bbc_example_neuralnet_{name}_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    dir
}

/// The CHAIN command with the full path of the program
fn chain_full_path() -> String {
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/neuralnet.bas");
    format!("CHAIN \"{}\"", program.display())
}

#[test]
fn test_neuralnet_runs_from_a_folder_that_is_not_the_repository() {
    let dir = empty_temp_dir("other_folder");
    let chain = chain_full_path();

    let (_, output) = run_in_dir(&dir, &[&chain, "1", "", "", "", "EXIT"]);

    let left = std::fs::read_dir(&dir)
        .expect("temp dir is readable")
        .count();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!output.contains("Error"), "the program stopped:\n{output}");
    assert_eq!(result_value(&output, "accuracy"), 100.0, "{output}");
    assert_eq!(left, 0, "the run left files:\n{output}");
}

#[test]
fn test_neuralnet_shows_an_error_and_stops_when_it_cannot_write_its_layer_code() {
    use std::os::unix::fs::PermissionsExt;
    let dir = empty_temp_dir("read_only");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555))
        .expect("permissions are set");
    let chain = chain_full_path();

    // run_in_dir panics if the interpreter does not end
    let (_, output) = run_in_dir(&dir, &[&chain, "1", "", "", "", "EXIT"]);

    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755))
        .expect("permissions are set");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(output.contains("Error"), "no error message:\n{output}");
    assert!(output.contains("Goodbye"), "EXIT did not run:\n{output}");
}
