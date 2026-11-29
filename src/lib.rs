//! BBC BASIC Interpreter
//!
//! A complete implementation of the BBC BASIC language as found on the BBC Micro Model B.
//! This interpreter emulates the original 6502-based system with 32K RAM and full
//! compatibility with BBC BASIC programs.

// The tests use 3.14 as an arbitrary real value, not as PI.
#![cfg_attr(test, allow(clippy::approx_constant))]

pub mod arrays;
pub mod collections;
pub mod commands;
pub mod executor;
pub mod extensions;
pub mod filesystem;
pub mod graphics;
pub mod json;
pub mod library;
pub mod matrix;
pub mod memory;
pub mod os;
pub mod oscli;
pub mod parser;
pub mod program;
pub mod runner;
pub mod shell;
pub mod sound;
pub mod tokenizer;
pub mod ui;
pub mod variables;

// Re-export core types for convenience
pub use crate::error::{BBCBasicError, Result};
pub use memory::MemoryManager;
pub use parser::{BinaryOperator, Expression, Statement, UnaryOperator};
pub use program::ProgramStore;
pub use tokenizer::{Token, TokenizedLine};
pub use variables::{VarType, Variable};

/// Core error handling types for the BBC BASIC interpreter
pub mod error {
    use std::fmt;

    /// Result type for BBC BASIC operations
    pub type Result<T> = std::result::Result<T, BBCBasicError>;

    /// Comprehensive error types matching BBC BASIC error conditions
    #[derive(Debug, Clone, PartialEq)]
    pub enum BBCBasicError {
        // Syntax errors
        SyntaxError { message: String, line: Option<u16> },
        BadProgram,

        // Runtime errors
        TypeMismatch,
        NoRoom,
        BadDim,
        SubscriptOutOfRange,
        DivisionByZero,
        StringTooLong,
        TooBig,
        // ON GOTO or ON GOSUB index out of range, with no ELSE
        OnRange,
        // READ with no DATA left
        OutOfData,
        // NEXT with no open FOR loop
        NoFor,
        // UNTIL with no open REPEAT loop
        NoRepeat,
        // ENDWHILE with no open WHILE loop
        NoWhile,
        // NEXT with a name that no open FOR loop has
        CantMatchFor,
        // LOCAL outside a procedure or function
        NotLocal,
        // GOTO, GOSUB or ON to a line that does not exist
        NoSuchLine(i32),
        // RETURN with no open GOSUB
        NoGosub,
        // A PROC or FN call with the wrong number of arguments
        Arguments,
        // ENDPROC with no open PROC
        NoProc,
        // A call to a PROC or FN that is not defined. The name has its prefix.
        NoSuchFnProc(String),

        // Variable and array errors
        NoSuchVariable(String),
        // An element of an array that has no DIM. ERR 14 (issue #122).
        Array,
        // A member of a name that is not a structure. ERR 56 of BBC BASIC
        // for Windows (issue #191).
        BadStructure,

        // Memory errors
        InvalidAddress(u16),
        MemoryExhausted,

        // File system errors
        FileNotFound(String),
        // *DIR or *CAT of a path that is not a directory (issue #29)
        DirectoryNotFound(String),
        // A star command that is not in the table of src/oscli, or that has
        // bad arguments. ERR 254 of the MOS (issue #29).
        BadCommand,
        DiskError(String),
        ChannelNotOpen(i32),
        TooManyOpenFiles,
        // A directory function used on a path that is not a directory, or
        // RMDIR of a directory that is not empty. A modern extension.
        BadDirectory,
        // INPUT# with no record left in the file (issue #157)
        Eof,
        // PRINT# of a string with a line feed or a carriage return, which
        // cannot be one record of a text file. An extension (issue #157).
        BadRecord,

        // Math errors (issue #152)
        NegativeRoot,
        LogRange,
        ExpRange,

        // System errors
        IllegalFunction,
        BadCall,
        // MODE with a number that is not 0 to 7
        BadMode,
        // A text that is not JSON, with the detail from the parser (issue #102)
        BadJson(String),
        // A JSON path with wrong syntax, or with no value at it, with the
        // path text (issue #103)
        BadPath(String),
        // A handle that is not a collection (issue #139)
        BadCollection,
        // A map with no value for the key, with the key text (issue #140)
        NoSuchKey(String),
        // A FOR EACH of an empty collection with no NEXT after it (issue #141)
        MissingNext,
        // MATINVERSE of a matrix with no inverse (issue #190)
        SingularMatrix,
        // A library file of INSTALL with a fault, with its place (issue #185)
        BadLibrary(String),
        // NOTE(name$) of a name that is not a note, or of a note out of the
        // range of SOUND, with the name (issue #211)
        BadNote(String),
        // SHELL$, SHELL, SHELLSTATUS or SHELLERROR$ with no --allow-shell (issue #213)
        ShellNotPermitted,
        // The user refused a host command in the IDE (issue #214)
        ShellRefused,
        // A command of SHELL$ or SHELL ran for longer than the time limit (issue #213)
        ShellTimeLimit,
        // A signal (SIGSTOP) stopped the command of SHELL$ or SHELL (issue #213)
        ShellStopped,
        // The script of PYTHON$ failed or Python did not start, with the
        // detail (issue #215)
        PythonError(String),
        // The Escape key stopped the program. ERR 17 (issue #171).
        Escape,

