//! The keyword catalogue of the code helper (issue #233): each keyword that
//! the interpreter runs, with its syntax forms and a summary.
//!
//! The syntax forms and the argument names follow the BBC BASIC Reference
//! Manual, Part 3 Keywords (Copyright © 3QD Developments Ltd 2015). Where this
//! interpreter differs from that guide, the forms show what the interpreter
//! runs. The summaries are our own words.
//!
//! The data is static. A keyword that the tokenizer knows but that the
//! interpreter does not run is in `not_listed()` with the reason.

/// The kind of a keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A word that starts a statement, or a part of a statement
    Statement,
    /// A function that takes one or more values
    Function,
    /// A word of the command mode, such as `LIST` or `RUN`
    Command,
    /// An operator, such as `AND` or `MOD`
    Operator,
    /// A function with no value, such as `PI` or `TIME`
    Value,
}

/// One syntax form of a keyword.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form {
    /// The form with argument names. Optional parts are in square brackets.
    pub syntax: &'static str,
    /// The names of the values that commas separate, in order, including the
    /// optional ones. A form with no comma list has none.
    pub args: &'static [&'static str],
}

/// One keyword of the catalogue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The text that the user types, such as `PRINT`, `MID$` or `BGET#`
    pub name: &'static str,
    pub kind: Kind,
    /// One or more syntax forms. Each one starts with `name`, except the
    /// forms of `EACH`, which start with `FOR EACH` and `NEXT EACH`, and the
    /// form of `IN`, which is the form of `FOR EACH`.
    pub forms: &'static [Form],
    /// One line of 1 to 60 characters
    pub summary: &'static str,
    /// True for a keyword of the extensions (issue #234)
    pub extension: bool,
}

/// All the entries, in ASCII order of name.
pub fn entries() -> &'static [Entry] {
    ENTRIES
}

/// The entry with this name, with no attention to case.
pub fn find(name: &str) -> Option<&'static Entry> {
    ENTRIES
        .iter()
        .find(|entry| entry.name.eq_ignore_ascii_case(name))
}

/// Each keyword of the tokenizer that the interpreter does not run, with the
/// reason: `(name, reason)`.
pub fn not_listed() -> &'static [(&'static str, &'static str)] {
    NOT_LISTED
}

