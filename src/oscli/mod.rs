//! The star commands (issue #29): a line `*CAT` at the prompt, a `*` statement
//! in a program, and the OSCLI statement all come to `run_command`.
//!
//! The rules of the text are those of the OSCLI handler of MOS 1.20 (TobyLobster
//! disassembly, chapter 12): the spaces and `*` characters at the start are
//! not part of the command, a `|` starts a comment, a name matches in any
//! letter case, and a full stop ends an abbreviation, such as `*C.` for
//! `*CAT`. The first name of the table that matches wins.
//!
//! The commands are a fixed table of safe commands. No command starts a
//! process, and no text goes to a shell. Each other command gives the MOS
//! error "Bad command" (ERR 254), which ON ERROR can trap. `*SAVE`, `*LOAD`
//! and `*RUN` with memory addresses need machine code memory, which this
//! interpreter does not have (issue #27), so they are Bad command too.

use crate::error::{BBCBasicError, Result};
use crate::executor::Executor;

/// The commands of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    /// `*CAT [directory]` and `*. [directory]`: list the program files
    Cat,
    /// `*FX a[,x[,y]]`: an OSBYTE call
    Fx,
    /// `*HELP`: the name and the version of the interpreter
    Help,
    /// `*DELETE file`: remove one file
    Delete,
    /// `*DIR directory`: change the working directory of the interpreter
    Dir,
    /// `*TAPE`, `*DISC`, `*DISK`, `*DRIVE` and `*OPT` select a filing system
    /// or set its options. `*TV` and `*MOTOR` set the hardware, and `*KEY`
    /// defines a function key, which this interpreter does not have. They
    /// have no effect here.
    NoEffect,
    /// A MOS command that this interpreter cannot do: Bad command. Its name
    /// is in the table so that an abbreviation selects it as in the MOS.
    Unsupported,
}

/// The names in the order of the search. The MOS commands come first, in the
/// order of the table of MOS 1.20 (chapter 12, section 4), so that `*C.` is
/// `*CAT` and `*T.` is `*TAPE`. Then the commands of the disc filing system
/// come, with `DELETE` before `DIR` as in DFS.
const TABLE: &[(&str, Command)] = &[
    (".", Command::Cat),
    ("FX", Command::Fx),
    ("BASIC", Command::Unsupported),
    ("CAT", Command::Cat),
    ("CODE", Command::Unsupported),
    ("EXEC", Command::Unsupported),
    ("HELP", Command::Help),
    ("KEY", Command::NoEffect),
    ("LOAD", Command::Unsupported),
    ("LINE", Command::Unsupported),
    ("MOTOR", Command::NoEffect),
    ("OPT", Command::NoEffect),
    ("RUN", Command::Unsupported),
    ("ROM", Command::Unsupported),
    ("SAVE", Command::Unsupported),
    ("SPOOL", Command::Unsupported),
    ("TAPE", Command::NoEffect),
    ("TV", Command::NoEffect),
    ("DELETE", Command::Delete),
    ("DIR", Command::Dir),
    ("DISC", Command::NoEffect),
    ("DISK", Command::NoEffect),
    ("DRIVE", Command::NoEffect),
];

/// Run one star command. The text can start with spaces and `*` characters.
/// As in the MOS, a carriage return ends the text.
pub fn run_command(executor: &mut Executor, text: &str) -> Result<()> {
    let text = text.split('\r').next().unwrap_or_default();
    let text = text.trim_start_matches([' ', '*']);
    if text.trim().is_empty() || text.starts_with('|') {
        return Ok(());
    }
    let (command, argument) = find_command(text).ok_or(BBCBasicError::BadCommand)?;
    let argument = argument.trim_start_matches(' ');
    match command {
        Command::Cat => catalog_files(executor, directory_argument(argument)),
        Command::Fx => {
            let (a, x, y) = fx_arguments(argument).ok_or(BBCBasicError::BadCommand)?;
            osbyte(executor, a, x, y)
        }
        Command::Help => {
            executor.write_text(&format!(
                "BBC BASIC Interpreter {}\n",
                env!("CARGO_PKG_VERSION")
            ));
            Ok(())
        }
        Command::Delete => delete_file(path_argument(argument)),
        Command::Dir => change_directory(path_argument(argument)),
        Command::NoEffect => Ok(()),
        Command::Unsupported => Err(BBCBasicError::BadCommand),
    }
}

