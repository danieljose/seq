# seq

A Rust implementation of the Unix `seq` command for Windows.

Prints a sequence of numbers from FIRST to LAST, in steps of INCREMENT.

## Installation

Download `seq.exe` from the [latest release](https://github.com/danieljose/seq/releases/latest) and place it in a directory in your `PATH`.

## Usage

```
seq [OPTION]... LAST
seq [OPTION]... FIRST LAST
seq [OPTION]... FIRST INCREMENT LAST
```

### Examples

```bash
# Print 1 to 5
seq 5

# Print 3 to 7
seq 3 7

# Print odd numbers 1 to 9
seq 1 2 9

# Count down from 10 to 1
seq 10 -1 1

# Floating point
seq 0.5 0.5 3.0

# Equal width (zero-padded)
seq -w 1 100

# Custom separator
seq -s ", " 1 5

# Printf-style format
seq -f "%05.2f" 1 0.5 3
```

### Options

| Option                    | Description                                        |
|---------------------------|----------------------------------------------------|
| `-f, --format=FORMAT`     | Use printf-style floating-point FORMAT              |
| `-s, --separator=STRING`  | Use STRING to separate numbers (default: `\n`)      |
| `-w, --equal-width`       | Equalize width by padding with leading zeroes       |
| `--help`                  | Display help and exit                               |
| `--version`               | Output version information and exit                 |

## Building from source

```bash
cargo build --release
```

The binary will be at `target/release/seq.exe`.

## License

MIT

---

*Live-coded with [Claude Code](https://claude.ai/claude-code)*
