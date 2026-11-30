# BBC BASIC Interpreter

A Rust implementation of the BBC BASIC language as found on the BBC Micro Model B.

## Features

- ✅ **Program Storage**: Store and execute complete programs with line numbers
- ✅ **Tokenizer**: Converts BBC BASIC source to internal token representation
- ✅ **Parser**: Parses tokenized lines into an Abstract Syntax Tree (AST)
- ✅ **Executor**: Executes parsed statements with full variable and control flow support
- ✅ **Dual Mode**: Immediate execution OR program storage
- ✅ **32K RAM Emulation**: Authentic BBC Micro memory model
- ✅ **Variable Types**: Integer (%), Real (float), and String ($)
- ✅ **Arrays**: Multi-dimensional arrays with DIM statement
- ✅ **Control Flow**: FOR...NEXT loops, GOTO, GOSUB/RETURN
- ✅ **I/O**: PRINT and INPUT statements
- ✅ **Program Commands**: RUN, LIST, NEW
- ✅ **Terminal IDE**: a full-screen editor, a run screen with text and graphics, and a file browser (`--ide`)
- ✅ **Sound**: `SOUND` and `ENVELOPE` on a model of the BBC Micro sound chip, through the speakers or into a WAV file
- ✅ **Star commands**: `*CAT`, `*FX` and the other safe commands, in a program and at the prompt
- ✅ **Host commands and Python**: `SHELL$` and `PYTHON$`, only with the option `--allow-shell`

## Quick Start

### Build and Run

```bash
# Build the interpreter
cargo build --release

# Run interactively
cargo run --release

# Or run the binary directly
./target/release/bbc-basic-interpreter

# Start the terminal IDE, with an optional program file
./target/release/bbc-basic-interpreter --ide examples/sinewave.bas

# Options: open no audio device, record the sound, permit host commands,
# give each host command 120 seconds
./target/release/bbc-basic-interpreter --no-sound
./target/release/bbc-basic-interpreter --sound-wav tune.wav
./target/release/bbc-basic-interpreter --allow-shell --ide
./target/release/bbc-basic-interpreter --allow-shell --shell-time-limit 120
```

### Terminal IDE

`--ide` starts a full-screen IDE in the terminal, with 3 modes on a tab bar. Tab goes to the next mode and Shift-Tab goes back, except when the list of suggestions shows. Tab never puts a tab character in the program.

- **EDIT**: the program text with its line numbers. A line with a fault gets a mark with the error message. Ctrl-N renumbers the program.
- **RUN**: Ctrl-R runs the program from each mode. The pane shows the text screen of the mode, with the BBC colours and `PRINT TAB(x, y)`, and the graphics with 2 pixels in each character cell. `INPUT` and `GET` take their keys in the pane, and Escape stops the program. After a run, the pane has a `>` prompt for typed commands. Enter on an empty prompt after an error goes to the line of the error in EDIT.
- **FILES**: Ctrl-O shows the directory. Enter opens a file, `s` saves under a new name, `n` makes a new program and `d` deletes a file. Ctrl-S saves from each mode.

The code helper of EDIT:

- **Suggestions**: when a word has 2 characters, a list of matching keywords, procedures, functions and variables of the program shows below the cursor. Ctrl-Space opens the list at once. Up and Down select, Tab puts the selected name in the text, and Escape closes the list. Enter puts the name in the text only after Up or Down. Else Enter gives a new line. A keyword goes in upper case, and a function gets its `(`.
- **Syntax line**: when the cursor is in the values of a statement or a function, its form shows above the cursor, with the current value highlighted. A comma moves the highlight. This also works for a `PROC` or `FN` of the program, with the names of its DEF. Escape hides the line until the next change of the text.
- The list has the keywords that the interpreter runs, and the extensions with the tag `ext`. The syntax forms follow the BBC BASIC Reference Manual (riscos.com). The descriptions are our own text.
- There are no suggestions in a string, a `REM`, a `DATA` line or a star command.

F1 shows each key. Ctrl-Q quits, with a question if the program has changes that are not saved. The IDE needs a terminal of 60 by 16 or larger.

### Sound

`SOUND channel, amplitude, pitch, duration` and `ENVELOPE` (14 values) work as on a BBC Micro with MOS 1.20. A model of the SN76489 chip makes the samples, with the pitch rule of the MOS: pitch 53 is 266.5 Hz, about a quarter of a semitone above the note names of the User Guide. Each channel has a queue of 5 notes, and `ADVAL(-5)` to `ADVAL(-8)` give the free places (15 bytes when empty). A SOUND to a full queue waits, and Escape stops the wait. `EXIT`, `QUIT` and the end of piped input wait for the queued notes, for a maximum of 60 seconds.