/// Find the command of the text, and the text after its name. A name
/// matches if each letter matches in any case, and the character after it
/// is not a letter. A full stop after one character or more of the name
/// (or at the start) is an abbreviation of the name.
fn find_command(text: &str) -> Option<(Command, &str)> {
    TABLE.iter().find_map(|&(name, command)| {
        let mut rest = text;
        for expected in name.chars() {
            if let Some(after) = rest.strip_prefix('.') {
                return Some((command, after));
            }
            let mut chars = rest.chars();
            if !chars.next()?.eq_ignore_ascii_case(&expected) {
                return None;
            }
            rest = chars.as_str();
        }
        if rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        Some((command, rest))
    })
}

/// The path of an argument: the text with no spaces at its end, and with no
/// quotation marks around it.
fn path_argument(argument: &str) -> &str {
    let argument = argument.trim_end();
    argument
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(argument)
}

/// The directory of a `*CAT` argument. A drive of a BBC Micro, such as `0` or
/// `:0`, is the working directory, because this interpreter has no drives.
fn directory_argument(argument: &str) -> &str {
    let path = path_argument(argument);
    let drive = path.strip_prefix(':').unwrap_or(path);
    if drive.len() == 1 && drive.starts_with(|c: char| c.is_ascii_digit()) {
        ""
    } else {
        path
    }
}

/// The 3 numbers of `*FX a[,x[,y]]`, each 0 to 255. A comma or spaces are
/// between the numbers. X and Y are 0 if they are not there. None if the
/// text is not correct (MOS 1.20 `fxEntryPoint`, chapter 14, sections 13
/// and 14).
fn fx_arguments(text: &str) -> Option<(u8, u8, u8)> {
    let mut rest = text;
    let a = take_number(&mut rest)?;
    let mut values = [0u8; 2];
    for value in &mut values {
        rest = rest.trim_start_matches(' ');
        if rest.is_empty() {
            return Some((a, values[0], values[1]));
        }
        if let Some(after) = rest.strip_prefix(',') {
            rest = after;
        }
        *value = take_number(&mut rest)?;
    }
    rest.trim_start_matches(' ')
        .is_empty()
        .then_some((a, values[0], values[1]))
}

/// Take a decimal number of 0 to 255 from the start of the text, after its
/// spaces. None if there is no digit or the number is too big.
fn take_number(text: &mut &str) -> Option<u8> {
    let trimmed = text.trim_start_matches(' ');
    let end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let number = trimmed[..end].parse::<u8>().ok()?;
    *text = &trimmed[end..];
    Some(number)
}

/// True if MOS 1.20 knows the OSBYTE call: 0 to 21, 117 to 160 and 166 to
/// 255. For another call, `*FX` gives Bad command (chapter 15, section 21).
fn is_known_osbyte(a: u8) -> bool {
    matches!(a, 0..=21 | 117..=160 | 166..=255)
}

/// Do the OSBYTE call of `*FX a,x,y`. Only the calls that empty a buffer
/// have an effect here:
///
/// - 15 with X = 0 empties all buffers: the keys and the 4 sound queues.
///   With another X, it empties the key buffer (chapter 17, section 28).
/// - 21 empties one buffer: 0 is the keys, and 4 to 7 are the sound queues
///   of channels 0 to 3 (chapter 17, section 29).
///
/// Each other known call has no effect here.
fn osbyte(executor: &mut Executor, a: u8, x: u8, _y: u8) -> Result<()> {
    if !is_known_osbyte(a) {
        return Err(BBCBasicError::BadCommand);
    }
    match (a, x) {
        (15, 0) => {
            executor.flush_keys();
            executor.flush_sound();
        }
        (15, _) | (21, 0) => executor.flush_keys(),
        (21, 4..=7) => executor.flush_sound_channel(x - 4),
        _ => {}
    }
    Ok(())
}