        // The error of the statement ERROR number, text$ (issue #201). The
        // text has no prefix. Number 0 is fatal: ON ERROR does not trap it.
        UserError { number: u8, message: String },
    }

    impl fmt::Display for BBCBasicError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                BBCBasicError::SyntaxError { message, line } => {
                    if let Some(line_num) = line {
                        write!(f, "Syntax error at line {}: {}", line_num, message)
                    } else {
                        write!(f, "Syntax error: {}", message)
                    }
                }
                BBCBasicError::BadProgram => write!(f, "Bad program"),
                BBCBasicError::TypeMismatch => write!(f, "Type mismatch"),
                BBCBasicError::NoRoom => write!(f, "No room"),
                BBCBasicError::BadDim => write!(f, "Bad DIM"),
                BBCBasicError::SubscriptOutOfRange => write!(f, "Subscript"),
                BBCBasicError::DivisionByZero => write!(f, "Division by zero"),
                BBCBasicError::StringTooLong => write!(f, "String too long"),
                BBCBasicError::TooBig => write!(f, "Too big"),
                BBCBasicError::OnRange => write!(f, "ON range"),
                BBCBasicError::OutOfData => write!(f, "Out of DATA"),
                BBCBasicError::NoFor => write!(f, "No FOR"),
                BBCBasicError::NoRepeat => write!(f, "No REPEAT"),
                BBCBasicError::NoWhile => write!(f, "No WHILE"),
                BBCBasicError::CantMatchFor => write!(f, "Can't match FOR"),
                BBCBasicError::NotLocal => write!(f, "Not LOCAL"),
                BBCBasicError::NoSuchLine(line) => write!(f, "No such line: {}", line),
                BBCBasicError::NoGosub => write!(f, "No GOSUB"),
                BBCBasicError::Arguments => write!(f, "Arguments"),
                BBCBasicError::NoProc => write!(f, "No PROC"),
                BBCBasicError::NoSuchFnProc(name) => write!(f, "No such FN/PROC: {}", name),
                BBCBasicError::NoSuchVariable(name) => write!(f, "No such variable: {}", name),
                BBCBasicError::Array => write!(f, "Array"),
                BBCBasicError::BadStructure => write!(f, "Bad use of structure"),
                BBCBasicError::InvalidAddress(addr) => write!(f, "Invalid address: ${:04X}", addr),
                BBCBasicError::MemoryExhausted => write!(f, "Memory exhausted"),
                BBCBasicError::FileNotFound(name) => write!(f, "File not found: {}", name),
                BBCBasicError::DirectoryNotFound(path) => {
                    write!(f, "Directory not found: {}", path)
                }
                BBCBasicError::BadCommand => write!(f, "Bad command"),
                BBCBasicError::DiskError(msg) => write!(f, "Disk error: {}", msg),
                BBCBasicError::ChannelNotOpen(_) => write!(f, "Channel"),
                BBCBasicError::TooManyOpenFiles => write!(f, "Too many open files"),
                BBCBasicError::BadDirectory => write!(f, "Bad directory"),
                BBCBasicError::Eof => write!(f, "EOF"),
                BBCBasicError::BadRecord => write!(f, "Bad record"),
                BBCBasicError::NegativeRoot => write!(f, "-ve root"),
                BBCBasicError::LogRange => write!(f, "Log range"),
                BBCBasicError::ExpRange => write!(f, "Exp range"),
                BBCBasicError::IllegalFunction => write!(f, "Illegal function"),
                BBCBasicError::BadMode => write!(f, "Bad MODE"),
                BBCBasicError::BadJson(detail) => write!(f, "Bad JSON: {}", detail),
                BBCBasicError::BadPath(path) => write!(f, "Bad path: {}", path),
                BBCBasicError::BadCollection => write!(f, "Bad collection"),
                BBCBasicError::NoSuchKey(key) => write!(f, "No such key: {}", key),
                BBCBasicError::MissingNext => write!(f, "FOR EACH without matching NEXT"),
                BBCBasicError::SingularMatrix => write!(f, "Singular matrix"),
                BBCBasicError::BadLibrary(detail) => write!(f, "Bad library: {}", detail),
                BBCBasicError::BadNote(name) => write!(f, "Bad note: {}", name),
                BBCBasicError::ShellNotPermitted => {
                    write!(f, "Shell not permitted (start with --allow-shell)")
                }
                BBCBasicError::ShellRefused => write!(f, "Shell command refused"),
                BBCBasicError::ShellTimeLimit => write!(f, "Shell time limit"),
                BBCBasicError::ShellStopped => write!(f, "Shell command stopped"),
                BBCBasicError::PythonError(detail) => write!(f, "Python error: {}", detail),
                BBCBasicError::Escape => write!(f, "Escape"),
                BBCBasicError::BadCall => write!(f, "Bad call"),
                BBCBasicError::UserError { message, .. } => write!(f, "{}", message),
            }
        }
    }

    impl std::error::Error for BBCBasicError {}
}