- The first SOUND opens the default audio device. `--no-sound` opens no device, and the queues keep their timing. If the device takes no samples for half a second, the interpreter shows one note ("No sound: the audio device takes no samples") and continues with no sound.
- `--sound-wav file.wav` records the sound of the run into a WAV file (16-bit, mono). It also works with `--no-sound`.
- `--sound-map` prints the pitch values with their frequency and the nearest note. `--sound-map C4` or `--sound-map 440` gives the nearest pitch values. `--sound-map --play` lets you select a note with the arrow keys and play it with Enter.
- `NOTE("C4")` gives the nearest pitch value for a note name (an extension). A wrong name gives "Bad note", `ERR` 159.
- `TEMPO`, `VOICE` and `VOICES` give "Not supported on the BBC Micro".

### Star commands

A `*` statement, `OSCLI text$` and a `*` line at the prompt run one command of a fixed table. No text goes to the shell of the host computer, also with `--allow-shell`.

- `*CAT` and `*.` list the programs of a directory (`*CAT 0` and `*CAT :0` list the working directory). `*DIR dir` changes the working directory. `*DELETE file` deletes a file. `*HELP` shows the name and the version.
- `*FX 15` and `*FX 21,0` empty the keyboard buffer. `*FX 21,4` to `*FX 21,7` empty a sound queue.
- `*TAPE`, `*DISC`, `*DISK`, `*DRIVE`, `*OPT`, `*TV`, `*KEY` and `*MOTOR` have no effect, so that old programs run.
- Each other command gives "Bad command", `ERR` 254. A carriage return ends the command text, as in the MOS.

### Host commands and Python

These extensions start programs on the host computer, so they are off by default. Start the interpreter with `--allow-shell` to permit them. Without the option, each form gives "Shell not permitted", `ERR` 160, and starts no process.

**Warning:** do not use `--allow-shell` to run a program from a source that you do not trust. A program with the permission can run each command that your user account can run.

- `out$ = SHELL$("command")` runs `/bin/sh -c command` and gives its output, with the final new line removed. `SHELL "command"` shows the output as it comes. `SHELLSTATUS` gives the exit status of the last command (127 for a command that is not there), and `SHELLERROR$` gives its error output.
- `out$ = PYTHON$("script.py", input$)` runs `python3` (or the program in `BBCBASIC_PYTHON`) with the script, and gives `input$` on its standard input. No shell is used. JSON text is the convention for structured data: see `examples/python_stats.bas` and `examples/python/stats.py`. A script that fails gives "Python error", `ERR` 162, with the last line of its error output.
- A command has 30 seconds, then it stops with "Shell time limit", `ERR` 161. `--shell-time-limit seconds` changes the limit to a whole number from 1 to 86400, at the prompt and in the IDE. The option needs `--allow-shell`, and a bad value gives the usage line. Escape stops it with `ERR` 17. The output of `SHELL$` has the string limit of 65535 characters.
- A command has no terminal, so it cannot ask for a password: `sudo` or a git prompt fails at once. A command that a signal stops gives "Shell command stopped", `ERR` 163. When the command ends, its background jobs stop too.
- In the IDE, the first host command of each run shows the full command and asks: Y runs it once, A runs each command of the run, and N or Escape refuses with "Shell command refused", `ERR` 160. The question is on its own line, so text that a `PRINT` wrote before it stays on the line above. The prompt mode asks nothing.

### Interactive REPL

The interpreter supports two modes:

**Program Mode (with line numbers):**
```
BBC BASIC Interpreter v0.1.0
Type 'EXIT' to quit, 'HELP' for help

> 10 FOR I% = 1 TO 5
> 20 PRINT I%
> 30 NEXT I%
> 40 END
> LIST
10 FOR I% = 1 TO 5
20 PRINT I%
30 NEXT I%
40 END
> RUN
1
2
3
4
5
> NEW
Program cleared
> EXIT
Goodbye!
```

**Immediate Mode (no line numbers):**
```
> A% = 42
> PRINT "The answer is"; A%
The answer is42
> FOR I% = 1 TO 5
> PRINT I%
> NEXT I%
1
2
3
4
5
```

