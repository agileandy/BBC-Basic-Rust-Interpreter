//! Issue #254: the example `examples/mnist.bas` learns to read handwritten
//! digits from the MNIST files. These tests make small files in the MNIST
//! (IDX) format in a temporary directory, so they need no download. Each
//! "digit" k is a bar on rows 2k+3 and 2k+4, with some noise pixels.

use std::path::{Path, PathBuf};

use crate::common::run_in_dir;

const SIDE: usize = 28;

/// Make an empty temporary directory
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bbc_example_mnist_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir is created");
    dir
}

/// The pixels of one image of digit `label`, with noise from `seed`
fn image(label: u8, seed: &mut u32) -> Vec<u8> {
    let mut pixels = vec![0u8; SIDE * SIDE];
    for row in [2 * label as usize + 3, 2 * label as usize + 4] {
        for column in 4..24 {
            pixels[row * SIDE + column] = 255;
        }
    }
    for _ in 0..20 {
        *seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        pixels[(*seed >> 8) as usize % (SIDE * SIDE)] = 128;
    }
    pixels
}

/// Write an images file and a labels file with `count` images
fn write_set(dir: &Path, images: &str, labels: &str, count: u32, seed: &mut u32) {
    let mut image_bytes = Vec::new();
    for value in [2051, count, SIDE as u32, SIDE as u32] {
        image_bytes.extend_from_slice(&value.to_be_bytes());
    }
    let mut label_bytes = Vec::new();
    for value in [2049, count] {
        label_bytes.extend_from_slice(&value.to_be_bytes());
    }
    for index in 0..count {
        let label = (index % 10) as u8;
        image_bytes.extend(image(label, seed));
        label_bytes.push(label);
    }
    std::fs::write(dir.join(images), image_bytes).expect("images file is written");
    std::fs::write(dir.join(labels), label_bytes).expect("labels file is written");
}

/// Make the 4 MNIST files in `dir/data`
fn write_data(dir: &Path) {
    let data = dir.join("data");
    std::fs::create_dir_all(&data).expect("data dir is created");
    let mut seed = 7;
    write_set(
        &data,
        "train-images-idx3-ubyte",
        "train-labels-idx1-ubyte",
        200,
        &mut seed,
    );
    write_set(
        &data,
        "t10k-images-idx3-ubyte",
        "t10k-labels-idx1-ubyte",
        100,
        &mut seed,
    );
}

/// The CHAIN command with the full path of the program
fn chain() -> String {
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/mnist.bas");
    format!("CHAIN \"{}\"", program.display())
}

/// Run the program in `dir` with the answers, and give its output
fn run(dir: &Path, answers: &[&str]) -> String {
    let chain = chain();
    let mut commands = vec![chain.as_str()];
    commands.extend_from_slice(answers);
    commands.push("EXIT");
    let (_, output) = run_in_dir(dir, &commands);
    output
}

/// The names in `dir`, sorted
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .expect("dir is readable")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// The answers for a small, fast run on the files in `data`
const SMALL_RUN: [&str; 7] = [
    "data",
    "200",
    "100",
    "784 16:relu 10:softmax",
    "0.01",
    "50",
    "2",
];

#[test]
fn test_mnist_learns_the_digits_and_tests_on_images_it_did_not_see() {
    let dir = temp_dir("learn");
    write_data(&dir);

    let output = run(&dir, &SMALL_RUN);

    let names = names_in(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!output.contains("Error"), "the program stopped:\n{output}");
    assert_eq!(names, ["data"], "the run left files:\n{output}");
    assert!(
        output.contains("Network: 784 -> 16 relu -> 10 softmax"),
        "{output}"
    );
    assert!(
        output.contains("Epoch 2  100%") && output.contains("Epoch 2 done"),
        "no progress for epoch 2:\n{output}"
    );
    let line = output
        .lines()
        .find(|line| line.starts_with("Result:"))
        .unwrap_or_else(|| panic!("no result line:\n{output}"));
    let accuracy: f64 = line
        .split_whitespace()
        .find_map(|word| word.strip_suffix('%')?.parse().ok())
        .unwrap_or_else(|| panic!("no accuracy on {line:?}"));
    assert!(accuracy >= 90.0, "{output}");
    assert!(
        output.contains("correct"),
        "no test digit pictures:\n{output}"
    );
}

#[test]
fn test_mnist_shows_an_error_and_stops_when_the_folder_has_no_files() {
    let dir = temp_dir("missing");

    // run_in_dir panics if the interpreter does not end
    let output = run(&dir, &SMALL_RUN);

    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        output.contains("File not found: data/train-images-idx3-ubyte"),
        "{output}"
    );
    assert!(output.contains("Goodbye"), "EXIT did not run:\n{output}");
}

#[test]
fn test_mnist_shows_an_error_for_a_file_that_is_not_an_image_file() {
    let dir = temp_dir("bad_magic");
    write_data(&dir);
    std::fs::write(dir.join("data/train-images-idx3-ubyte"), [0u8; 64]).expect("file is written");

    let output = run(&dir, &SMALL_RUN);

    let names = names_in(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        output.contains("Not an MNIST images file: data/train-images-idx3-ubyte"),
        "{output}"
    );
    assert!(output.contains("Goodbye"), "EXIT did not run:\n{output}");
    assert_eq!(names, ["data"], "the run left files:\n{output}");
}