/// `*DELETE file`: remove one file. File not found if it is not there.
fn delete_file(path: &str) -> Result<()> {
    if path.is_empty() {
        return Err(BBCBasicError::BadCommand);
    }
    std::fs::remove_file(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => BBCBasicError::FileNotFound(path.to_string()),
        _ => BBCBasicError::DiskError(error.to_string()),
    })
}

/// `*DIR directory`: change the working directory of the interpreter. With
/// no directory, it has no effect.
fn change_directory(path: &str) -> Result<()> {
    if path.is_empty() {
        return Ok(());
    }
    if !std::path::Path::new(path).is_dir() {
        return Err(BBCBasicError::DirectoryNotFound(path.to_string()));
    }
    std::env::set_current_dir(path).map_err(|error| BBCBasicError::DiskError(error.to_string()))
}

/// Write one line of text through the executor, as `println!` does.
macro_rules! say {
    ($executor:expr, $($arg:tt)*) => {
        $executor.write_text(&format!("{}\n", format_args!($($arg)*)))
    };
}

/// Catalog all .bbas and .bas files in the directory ("" = current directory)
fn catalog_files(executor: &mut Executor, directory: &str) -> Result<()> {
    let path = if directory.is_empty() { "." } else { directory };
    if !std::path::Path::new(path).is_dir() {
        return Err(BBCBasicError::DirectoryNotFound(path.to_string()));
    }
    let disk_error = |e: std::io::Error| BBCBasicError::DiskError(e.to_string());
    let paths = std::fs::read_dir(path).map_err(disk_error)?;

    if directory.is_empty() {
        say!(executor, "\nCatalog:");
    } else {
        say!(executor, "\nCatalog: {}", directory);
    }
    say!(executor, "{:<30} {:>10}  Modified", "Filename", "Size");
    say!(executor, "{}", "-".repeat(60));

    let mut count = 0;
    let mut entries: Vec<_> = paths.collect();
    entries.sort_by_key(|e| {
        e.as_ref()
            .ok()
            .and_then(|e| e.file_name().to_str().map(|s| s.to_lowercase()))
    });

    for path in entries {
        let path = path.map_err(disk_error)?;
        let filename = path.file_name();
        let filename_str = filename.to_string_lossy();

        // The extension matches in any letter case, such as GAME.BAS
        let lower = filename_str.to_lowercase();
        if lower.ends_with(".bbas") || lower.ends_with(".bas") {
            let metadata = path.metadata().map_err(disk_error)?;

            let size = metadata.len();
            let modified = metadata
                .modified()
                .ok()
                .and_then(|m| m.elapsed().ok())
                .map(|d| {
                    let secs = d.as_secs();
                    if secs < 60 {
                        format!("{}s ago", secs)
                    } else if secs < 3600 {
                        format!("{}m ago", secs / 60)
                    } else if secs < 86400 {
                        format!("{}h ago", secs / 3600)
                    } else {
                        format!("{}d ago", secs / 86400)
                    }
                })
                .unwrap_or_else(|| "unknown".to_string());

            say!(executor, "{:<30} {:>10}  {}", filename_str, size, modified);
            count += 1;
        }
    }

    if count == 0 {
        say!(executor, "(no .bbas or .bas files found)");
    } else {
        say!(executor, "\n{} file(s)", count);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_matches_in_any_letter_case_and_gives_the_rest() {
        assert_eq!(find_command("CAT"), Some((Command::Cat, "")));
        assert_eq!(find_command("cat dir"), Some((Command::Cat, " dir")));
        assert_eq!(find_command("FX15"), Some((Command::Fx, "15")));
        assert_eq!(find_command("Help me"), Some((Command::Help, " me")));
    }

    #[test]
    fn a_full_stop_ends_an_abbreviation_and_the_first_match_wins() {
        assert_eq!(find_command("."), Some((Command::Cat, "")));
        assert_eq!(find_command(".sub"), Some((Command::Cat, "sub")));
        assert_eq!(find_command("C. x"), Some((Command::Cat, " x")));
        assert_eq!(find_command("F.15"), Some((Command::Fx, "15")));
        assert_eq!(find_command("T."), Some((Command::NoEffect, "")));
        assert_eq!(find_command("D.f"), Some((Command::Delete, "f")));
        assert_eq!(find_command("DI.x"), Some((Command::Dir, "x")));
        assert_eq!(find_command("DIS."), Some((Command::NoEffect, "")));
    }

    #[test]
    fn a_letter_after_the_name_or_another_name_does_not_match() {
        assert_eq!(find_command("CATX"), None);
        assert_eq!(find_command("CA"), None);
        assert_eq!(find_command("BOGUS"), None);
        assert_eq!(find_command("/prog"), None);
    }

    #[test]
    fn the_mos_commands_that_this_interpreter_cannot_do_keep_their_abbreviations() {
        assert_eq!(
            find_command("SAVE f 1900 2000"),
            Some((Command::Unsupported, " f 1900 2000"))
        );
        assert_eq!(find_command("L.x"), Some((Command::Unsupported, "x")));
        assert_eq!(find_command("K.1"), Some((Command::NoEffect, "1")));
        assert_eq!(find_command("TV255"), Some((Command::NoEffect, "255")));
        assert_eq!(find_command("DR.0"), Some((Command::NoEffect, "0")));
    }

    #[test]
    fn fx_takes_up_to_3_numbers_with_commas_or_spaces() {
        assert_eq!(fx_arguments("15"), Some((15, 0, 0)));
        assert_eq!(fx_arguments("21,4"), Some((21, 4, 0)));
        assert_eq!(fx_arguments("21 4"), Some((21, 4, 0)));
        assert_eq!(fx_arguments(" 200 , 3 , 255 "), Some((200, 3, 255)));
    }

    #[test]
    fn fx_with_a_bad_number_or_more_text_is_not_correct() {
        assert_eq!(fx_arguments(""), None);
        assert_eq!(fx_arguments("256"), None);
        assert_eq!(fx_arguments("15 x"), None);
        assert_eq!(fx_arguments("21,"), None);
        assert_eq!(fx_arguments("1,2,3,4"), None);
        assert_eq!(fx_arguments("&F"), None);
    }

    #[test]
    fn the_known_osbyte_calls_are_those_of_mos_1_20() {
        for a in [0, 15, 21, 117, 160, 166, 255] {
            assert!(is_known_osbyte(a), "{}", a);
        }
        for a in [22, 116, 161, 165] {
            assert!(!is_known_osbyte(a), "{}", a);
        }
    }

    #[test]
    fn a_path_argument_loses_its_quotation_marks() {
        assert_eq!(path_argument("\"sub\"  "), "sub");
        assert_eq!(path_argument("sub"), "sub");
        assert_eq!(path_argument(""), "");
    }

    #[test]
    fn a_drive_argument_of_cat_is_the_working_directory() {
        for drive in ["0", ":0", ":3", "1 "] {
            assert_eq!(directory_argument(drive), "", "{drive:?}");
        }
        assert_eq!(directory_argument("10"), "10");
        assert_eq!(directory_argument("sub"), "sub");
    }

    #[test]
    fn an_empty_command_or_a_comment_has_no_effect() {
        let mut executor = Executor::new();
        assert_eq!(run_command(&mut executor, ""), Ok(()));
        assert_eq!(run_command(&mut executor, " * *"), Ok(()));
        assert_eq!(run_command(&mut executor, "| note"), Ok(()));
        assert_eq!(
            run_command(&mut executor, "rm -rf x"),
            Err(BBCBasicError::BadCommand)
        );
    }
}