## Supported Statements

### Variables & Assignment
```basic
LET A% = 42              ' Integer variable
B = 3.14                 ' Real variable (LET optional)
C$ = "HELLO"             ' String variable
```

### Expressions
```basic
X = 2 + 3 * 4            ' Arithmetic with correct precedence
Y = (5 + 3) / 2          ' Parentheses
Z% = 2 ^ 8               ' Power operator (256)
```

### Output
```basic
PRINT "Hello, World!"    ' Print string
PRINT A%                 ' Print variable
PRINT "X="; X            ' Multiple items with semicolon
PRINT A%, B%, C%         ' Comma separator (tab stops)
```

### Input
```basic
INPUT A%                 ' Read integer
INPUT B$                 ' Read string
INPUT X, Y, Z            ' Multiple variables
```

### Loops
```basic
FOR I% = 1 TO 10         ' Simple loop
  PRINT I%
NEXT I%

FOR I% = 10 TO 1 STEP -1 ' Countdown
  PRINT I%
NEXT I%
```

### Arrays
```basic
DIM A%(10)               ' 1D array (0-10, 11 elements)
DIM B%(5, 10)            ' 2D array
DIM C$(20)               ' String array
```

### Control Flow
```basic
GOTO 100                 ' Jump to line
GOSUB 1000               ' Call subroutine
RETURN                   ' Return from subroutine
END                      ' End program
STOP                     ' Stop execution
REM This is a comment    ' Comment
```

## Variable Types

- **Integer (%)**: 32-bit signed integers
  - Example: `A%`, `COUNT%`, `INDEX%`
- **Real (no suffix)**: 64-bit floating point
  - Example: `X`, `PI`, `RESULT`
- **String ($)**: Variable-length strings (max 65535 chars)
  - Example: `NAME$`, `MESSAGE$`, `LINE$`

## Binary Operators (by precedence)

1. `^` - Power
2. `*`, `/` - Multiply, Divide
3. `DIV`, `MOD` - Integer division, Modulo
4. `+`, `-` - Add, Subtract
5. `=`, `<>`, `<`, `>`, `<=`, `>=` - Comparison

## Development

### Run Tests
```bash
# Run all tests
cargo test

# Run specific module tests
cargo test tokenizer::tests
cargo test parser::tests
cargo test executor::tests

# Run with output
cargo test -- --nocapture
```

### Project Structure
```
src/
├── main.rs           # REPL entry point
├── lib.rs            # Library root
├── tokenizer/        # Source → Tokens
├── parser/           # Tokens → AST
├── executor/         # AST → Execution
├── variables/        # Variable storage
├── memory/           # 32K RAM emulation
└── [other modules]   # Future expansion
```

## Test Coverage

- **3341 tests** covering all major components
- **Test-Driven Development (TDD)** methodology
- Property-based testing for variable storage
- Unit tests for all statement types
- Graphics tests with PLOT modes, CIRCLE, ELLIPSE, ORIGIN, POINT function
- Program tests that run complete programs and the example programs

## Implementation Status: Partial

This interpreter implements most of the standard BBC BASIC features from the BBC Micro Model B. See "Known Limitations" for the features that do not work.

### Implemented Features