const fn form(syntax: &'static str, args: &'static [&'static str]) -> Form {
    Form { syntax, args }
}

const fn entry(
    name: &'static str,
    kind: Kind,
    forms: &'static [Form],
    summary: &'static str,
) -> Entry {
    Entry {
        name,
        kind,
        forms,
        summary,
        extension: false,
    }
}

/// An entry of an extension: a keyword that is not BBC BASIC (issue #234)
const fn ext(
    name: &'static str,
    kind: Kind,
    forms: &'static [Form],
    summary: &'static str,
) -> Entry {
    Entry {
        extension: true,
        ..entry(name, kind, forms, summary)
    }
}

use Kind::{Command, Function, Operator, Statement, Value};

static NOT_LISTED: &[(&str, &str)] = &[
    ("APPEND", "Unknown statement: the command is not available"),
    ("BEAT", "Not available: not a function of the parser"),
    ("BEATS", "Unknown extended statement"),
    ("CALL", "Tokenized only: no machine code (issue #27)"),
    ("CRUNCH", "Unknown statement: the command is not available"),
    ("EDIT", "Unknown statement: the command is not available"),
    ("LIBRARY", "Unknown extended statement"),
    (
        "LINE",
        "LINE x1, y1, x2, y2 is not available. See INPUT LINE",
    ),
    ("MOUSE", "Unknown extended statement"),
    ("OLD", "Unknown statement: the command is not available"),
    ("OVERLAY", "Unknown extended statement"),
    ("SYS", "Unknown extended statement"),
    ("TEMPO", "Not supported on the BBC Micro"),
    (
        "TEXTLOAD",
        "Unknown statement: the command is not available",
    ),
    (
        "TEXTSAVE",
        "Unknown statement: the command is not available",
    ),
    ("TINT", "Unknown extended statement, and no TINT function"),
    ("TWIN", "Unknown statement: the command is not available"),
    ("TWINO", "Unknown statement: the command is not available"),
    ("USR", "Tokenized only: no machine code (issue #27)"),
    ("VOICE", "Not supported on the BBC Micro"),
    ("VOICES", "Not supported on the BBC Micro"),
    ("WAIT", "Unknown extended statement"),
    ("WIDTH", "Unknown statement"),
];

static ENTRIES: &[Entry] = &[
    entry(
        "ABS",
        Function,
        &[form("ABS number", &["number"])],
        "The value of a number with no sign",
    ),
    entry(
        "ACS",
        Function,
        &[form("ACS number", &["number"])],
        "Arc cosine in radians",
    ),
    entry(
        "ADVAL",
        Function,
        &[form("ADVAL channel", &["channel"])],
        "Read an analogue channel or a buffer state",
    ),
    entry(
        "AND",
        Operator,
        &[form("AND", &[])],
        "Logical and bitwise AND of two values",
    ),
    entry(
        "ASC",
        Function,
        &[form("ASC string$", &["string$"])],
        "The character code of the first character",
    ),
    entry(
        "ASN",
        Function,
        &[form("ASN number", &["number"])],
        "Arc sine in radians",
    ),
    entry(
        "ATN",
        Function,
        &[form("ATN number", &["number"])],
        "Arc tangent in radians",
    ),
    entry(
        "AUTO",
        Command,
        &[form("AUTO [start] [, step]", &["start", "step"])],
        "Give line numbers automatically as you type",
    ),
    entry(
        "BGET#",
        Function,
        &[form("BGET#channel", &["channel"])],
        "Read one byte from an open file",
    ),
    entry(
        "BPUT#",
        Statement,
        &[form("BPUT#channel, byte", &["channel", "byte"])],
        "Write one byte to an open file",
    ),
    entry(
        "CASE",
        Statement,
        &[form("CASE value OF", &[])],
        "Start a block that selects lines by a value",
    ),
    entry(
        "CHAIN",
        Command,
        &[form("CHAIN file$", &["file$"])],
        "Load a program from a file and run it",
    ),
    entry(
        "CHR$",
        Function,
        &[form("CHR$ code", &["code"])],
        "The character that has this code",
    ),
    entry(
        "CIRCLE",
        Statement,
        &[form("CIRCLE [FILL] x, y, radius", &["x", "y", "radius"])],
        "Draw a circle, or a filled circle with FILL",
    ),
    entry(
        "CLEAR",
        Statement,
        &[form("CLEAR", &[])],
        "Remove all variables",
    ),
    entry(
        "CLG",
        Statement,
        &[form("CLG", &[])],
        "Clear the graphics area to the background colour",
    ),
    entry(
        "CLOSE#",
        Statement,
        &[form("CLOSE#channel", &["channel"])],
        "Close an open file, or all files with channel 0",
    ),
    entry("CLS", Statement, &[form("CLS", &[])], "Clear the text area"),
    entry(
        "COLOUR",
        Statement,
        &[form("COLOUR colour", &["colour"])],
        "Select the text colour",
    ),
    entry(
        "COS",
        Function,
        &[form("COS angle", &["angle"])],
        "Cosine of an angle in radians",
    ),
    entry(
        "COUNT",
        Value,
        &[form("COUNT", &[])],
        "Characters printed since the last new line",
    ),
    entry(
        "DATA",
        Statement,
        &[form("DATA item [, item...]", &["item"])],
        "Hold values for READ",
    ),
    entry(
        "DEF",
        Statement,
        &[
            form("DEF PROCname[(parameters)]", &[]),
            form("DEF FNname[(parameters)] = value", &[]),
        ],
        "Start the definition of a procedure or function",
    ),
    entry(
        "DEG",
        Function,
        &[form("DEG radians", &["radians"])],
        "Change radians to degrees",
    ),
    entry(
        "DELETE",
        Command,
        &[form("DELETE first, last", &["first", "last"])],
        "Remove a range of program lines",
    ),
    entry(
        "DIM",
        Statement,
        &[
            form("DIM name(size [, size...])", &[]),
            form("DIM name bytes", &[]),
            form("DIM(array())", &["array()"]),
            form("DIM(array(), dimension)", &["array()", "dimension"]),
        ],
        "Make an array or a block of memory",
    ),
    entry(
        "DIV",
        Operator,
        &[form("DIV", &[])],
        "Integer division with no remainder",
    ),
    entry(
        "DRAW",
        Statement,
        &[form("DRAW x, y", &["x", "y"])],
        "Draw a line to a point",
    ),
    ext(
        "EACH",
        Statement,
        &[
            form("FOR EACH v IN collection", &[]),
            form("NEXT EACH", &[]),
        ],
        "Loop on each element of a list or each key of a map",
    ),
    entry(
        "ELLIPSE",
        Statement,
        &[form(
            "ELLIPSE [FILL] x, y, major, minor",
            &["x", "y", "major", "minor"],
        )],
        "Draw an ellipse, or a filled ellipse with FILL",
    ),
    entry(
        "ELSE",
        Statement,
        &[form("ELSE [statements]", &[])],
        "Start the part of IF or ON that runs otherwise",
    ),
    entry("END", Statement, &[form("END", &[])], "Stop the program"),
    entry(
        "ENDCASE",
        Statement,
        &[form("ENDCASE", &[])],
        "End a CASE block",
    ),
    entry("ENDIF", Statement, &[form("ENDIF", &[])], "End a block IF"),
    entry(
        "ENDPROC",
        Statement,
        &[form("ENDPROC", &[])],
        "Return from a procedure",
    ),
    entry(
        "ENDWHILE",
        Statement,
        &[form("ENDWHILE", &[])],
        "End a WHILE loop",
    ),
    entry(
        "ENVELOPE",
        Statement,
        &[form(
            "ENVELOPE n, t, pi1, pi2, pi3, pn1, pn2, pn3, aa, ad, as, ar, ala, ald",
            &[
                "n", "t", "pi1", "pi2", "pi3", "pn1", "pn2", "pn3", "aa", "ad", "as", "ar", "ala",
                "ald",
            ],
        )],
        "Set the pitch and volume shape of a sound",
    ),
    entry(
        "EOF#",
        Function,
        &[form("EOF#channel", &["channel"])],
        "TRUE at the end of an open file",
    ),
    entry(
        "EOR",
        Operator,
        &[form("EOR", &[])],
        "Logical and bitwise exclusive OR of two values",
    ),
    entry(
        "ERL",
        Value,
        &[form("ERL", &[])],
        "The line number of the last error",
    ),
    entry(
        "ERR",
        Value,
        &[form("ERR", &[])],
        "The number of the last error",
    ),
    entry(
        "ERROR",
        Statement,
        &[form("ERROR number, message$", &["number", "message$"])],
        "Cause an error with your number and message",
    ),
    entry(
        "EVAL",
        Function,
        &[form("EVAL string$", &["string$"])],
        "Calculate the expression in a string",
    ),
    entry(
        "EXP",
        Function,
        &[form("EXP number", &["number"])],
        "e to the power of a number",
    ),
    entry(
        "EXT#",
        Function,
        &[form("EXT#channel", &["channel"])],
        "The length of an open file in bytes",
    ),
    entry("FALSE", Value, &[form("FALSE", &[])], "The value 0"),
    entry(
        "FILL",
        Statement,
        &[form("FILL x, y", &["x", "y"])],
        "Flood fill an area from a point",
    ),
    entry(
        "FN",
        Function,
        &[form("FNname[(parameters)]", &[])],
        "Call a function that DEF FN makes",
    ),
    entry(
        "FOR",
        Statement,
        &[form("FOR variable = start TO limit [STEP step]", &[])],
        "Start a loop that counts, which NEXT ends",
    ),
    entry(
        "GCOL",
        Statement,
        &[form("GCOL action, colour", &["action", "colour"])],
        "Select the graphics colour and plot action",
    ),
    entry(
        "GET",
        Value,
        &[form("GET", &[])],
        "Wait for a key and give its code",
    ),
    entry(
        "GET$",
        Value,
        &[form("GET$", &[])],
        "Wait for a key and give it as a string",
    ),
    entry(
        "GOSUB",
        Statement,
        &[form("GOSUB line", &["line"])],
        "Call the subroutine at a line, which RETURN ends",
    ),
    entry(
        "GOTO",
        Statement,
        &[form("GOTO line", &["line"])],
        "Continue the program at a line",
    ),
    entry(
        "HELP",
        Command,
        &[form("HELP", &[])],
        "Show a list of the commands",
    ),
    entry(
        "HIMEM",
        Value,
        &[form("HIMEM", &[])],
        "The address above the memory of BASIC",
    ),
    entry(
        "IF",
        Statement,
        &[
            form("IF condition [THEN] statements [ELSE statements]", &[]),
            form("IF condition THEN", &[]),
        ],
        "Run statements only if a condition is TRUE",
    ),
    ext(
        "IN",
        Statement,
        &[form("FOR EACH v IN collection", &[])],
        "The list or the map of a FOR EACH loop",
    ),
    entry(
        "INKEY",
        Function,
        &[form("INKEY time", &["time"])],
        "Wait a time for a key, or test a key if negative",
    ),
    entry(
        "INKEY$",
        Function,
        &[form("INKEY$ time", &["time"])],
        "Wait a time for a key and give it as a string",
    ),
    entry(
        "INPUT",
        Statement,
        &[form("INPUT [prompt$,] variable [, variable...]", &[])],
        "Read values that the user types",
    ),
    entry(
        "INPUT LINE",
        Statement,
        &[form("INPUT LINE [prompt$,] variable$", &[])],
        "Read a full line that the user types",
    ),
    entry(
        "INPUT#",
        Statement,
        &[form(
            "INPUT#channel, variable [, variable...]",
            &["channel", "variable"],
        )],
        "Read values from an open file",
    ),
    entry(
        "INSTALL",
        Statement,
        &[form("INSTALL file$", &["file$"])],
        "Load a library of procedures and functions",
    ),
    entry(
        "INSTR",
        Function,
        &[form(
            "INSTR(string$, find$ [, start])",
            &["string$", "find$", "start"],
        )],
        "The position of one string in another, or 0",
    ),
    entry(
        "INT",
        Function,
        &[form("INT number", &["number"])],
        "The largest whole number not above a number",
    ),
    ext(
        "JSONADD$",
        Function,
        &[form(
            "JSONADD$(json$, path$, value)",
            &["json$", "path$", "value"],
        )],
        "A copy of the JSON with a value added to an array",
    ),
    ext(
        "JSONDEL$",
        Function,
        &[form("JSONDEL$(json$, path$)", &["json$", "path$"])],
        "A copy of the JSON with the value at a path removed",
    ),
    ext(
        "JSONGET",
        Function,
        &[form("JSONGET(json$, path$)", &["json$", "path$"])],
        "The number at a path of a JSON text",
    ),
    ext(
        "JSONGET$",
        Function,
        &[form("JSONGET$(json$, path$)", &["json$", "path$"])],
        "The string at a path of a JSON text",
    ),
    ext(
        "JSONKEY$",
        Function,
        &[form("JSONKEY$(json$, path$, n)", &["json$", "path$", "n"])],
        "Key n, from 0, of the object at a path",
    ),
    ext(
        "JSONLEN",
        Function,
        &[form("JSONLEN(json$, path$)", &["json$", "path$"])],
        "The length of the array, object or string at a path",
    ),
    ext(
        "JSONSET$",
        Function,
        &[form(
            "JSONSET$(json$, path$, value)",
            &["json$", "path$", "value"],
        )],
        "A copy of the JSON with a value at a path",
    ),
    ext(
        "JSONSETJSON$",
        Function,
        &[form(
            "JSONSETJSON$(json$, path$, fragment$)",
            &["json$", "path$", "fragment$"],
        )],
        "A copy of the JSON with a JSON fragment at a path",
    ),
    ext(
        "JSONTOLIST",
        Function,
        &[form("JSONTOLIST(json$)", &["json$"])],
        "Make a new list from a JSON array",
    ),
    ext(
        "JSONTOMAP",
        Function,
        &[form("JSONTOMAP(json$)", &["json$"])],
        "Make a new map from a JSON object",
    ),
    ext(
        "JSONTYPE$",
        Function,
        &[form("JSONTYPE$(json$, path$)", &["json$", "path$"])],
        "The type name of the value at a path, or missing",
    ),
    ext(
        "JSONVALID",
        Function,
        &[form("JSONVALID(json$)", &["json$"])],
        "TRUE if the text is correct JSON",
    ),
    entry(
        "LEFT$",
        Function,
        &[form("LEFT$(string$, count)", &["string$", "count"])],
        "The first characters of a string",
    ),
    entry(
        "LEN",
        Function,
        &[form("LEN string$", &["string$"])],
        "The number of characters in a string",
    ),
    entry(
        "LET",
        Statement,
        &[form("LET variable = value", &[])],
        "Give a value to a variable",
    ),
    entry(
        "LIST",
        Command,
        &[form("LIST [first] [, last]", &["first", "last"])],
        "Show the program lines",
    ),
    ext(
        "LISTADD",
        Statement,
        &[form("LISTADD list, value", &["list", "value"])],
        "Add a value at the end of a list",
    ),
    ext(
        "LISTADDCOL",
        Statement,
        &[form("LISTADDCOL list, handle", &["list", "handle"])],
        "Add a list or a map at the end of a list",
    ),
    ext(
        "LISTCLEAR",
        Statement,
        &[form("LISTCLEAR list", &["list"])],
        "Remove all the values of a list",
    ),
    ext(
        "LISTDIR$",
        Function,
        &[form("LISTDIR$(path$)", &["path$"])],
        "The names in a directory, one on each line",
    ),
    ext(
        "LISTGET",
        Function,
        &[form("LISTGET(list, index)", &["list", "index"])],
        "The number at an index of a list, from 0",
    ),
    ext(
        "LISTGET$",
        Function,
        &[form("LISTGET$(list, index)", &["list", "index"])],
        "The string at an index of a list, from 0",
    ),
    ext(
        "LISTINSERT",
        Statement,
        &[form(
            "LISTINSERT list, index, value",
            &["list", "index", "value"],
        )],
        "Put a value into a list before an index",
    ),
    ext(
        "LISTISSTR",
        Function,
        &[form("LISTISSTR(list, index)", &["list", "index"])],
        "TRUE if the value at an index of a list is a string",
    ),
    ext(
        "LISTKIND$",
        Function,
        &[form("LISTKIND$(list, index)", &["list", "index"])],
        "The kind of the value at an index of a list",
    ),
    ext(
        "LISTLEN",
        Function,
        &[form("LISTLEN(list)", &["list"])],
        "The number of values in a list",
    ),
    ext(
        "LISTREMOVE",
        Statement,
        &[form("LISTREMOVE list, index", &["list", "index"])],
        "Remove the value at an index of a list",
    ),
    ext(
        "LISTSET",
        Statement,
        &[form(
            "LISTSET list, index, value",
            &["list", "index", "value"],
        )],
        "Change the value at an index of a list",
    ),
    entry(
        "LN",
        Function,
        &[form("LN number", &["number"])],
        "Natural logarithm",
    ),
    entry(
        "LOAD",
        Command,
        &[form("LOAD file$", &["file$"])],
        "Load a program from a file",
    ),
    ext(
        "LOADJSON$",
        Function,
        &[form("LOADJSON$(file$)", &["file$"])],
        "Read a JSON file as compact JSON text",
    ),
    entry(
        "LOCAL",
        Statement,
        &[
            form("LOCAL variable [, variable...]", &["variable"]),
            form("LOCAL DATA", &[]),
        ],
        "Keep variables or the DATA place local to a routine",
    ),
    entry(
        "LOG",
        Function,
        &[form("LOG number", &["number"])],
        "Logarithm to base 10",
    ),
    entry(
        "LOMEM",
        Value,
        &[form("LOMEM", &[])],
        "The address where the variables start",
    ),
    ext(
        "LOWER$",
        Function,
        &[form("LOWER$(string$)", &["string$"])],
        "A string in lower case",
    ),
    entry(
        "LVAR",
        Command,
        &[form("LVAR", &[])],
        "Show the variables and their values",
    ),
    ext(
        "MAPCLEAR",
        Statement,
        &[form("MAPCLEAR map", &["map"])],
        "Remove all the keys of a map",
    ),
    ext(
        "MAPGET",
        Function,
        &[form("MAPGET(map, key$)", &["map", "key$"])],
        "The number for a key of a map",
    ),
    ext(
        "MAPGET$",
        Function,
        &[form("MAPGET$(map, key$)", &["map", "key$"])],
        "The string for a key of a map",
    ),
    ext(
        "MAPHAS",
        Function,
        &[form("MAPHAS(map, key$)", &["map", "key$"])],
        "TRUE if a map has a key",
    ),
    ext(
        "MAPISSTR",
        Function,
        &[form("MAPISSTR(map, key$)", &["map", "key$"])],
        "TRUE if the value for a key of a map is a string",
    ),
    ext(
        "MAPKEY$",
        Function,
        &[form("MAPKEY$(map, n)", &["map", "n"])],
        "Key n, from 0, of a map in the order of the puts",
    ),
    ext(
        "MAPKIND$",
        Function,
        &[form("MAPKIND$(map, key$)", &["map", "key$"])],
        "The kind of the value for a key of a map",
    ),
    ext(
        "MAPLEN",
        Function,
        &[form("MAPLEN(map)", &["map"])],
        "The number of keys in a map",
    ),
    ext(
        "MAPPUT",
        Statement,
        &[form("MAPPUT map, key$, value", &["map", "key$", "value"])],
        "Give a value to a key of a map",
    ),
    ext(
        "MAPPUTCOL",
        Statement,
        &[form(
            "MAPPUTCOL map, key$, handle",
            &["map", "key$", "handle"],
        )],
        "Give a list or a map to a key of a map",
    ),
    ext(
        "MAPREMOVE",
        Statement,
        &[form("MAPREMOVE map, key$", &["map", "key$"])],
        "Remove a key and its value from a map",
    ),
    ext(
        "MATDET",
        Function,
        &[form("MATDET(a())", &["a()"])],
        "The determinant of a square matrix",
    ),
    ext(
        "MATDOT",
        Function,
        &[form("MATDOT(a(), b())", &["a()", "b()"])],
        "The dot product of two arrays",
    ),
    ext(
        "MATINVERSE",
        Statement,
        &[form("MATINVERSE dest(), src()", &["dest()", "src()"])],
        "Put the inverse of a square matrix in an array",
    ),
    ext(
        "MATMAX",
        Function,
        &[form("MATMAX(a())", &["a()"])],
        "The largest element of an array",
    ),
    ext(
        "MATMEAN",
        Function,
        &[form("MATMEAN(a())", &["a()"])],
        "The mean of the elements of an array",
    ),
    ext(
        "MATMIN",
        Function,
        &[form("MATMIN(a())", &["a()"])],
        "The smallest element of an array",
    ),
    ext(
        "MATRELU",
        Statement,
        &[form("MATRELU dest(), src()", &["dest()", "src()"])],
        "Put the ReLU of each element in an array",
    ),
    ext(
        "MATSIGMOID",
        Statement,
        &[form("MATSIGMOID dest(), src()", &["dest()", "src()"])],
        "Put the sigmoid of each element in an array",
    ),
    ext(
        "MATSOFTMAX",
        Statement,
        &[form("MATSOFTMAX dest(), src()", &["dest()", "src()"])],
        "Put the softmax of the elements in an array",
    ),
    ext(
        "MATSTDEV",
        Function,
        &[form("MATSTDEV(a())", &["a()"])],
        "The population standard deviation of an array",
    ),
    ext(
        "MATTANH",
        Statement,
        &[form("MATTANH dest(), src()", &["dest()", "src()"])],
        "Put the tanh of each element in an array",
    ),
    ext(
        "MATTRANSPOSE",
        Statement,
        &[form("MATTRANSPOSE dest(), src()", &["dest()", "src()"])],
        "Put the transpose of a matrix in an array",
    ),
    entry(
        "MID$",
        Function,
        &[form(
            "MID$(string$, start [, length])",
            &["string$", "start", "length"],
        )],
        "Characters from the middle of a string",
    ),
    ext(
        "MKDIR",
        Statement,
        &[form("MKDIR path$", &["path$"])],
        "Make one directory",
    ),
    entry(
        "MOD",
        Operator,
        &[form("MOD", &[]), form("MOD(array())", &["array()"])],
        "Integer remainder, or the modulus of a numeric array",
    ),
    entry(
        "MODE",
        Statement,
        &[form("MODE mode", &["mode"])],
        "Change the screen mode and clear the screen",
    ),
    entry(
        "MOVE",
        Statement,
        &[form("MOVE x, y", &["x", "y"])],
        "Move the graphics cursor to a point",
    ),
    entry(
        "NEW",
        Command,
        &[form("NEW", &[])],
        "Remove the program and its variables",
    ),
    ext(
        "NEWLIST",
        Value,
        &[form("NEWLIST", &[])],
        "Make a new empty list and give its handle",
    ),
    ext(
        "NEWMAP",
        Value,
        &[form("NEWMAP", &[])],
        "Make a new empty map and give its handle",
    ),
    entry(
        "NEXT",
        Statement,
        &[form("NEXT [variable] [, variable...]", &["variable"])],
        "End a FOR loop",
    ),
    entry(
        "NOT",
        Operator,
        &[form("NOT value", &["value"])],
        "Logical and bitwise inverse of a value",
    ),
    ext(
        "NOTE",
        Function,
        &[form("NOTE(name$)", &["name$"])],
        "The SOUND pitch of a note name such as C4 or F#3",
    ),
    entry(
        "OF",
        Statement,
        &[form("OF", &[])],
        "Ends the first line of a CASE block",
    ),
    entry(
        "OFF",
        Statement,
        &[form("OFF", &[])],
        "Part of ON ERROR OFF and TRACE OFF",
    ),
    entry(
        "ON",
        Statement,
        &[
            form("ON ERROR statements", &[]),
            form("ON ERROR OFF", &[]),
            form("ON index GOTO line [, line...] [ELSE statement]", &[]),
            form("ON index GOSUB line [, line...] [ELSE statement]", &[]),
        ],
        "Catch errors, or go to a line that a value selects",
    ),
    entry(
        "OPENIN",
        Function,
        &[form("OPENIN file$", &["file$"])],
        "Open a file to read, and give its channel",
    ),
    entry(
        "OPENOUT",
        Function,
        &[form("OPENOUT file$", &["file$"])],
        "Make a new file to write, and give its channel",
    ),
    entry(
        "OPENUP",
        Function,
        &[form("OPENUP file$", &["file$"])],
        "Open a file to read and write, and give its channel",
    ),
    entry(
        "OR",
        Operator,
        &[form("OR", &[])],
        "Logical and bitwise OR of two values",
    ),
    entry(
        "ORIGIN",
        Statement,
        &[form("ORIGIN x, y", &["x", "y"])],
        "Move the graphics origin to a point",
    ),
    entry(
        "OSCLI",
        Statement,
        &[form("OSCLI command$", &["command$"])],
        "Send a string to the command line interpreter",
    ),
    entry(
        "OTHERWISE",
        Statement,
        &[form("OTHERWISE [statements]", &[])],
        "Start the part of CASE for all other values",
    ),
    entry(
        "PAGE",
        Value,
        &[form("PAGE", &[])],
        "The address where the program starts",
    ),
    entry(
        "PI",
        Value,
        &[form("PI", &[])],
        "The value of pi, 3.14159265",
    ),
    entry(
        "PLOT",
        Statement,
        &[form("PLOT code, x, y", &["code", "x", "y"])],
        "Do a graphics operation at a point",
    ),
    entry(
        "POINT",
        Function,
        &[form("POINT(x, y)", &["x", "y"])],
        "The colour at a point of the graphics area",
    ),
    entry(
        "POS",
        Value,
        &[form("POS", &[])],
        "The column of the text cursor",
    ),
    entry(
        "PRINT",
        Statement,
        &[form("PRINT [items]", &[])],
        "Show values and text on the screen",
    ),
    entry(
        "PRINT#",
        Statement,
        &[form(
            "PRINT#channel, value [, value...]",
            &["channel", "value"],
        )],
        "Write values to an open file",
    ),
    entry(
        "PROC",
        Statement,
        &[form("PROCname[(parameters)]", &[])],
        "Call a procedure that DEF PROC makes",
    ),
    entry(
        "PTR#",
        Function,
        &[
            form("PTR#channel", &["channel"]),
            form("PTR#channel = position", &[]),
        ],
        "Read or change the byte position in an open file",
    ),
    ext(
        "PYTHON$",
        Function,
        &[form("PYTHON$(script$, input$)", &["script$", "input$"])],
        "Run a Python script (needs --allow-shell)",
    ),
    entry(
        "QUIT",
        Statement,
        &[form("QUIT", &[])],
        "Stop the program and leave the interpreter",
    ),
    entry(
        "RAD",
        Function,
        &[form("RAD degrees", &["degrees"])],
        "Change degrees to radians",
    ),
    entry(
        "READ",
        Statement,
        &[form("READ variable [, variable...]", &["variable"])],
        "Read the next values of the DATA lines",
    ),
    entry(
        "RECTANGLE",
        Statement,
        &[form(
            "RECTANGLE [FILL] x, y, width [, height]",
            &["x", "y", "width", "height"],
        )],
        "Draw a rectangle, or a filled one with FILL",
    ),
    entry(
        "REM",
        Statement,
        &[form("REM text", &[])],
        "A remark: the rest of the line does not run",
    ),
    entry(
        "RENUMBER",
        Command,
        &[form("RENUMBER [start] [, step]", &["start", "step"])],
        "Give new numbers to the program lines",
    ),
    entry(
        "REPEAT",
        Statement,
        &[form("REPEAT", &[])],
        "Start a loop that UNTIL ends",
    ),
    entry(
        "REPORT",
        Statement,
        &[form("REPORT", &[]), form("REPORT$", &[])],
        "Show or give the message of the last error",
    ),
    entry(
        "RESTORE",
        Statement,
        &[
            form("RESTORE [line]", &["line"]),
            form("RESTORE +offset", &["offset"]),
            form("RESTORE DATA", &[]),
        ],
        "Select the DATA line that READ uses next",
    ),
    entry(
        "RETURN",
        Statement,
        &[form("RETURN", &[])],
        "Return from a subroutine that GOSUB called",
    ),
    entry(
        "RIGHT$",
        Function,
        &[form("RIGHT$(string$, count)", &["string$", "count"])],
        "The last characters of a string",
    ),
    ext(
        "RMDIR",
        Statement,
        &[form("RMDIR path$", &["path$"])],
        "Remove one empty directory",
    ),
    entry(
        "RND",
        Function,
        &[form("RND", &[]), form("RND(number)", &["number"])],
        "A random number",
    ),
    entry(
        "RUN",
        Command,
        &[form("RUN", &[])],
        "Run the program from its first line",
    ),
    entry(
        "SAVE",
        Command,
        &[form("SAVE file$", &["file$"])],
        "Save the program to a file",
    ),
    ext(
        "SAVEJSON",
        Statement,
        &[form("SAVEJSON file$, json$", &["file$", "json$"])],
        "Write JSON text to a file with indentation",
    ),
    entry(
        "SGN",
        Function,
        &[form("SGN number", &["number"])],
        "-1, 0 or 1 for a negative, zero or positive number",
    ),
    ext(
        "SHELL",
        Statement,
        &[form("SHELL command$", &["command$"])],
        "Run a host command and show its output (needs --allow-shell)",
    ),
    ext(
        "SHELL$",
        Function,
        &[form("SHELL$(command$)", &["command$"])],
        "Run a host command and give its output (needs --allow-shell)",
    ),
    ext(
        "SHELLERROR$",
        Value,
        &[form("SHELLERROR$", &[])],
        "Error output of the last host command (needs --allow-shell)",
    ),
    ext(
        "SHELLSTATUS",
        Value,
        &[form("SHELLSTATUS", &[])],
        "Exit status of the last host command (needs --allow-shell)",
    ),
    entry(
        "SIN",
        Function,
        &[form("SIN angle", &["angle"])],
        "Sine of an angle in radians",
    ),
    entry(
        "SOUND",
        Statement,
        &[form(
            "SOUND channel, amplitude, pitch, duration",
            &["channel", "amplitude", "pitch", "duration"],
        )],
        "Make a sound",
    ),
    entry(
        "SPC",
        Function,
        &[form("SPC(count)", &["count"])],
        "Print a number of spaces",
    ),
    entry(
        "SQR",
        Function,
        &[form("SQR number", &["number"])],
        "Square root",
    ),
    entry(
        "STEP",
        Statement,
        &[form("STEP step", &[])],
        "The value that FOR adds on each loop",
    ),
    entry(
        "STEREO",
        Statement,
        &[form("STEREO channel, position", &["channel", "position"])],
        "Set the stereo position of a sound channel",
    ),
    entry(
        "STOP",
        Statement,
        &[form("STOP", &[])],
        "Stop the program with a message",
    ),
    entry(
        "STR$",
        Function,
        &[form("STR$[~] number", &["number"])],
        "A number as a string, in hexadecimal with ~",
    ),
    entry(
        "STRING$",
        Function,
        &[form("STRING$(count, string$)", &["count", "string$"])],
        "A string repeated a number of times",
    ),
    entry(
        "SUM",
        Function,
        &[form("SUM(array())", &["array()"])],
        "The total of a numeric array, or a string array joined",
    ),
    entry(
        "SUMLEN",
        Function,
        &[form("SUMLEN(array$())", &["array$()"])],
        "The total length of the strings of a string array",
    ),
    entry(
        "SWAP",
        Statement,
        &[form(
            "SWAP variable1, variable2",
            &["variable1", "variable2"],
        )],
        "Exchange the values of two variables",
    ),
    entry(
        "TAB",
        Function,
        &[
            form("TAB(column)", &["column"]),
            form("TAB(column, row)", &["column", "row"]),
        ],
        "Move the text cursor to a column, or column and row",
    ),
    entry(
        "TAN",
        Function,
        &[form("TAN angle", &["angle"])],
        "Tangent of an angle in radians",
    ),
    entry(
        "THEN",
        Statement,
        &[form("THEN [statements]", &[])],
        "Start the part of IF that runs when TRUE",
    ),
    entry(
        "TIME",
        Value,
        &[form("TIME", &[]), form("TIME$", &[])],
        "The clock in centiseconds, or the date and time",
    ),
    entry(
        "TO",
        Statement,
        &[form("TO limit", &[])],
        "The last value of a FOR loop",
    ),
    ext(
        "TOJSON$",
        Function,
        &[form("TOJSON$(handle)", &["handle"])],
        "A list or a map as JSON text",
    ),
    entry(
        "TOP",
        Value,
        &[form("TOP", &[])],
        "The address of the end of the program",
    ),
    entry(
        "TRACE",
        Statement,
        &[
            form("TRACE ON", &[]),
            form("TRACE OFF", &[]),
            form("TRACE line", &["line"]),
        ],
        "Show the line numbers as the program runs",
    ),
    entry("TRUE", Value, &[form("TRUE", &[])], "The value -1"),
    entry(
        "UNTIL",
        Statement,
        &[form("UNTIL condition", &["condition"])],
        "End a REPEAT loop when a condition is TRUE",
    ),
    ext(
        "UPPER$",
        Function,
        &[form("UPPER$(string$)", &["string$"])],
        "A string in upper case",
    ),
    entry(
        "VAL",
        Function,
        &[form("VAL string$", &["string$"])],
        "The number at the start of a string",
    ),
    entry(
        "VDU",
        Statement,
        &[form("VDU code [, code...]", &[])],
        "Send codes to the screen driver",
    ),
    entry(
        "VPOS",
        Value,
        &[form("VPOS", &[])],
        "The row of the text cursor",
    ),
    entry(
        "WHEN",
        Statement,
        &[form("WHEN value [, value...]: statements", &["value"])],
        "Start the part of CASE for the values given",
    ),
    entry(
        "WHILE",
        Statement,
        &[form("WHILE condition", &["condition"])],
        "Start a loop that runs while a condition is TRUE",
    ),
];