- **Control Flow**: IF...THEN...ELSE (THEN is optional), CASE...OF...WHEN...OTHERWISE...ENDCASE, FOR...NEXT, REPEAT...UNTIL, WHILE...ENDWHILE, GOTO, GOSUB...RETURN
- **Variables**: Integer (%), Real, String ($), Arrays (multi-dimensional), and the print format variable `@%`. Compound assignment (`S% += 2`, `A(I%) -= 1`, `X MOD= 3`) for a variable, an array element and a structure member
- **Whole arrays (BBC BASIC for Windows)**: `A() = B()`, `A() = 5`, `A() = 1, 2, 3`, `A() = B() * 2 + C()` element by element from left to right, the compound forms, the matrix product `A() = B() . C()`, and the functions `SUM`, `SUMLEN`, `MOD(a())` and `DIM(a(), n)`. The arrays must have the same count of elements, or the result is Type mismatch
- **Structures (BBC BASIC for Windows)**: `DIM point{x, y%, name$}` and `point.x`. Array members (`layer.weights(1, 2)`), nested structures (`shape.pos.x`), arrays of structures (`DIM t{(1000) x, n%}` and `t{(I%)}.n%`), a structure from a prototype (`DIM b{} = a{}`), a copy (`b{} = a{}`), and a structure parameter by reference (`DEF PROCmove(p{}, dx)`). A member or an array element can be the FOR variable. "Bad use of structure" is `ERR` 56
- **Libraries (BBC BASIC for Windows)**: `INSTALL "name"` loads a file of DEF PROC and DEF FN routines, which need no line numbers. A routine of the program wins over a library routine, and the last library wins over an earlier one. RUN and CHAIN keep the libraries, and NEW and LOAD remove them. A library keeps its own DATA with `LOCAL DATA` and `RESTORE +n`. INSTALL searches the directory of the program file, the working directory, then each directory of `BBCBASIC_LIB`. A name with a directory part, such as `"lib/numbers"`, searches only the first 2, so a program finds the libraries beside it from each start directory. "Bad library" is `ERR` 158. See `examples/lib/` and `examples/library_demo.bas`
- **Functions**: DEF FN with parameters, user-defined procedures (DEF PROC...ENDPROC)
- **Keyword short forms**: `P.` for PRINT, `L.` for LIST and the other forms of the BBC Micro User Guide
- **Compact lines**: no space is necessary after a line number (`10PRINT 1`, `50:`), before a number after a keyword (`GOTO40`, `PRINT1`) or before the argument of `CHR$`, `STR$`, `GET$` and `INKEY$` (`CHR$65`), as in the BASIC 2 ROM. A line with only `:` is an empty line
- **Sound**: SOUND, ENVELOPE, ADVAL(-5) to ADVAL(-8) (see "Sound")
- **Star commands**: `*` statements and OSCLI (see "Star commands")
- **Built-in Functions**: SIN, COS, TAN, ASN, ACS, ATN, LOG, LN, EXP, SQR, ABS, SGN, INT, PI, DEG, RAD, RND, EVAL. A function of one value works with no brackets (`LEN A$`, `SIN X`)
- **String Functions**: LEFT$, RIGHT$, MID$, CHR$, ASC, STR$, VAL, LEN, INSTR
- **Graphics**: MOVE, DRAW, PLOT (lines, points, triangles, circles and ellipses), CIRCLE, ELLIPSE, RECTANGLE (each with FILL), FILL, CLG, GCOL with a colour for each pixel, COLOUR
- **Graphics Origin**: ORIGIN x,y command for coordinate transformation
- **Pixel Reading**: POINT(x,y) function returns pixel state
- **File I/O**: OPENIN, OPENOUT, OPENUP, PRINT#, INPUT#, BGET#, BPUT#, PTR#, EXT#, EOF#, CLOSE#
- **Error Handling**: ON ERROR GOTO, ON ERROR with statements, ON ERROR OFF, ERR, ERL, REPORT, ERROR statement
- **Other**: DATA, READ, RESTORE, DIM, LOCAL, SWAP, END, STOP, QUIT, CLS, LIST, NEW, OLD, SAVE, LOAD, CHAIN

### 📊 Test Results

- **3341 total tests** - All passing (712 library + 8 binary + 2621 program tests in one test program, `tests/it`, with a corpus of 31 programs in `tests/corpus`)
- Zero warnings with `cargo clippy --all-targets -- -D warnings`
- `cargo fmt --check` passes

### Known Limitations

- **Sound**: the sound needs an audio device that takes samples. In some terminal sessions the device takes none, and the interpreter then continues with no sound. The function keys of `*KEY` are not supported.
- **Numbers**: integer `+`, `-` and `*` give "Too big" on overflow. A BBC Micro changes to real arithmetic. `PRINT` puts a number at the right of a field of 10 characters, as a BBC Micro does: `PRINT ;42` prints it with no padding, and `@%` sets the width and the format. A whole number with more digits than the format, and a value below 0.1, print in exponent form, as the BBC BASIC 2 ROM does.
- **Limits**: a call or an expression that nests too deep gives "No room": 1200 levels of evaluation (a simple recursive function to a depth of about 280), and 10000 entries for GOSUB, PROC and each loop type. A DIM larger than 512 MiB gives "No room".
- **Screen**: the command prompt shows no graphics and no colours: use the terminal IDE (`--ide`) for them. The interpreter starts in mode 0, not mode 7. `POINT` gives the colour number, and -1 off the screen. In the IDE, the text screen and the picture share a centre but not always a width.
- **Not implemented**: `CALL`, `USR`, the star commands that need machine code memory (`*LOAD`, `*SAVE`, `*RUN` with addresses, and `*CODE`, `*LINE`, `*SPOOL`, `*EXEC`, `*ROM`, `*BASIC`, which give "Bad command"), and the PLOT codes for dotted lines, line fills, parallelograms, arcs, segments, sectors and block moves.
- **Keyboard**: `GET` and `GET$` use the raw terminal mode. That mode is tested through a pseudo-terminal only.
- **Files**: `PRINT#` writes text, not the binary records of a BBC Micro. Each value is one line of the file, and `INPUT#` reads one line for each variable. A string that holds a line feed or a carriage return gives `Bad record` (`ERR` 155). A read past the end of the file gives `EOF` (`ERR` 223).
- **Immediate mode**: a loop typed on more than one line with no line numbers does not work. A typed line is one unit.

### Non-Standard Extensions

The following functions are **NOT** part of the original BBC BASIC specification but are provided as modern extensions:

- `STRING$` - Repeat a string N times
- `LOADJSON$(file$)` - Read a JSON file as compact JSON text. The keys keep the order of the file
- `SAVEJSON file$, json$` - Write JSON text to a file with indentation
- `JSONVALID(json$)` - TRUE when the text is correct JSON
- `LISTDIR$(path$)` - The names in a directory, in name order, with `CHR$(10)` between them. A sub-directory name ends with `/`
- `MKDIR path$` - Make one directory
- `RMDIR path$` - Remove one empty directory
- `NEWLIST`, `LISTADD l, v`, `LISTSET l, i, v`, `LISTINSERT l, i, v`, `LISTREMOVE l, i`, `LISTCLEAR l`, `LISTLEN(l)`, `LISTGET(l, i)`, `LISTGET$(l, i)`, `LISTISSTR(l, i)` - Lists that grow. A program holds a list by a handle in a numeric variable. The index starts at 0
- `NEWMAP`, `MAPPUT m, key$, v`, `MAPGET(m, key$)`, `MAPGET$(m, key$)`, `MAPHAS(m, key$)`, `MAPLEN(m)`, `MAPKEY$(m, n)`, `MAPISSTR(m, key$)`, `MAPREMOVE m, key$`, `MAPCLEAR m` - Maps from a text key to a value, with the keys in the order of the puts
- `FOR EACH v IN collection ... NEXT` - One pass for each element of a list or each key of a map. `NEXT EACH` also ends the loop
- `JSONTOLIST(json$)`, `JSONTOMAP(json$)`, `TOJSON$(handle)`, `LISTKIND$(l, i)`, `MAPKIND$(m, key$)`, `LISTADDCOL l, h`, `MAPPUTCOL m, key$, h` - Convert between JSON text and lists and maps. A nested collection that a program puts by hand needs `LISTADDCOL` or `MAPPUTCOL`
- `UPPER$(s$)`, `LOWER$(s$)` - Change the case of a string
- `REPORT$` - The text of the last error, with no bracket
- `JSONGET$(json$, path$)`, `JSONGET(json$, path$)` - Read a string or a number at a path of a JSON text
- `JSONTYPE$(json$, path$)` - `object`, `array`, `string`, `number`, `boolean`, `null` or `missing`
- `JSONLEN(json$, path$)`, `JSONKEY$(json$, path$, n)` - The count of an array, an object or a string, and key n of an object (from 0)
- `JSONSET$(json$, path$, value)`, `JSONSETJSON$(json$, path$, fragment$)` - A copy of the text with a value or a JSON fragment at the path
- `JSONADD$(json$, path$, value)`, `JSONDEL$(json$, path$)` - A copy of the text with a value added to an array, or with a value removed

- `MATTRANSPOSE dest(), src()`, `MATINVERSE dest(), src()`, `MATRELU`, `MATSIGMOID`, `MATTANH`, `MATSOFTMAX dest(), src()` - Matrix and machine learning statements. The result goes in the first array, which must have a DIM with the correct count of elements. A matrix is an array of 2 dimensions, `a(row, column)`, with row 0 and column 0 in use
- `MATDET(a())`, `MATMEAN(a())`, `MATSTDEV(a())`, `MATMIN(a())`, `MATMAX(a())`, `MATDOT(a(), b())` - Matrix functions that give a number. `MATSTDEV` is the population standard deviation
- `NOTE(name$)` - The nearest pitch value of `SOUND` for a note name such as `C4` or `F#3`
- `SHELL$(command$)`, `SHELL command$`, `SHELLSTATUS`, `SHELLERROR$`, `PYTHON$(script$, input$)` - Host commands and Python scripts, only with `--allow-shell` (see "Host commands and Python")

A JSON path has keys with dots (`user.name`), array indices from 0 in square brackets (`items[2]`), and `["my key"]` for a key with a space or a dot. An empty path is the root.

Errors of the extensions: "Bad JSON" is `ERR` 150, "Bad directory" 151, "Bad path" 152, "Bad collection" 153, "No such key" 154, "Bad record" 155, "FOR EACH without matching NEXT" 156, "Singular matrix" 157, "Bad library" 158, "Bad note" 159, "Shell not permitted" and "Shell command refused" 160, "Shell time limit" 161, "Python error" 162 and "Shell command stopped" 163. `ON ERROR` catches each one.


These are documented in `src/extensions/mod.rs`.

## Examples

### Simple Countdown
```basic
> FOR I% = 5 TO 1 STEP -1
> PRINT I%
> NEXT I%
5
4
3
2
1
```

### Variable Math
```basic
> A% = 10
> B% = 20
> C% = A% + B% * 2
> PRINT "Result:"; C%
Result:50
```

### String Variables
```basic
> NAME$ = "BBC Micro"
> PRINT "Welcome to "; NAME$
Welcome to BBC Micro
```

### Graphics Demo
```basic
> CLG
> GCOL 0, 255
> MOVE 400, 400
> DRAW 600, 400
> DRAW 600, 600
> DRAW 400, 600
> DRAW 400, 400
> CIRCLE 500, 500, 100
```

### User-Defined Functions
```basic
> DEF FNfactorial(n) = IF n<=1 THEN 1 ELSE n*FNfactorial(n-1)
> PRINT FNfactorial(5)
120
```

### Procedures with Parameters
```basic
> DEF PROCSquare(x, y, size)
>   RECTANGLE x, y, size, size
> ENDPROC
>
> PROCSquare(100, 100, 50)
> PROCSquare(200, 200, 75)
```

## Demo Programs

The project includes several demo programs:

| File | Description |
|------|-------------|
| `examples/graphics_demo.bas` | Graphics primitives demo |
| `examples/advanced_graphics_demo.bas` | Advanced graphics with shapes |
| `examples/test_while.bas` | WHILE loop demonstration |
| `examples/test_error_handling.bas` | Error handling demo |
| `examples/sinewave.bas` | Sine wave text animation |
| `examples/neural.bas` | A neural network learns 3 shapes, with most of the extensions in one program. Choose 1 at the prompt, or 2 in the IDE to see it learn in colour |
| `examples/neuralnet.bas` | A neural network with the shape that you choose: the inputs, the hidden layers, the outputs and the activation of each layer, as one line such as `6 24:tanh 1:sigmoid`. It learns parity, a spiral or a sine curve |
| `examples/mnist.bas` | A neural network learns to read the handwritten digits of MNIST, and shows test digits as text pictures. Download the data first (see below) |

### The neural network examples

`neuralnet.bas` and `mnist.bas` write whole-array code (the matrix product `.` and `MATRELU`, `MATSOFTMAX` and the other matrix statements) for the network that you choose to a temporary library, and `INSTALL` it. So each step of the network runs in Rust. Each question has a default value: press Return to keep it. The activations are `sigmoid`, `tanh`, `relu`, `linear` and `softmax` (output layer only).

`mnist.bas` needs the 4 MNIST files (about 11 MB to download, 55 MB unpacked) in a folder `mnist` of the working directory. The repository does not include them, and `.gitignore` excludes the folder. Get them one time:

```bash
mkdir mnist && cd mnist
for f in train-images-idx3-ubyte train-labels-idx1-ubyte t10k-images-idx3-ubyte t10k-labels-idx1-ubyte; do
  curl -O https://ossci-datasets.s3.amazonaws.com/mnist/$f.gz && gunzip $f.gz
done
cd ..
```

Then type `CHAIN "examples/mnist.bas"` at the prompt. With the release build, the defaults (10000 training images, 5 epochs) train in about 13 seconds to about 93% on 2000 test images. All 60000 training images for 3 epochs take about 1 minute and about 500 MB of memory, and give about 97% on the 10000 test images.

## License

This project is an educational implementation of BBC BASIC.

## Acknowledgments

Based on the BBC BASIC language specification from the BBC Micro Model B.
