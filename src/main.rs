use std::env;
use std::io::{self, Write, BufWriter};
use std::process;

const VERSION: &str = "0.1.0";

fn print_help() {
    println!("Usage: seq [OPTION]... LAST");
    println!("  or:  seq [OPTION]... FIRST LAST");
    println!("  or:  seq [OPTION]... FIRST INCREMENT LAST");
    println!("Print numbers from FIRST to LAST, in steps of INCREMENT.");
    println!();
    println!("Options:");
    println!("  -f, --format=FORMAT   use printf style floating-point FORMAT");
    println!("  -s, --separator=SEP   use SEP to separate numbers (default: \\n)");
    println!("  -w, --equal-width     equalize width by padding with leading zeroes");
    println!("      --help            display this help and exit");
    println!("      --version         output version information and exit");
    println!();
    println!("If FIRST or INCREMENT is omitted, it defaults to 1.");
    println!("FIRST, INCREMENT, and LAST are interpreted as floating point values.");
    println!("INCREMENT is usually positive if FIRST is smaller than LAST, and");
    println!("negative if FIRST is greater than LAST. INCREMENT must not be 0.");
}

fn print_version() {
    println!("seq {VERSION}");
}

/// Count the number of decimal places in a number string.
fn decimal_places(s: &str) -> usize {
    if let Some(pos) = s.find('.') {
        s.len() - pos - 1
    } else {
        0
    }
}

/// Determine the integer width needed for equal-width formatting.
fn equal_width_len(first: f64, last: f64, precision: usize) -> usize {
    let format_num = |n: f64| -> String {
        if precision == 0 {
            format!("{}", n as i64)
        } else {
            format!("{:.prec$}", n, prec = precision)
        }
    };
    let first_s = format_num(first);
    let last_s = format_num(last);
    first_s.len().max(last_s.len())
}

/// Validate a printf-style format string for a single float.
/// Supports %[flags][width][.precision]<conversion> where conversion is one of e, f, g, E, F, G, a, A.
fn validate_format(fmt: &str) -> bool {
    let bytes = fmt.as_bytes();
    let mut count = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            i += 1;
            if i >= bytes.len() {
                return false;
            }
            if bytes[i] == b'%' {
                // literal %%
                i += 1;
                continue;
            }
            count += 1;
            if count > 1 {
                return false;
            }
            // skip flags
            while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'0' | b'#' | b'\'') {
                i += 1;
            }
            // skip width
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            // skip .precision
            if i < bytes.len() && bytes[i] == b'.' {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            // conversion
            if i >= bytes.len() || !matches!(bytes[i], b'e' | b'f' | b'g' | b'E' | b'F' | b'G' | b'a' | b'A') {
                return false;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    count == 1
}

/// Format a number using a printf-style format string.
fn printf_format(fmt: &str, value: f64) -> String {
    let bytes = fmt.as_bytes();
    let mut result = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            i += 1;
            if i < bytes.len() && bytes[i] == b'%' {
                result.push('%');
                i += 1;
                continue;
            }
            // Parse flags
            let mut left_align = false;
            let mut sign_plus = false;
            let mut sign_space = false;
            let mut zero_pad = false;
            let mut alt_form = false;
            while i < bytes.len() {
                match bytes[i] {
                    b'-' => left_align = true,
                    b'+' => sign_plus = true,
                    b' ' => sign_space = true,
                    b'0' => zero_pad = true,
                    b'#' => alt_form = true,
                    _ => break,
                }
                i += 1;
            }
            // Parse width
            let mut width: usize = 0;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                width = width * 10 + (bytes[i] - b'0') as usize;
                i += 1;
            }
            // Parse precision
            let mut precision: Option<usize> = None;
            if i < bytes.len() && bytes[i] == b'.' {
                i += 1;
                let mut prec: usize = 0;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    prec = prec * 10 + (bytes[i] - b'0') as usize;
                    i += 1;
                }
                precision = Some(prec);
            }
            // Conversion
            let conv = bytes[i] as char;
            i += 1;

            let formatted = match conv {
                'f' | 'F' => {
                    let p = precision.unwrap_or(6);
                    format!("{:.prec$}", value, prec = p)
                }
                'e' => {
                    let p = precision.unwrap_or(6);
                    format_scientific(value, p, false)
                }
                'E' => {
                    let p = precision.unwrap_or(6);
                    format_scientific(value, p, true)
                }
                'g' => {
                    let p = precision.unwrap_or(6).max(1);
                    format_g(value, p, false, alt_form)
                }
                'G' => {
                    let p = precision.unwrap_or(6).max(1);
                    format_g(value, p, true, alt_form)
                }
                'a' | 'A' => {
                    // hex float - fall back to %e
                    let p = precision.unwrap_or(6);
                    format_scientific(value, p, conv == 'A')
                }
                _ => String::from("?"),
            };

            // Apply sign
            let formatted = if sign_plus && value >= 0.0 && !formatted.starts_with('-') {
                format!("+{formatted}")
            } else if sign_space && value >= 0.0 && !formatted.starts_with('-') {
                format!(" {formatted}")
            } else {
                formatted
            };

            // Apply width and alignment
            if width > 0 && formatted.len() < width {
                let pad = width - formatted.len();
                if left_align {
                    result.push_str(&formatted);
                    for _ in 0..pad {
                        result.push(' ');
                    }
                } else if zero_pad && !left_align {
                    if formatted.starts_with('-') || formatted.starts_with('+') || formatted.starts_with(' ') {
                        result.push(formatted.as_bytes()[0] as char);
                        for _ in 0..pad {
                            result.push('0');
                        }
                        result.push_str(&formatted[1..]);
                    } else {
                        for _ in 0..pad {
                            result.push('0');
                        }
                        result.push_str(&formatted);
                    }
                } else {
                    for _ in 0..pad {
                        result.push(' ');
                    }
                    result.push_str(&formatted);
                }
            } else {
                result.push_str(&formatted);
            }
        } else {
            result.push(bytes[i] as char);
            i += 1;
        }
    }
    result
}

fn format_scientific(value: f64, precision: usize, upper: bool) -> String {
    if value == 0.0 {
        let e_char = if upper { 'E' } else { 'e' };
        return format!("{:.prec$}{e_char}+00", 0.0, prec = precision, e_char = e_char);
    }
    let exp = value.abs().log10().floor() as i32;
    let mantissa = value / 10f64.powi(exp);
    let e_char = if upper { 'E' } else { 'e' };
    if exp >= 0 {
        format!("{:.prec$}{e_char}+{exp:02}", mantissa, prec = precision, e_char = e_char, exp = exp)
    } else {
        format!("{:.prec$}{e_char}-{exp:02}", mantissa, prec = precision, e_char = e_char, exp = exp.unsigned_abs())
    }
}

fn format_g(value: f64, precision: usize, upper: bool, alt_form: bool) -> String {
    if value == 0.0 {
        if alt_form {
            return format!("{:.prec$}", 0.0, prec = precision - 1);
        }
        return String::from("0");
    }
    let exp = value.abs().log10().floor() as i32;
    if exp < -4 || exp >= precision as i32 {
        let s = format_scientific(value, precision - 1, upper);
        if alt_form {
            return s;
        }
        // trim trailing zeros in mantissa (before e/E)
        if let Some(e_pos) = s.find(if upper { 'E' } else { 'e' }) {
            let mantissa = s[..e_pos].trim_end_matches('0').trim_end_matches('.').to_string();
            format!("{}{}", mantissa, &s[e_pos..])
        } else {
            s
        }
    } else {
        let digits_after = if precision as i32 - 1 - exp > 0 {
            (precision as i32 - 1 - exp) as usize
        } else {
            0
        };
        let s = format!("{:.prec$}", value, prec = digits_after);
        if alt_form {
            return s;
        }
        // trim trailing zeros
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    }
}

/// Format a number for output.
fn format_number(value: f64, precision: usize, width: usize, format: &Option<String>) -> String {
    if let Some(fmt) = format {
        printf_format(fmt, value)
    } else if width > 0 {
        if precision == 0 {
            format!("{:0>width$}", value as i64, width = width)
        } else {
            let s = format!("{:.prec$}", value, prec = precision);
            // pad with leading zeros
            if s.len() < width {
                if s.starts_with('-') {
                    format!("-{:0>w$}", &s[1..], w = width - 1)
                } else {
                    format!("{:0>width$}", s, width = width)
                }
            } else {
                s
            }
        }
    } else if precision == 0 {
        format!("{}", value as i64)
    } else {
        format!("{:.prec$}", value, prec = precision)
    }
}

fn parse_number(s: &str) -> Result<f64, String> {
    // Support hex integers like 0x1F
    if s.starts_with("0x") || s.starts_with("0X") {
        match i64::from_str_radix(&s[2..], 16) {
            Ok(v) => return Ok(v as f64),
            Err(e) => return Err(format!("invalid hexadecimal number '{}': {}", s, e)),
        }
    }
    match s.parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(format!("invalid floating point argument: '{}'", s)),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    let mut format: Option<String> = None;
    let mut separator = String::from("\n");
    let mut equal_width = false;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "--help" => {
                print_help();
                process::exit(0);
            }
            "--version" => {
                print_version();
                process::exit(0);
            }
            "-w" | "--equal-width" => {
                equal_width = true;
            }
            "-f" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("seq: option '-f' requires an argument");
                    process::exit(1);
                }
                format = Some(args[i].clone());
            }
            "-s" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("seq: option '-s' requires an argument");
                    process::exit(1);
                }
                separator = args[i].clone();
            }
            _ if arg.starts_with("--format=") => {
                format = Some(arg["--format=".len()..].to_string());
            }
            _ if arg.starts_with("--separator=") => {
                separator = arg["--separator=".len()..].to_string();
            }
            _ if arg.starts_with("-f") && arg.len() > 2 => {
                format = Some(arg[2..].to_string());
            }
            _ if arg.starts_with("-s") && arg.len() > 2 => {
                separator = arg[2..].to_string();
            }
            // Handle negative numbers: if starts with - and the rest parses as a number
            _ if arg.starts_with('-') && arg.len() > 1 => {
                if parse_number(arg).is_ok() {
                    positional.push(arg.clone());
                } else {
                    eprintln!("seq: unrecognized option '{arg}'");
                    process::exit(1);
                }
            }
            _ => {
                positional.push(arg.clone());
            }
        }
        i += 1;
    }

    if let Some(ref fmt) = format {
        if !validate_format(fmt) {
            eprintln!("seq: format '{}' has no % directive or invalid format", fmt);
            process::exit(1);
        }
        if equal_width {
            eprintln!("seq: format string may not be specified when printing equal width strings");
            process::exit(1);
        }
    }

    // Unescape separator: handle \n, \t, etc.
    separator = unescape(&separator);

    let (first, increment, last) = match positional.len() {
        1 => {
            let last = match parse_number(&positional[0]) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("seq: {e}");
                    process::exit(1);
                }
            };
            (1.0, 1.0, last)
        }
        2 => {
            let first = match parse_number(&positional[0]) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("seq: {e}");
                    process::exit(1);
                }
            };
            let last = match parse_number(&positional[1]) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("seq: {e}");
                    process::exit(1);
                }
            };
            let inc = if first <= last { 1.0 } else { -1.0 };
            (first, inc, last)
        }
        3 => {
            let first = match parse_number(&positional[0]) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("seq: {e}");
                    process::exit(1);
                }
            };
            let inc = match parse_number(&positional[1]) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("seq: {e}");
                    process::exit(1);
                }
            };
            let last = match parse_number(&positional[2]) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("seq: {e}");
                    process::exit(1);
                }
            };
            (first, inc, last)
        }
        0 => {
            eprintln!("seq: missing operand");
            eprintln!("Try 'seq --help' for more information.");
            process::exit(1);
        }
        _ => {
            eprintln!("seq: extra operand '{}'", positional[3]);
            eprintln!("Try 'seq --help' for more information.");
            process::exit(1);
        }
    };

    if increment == 0.0 {
        eprintln!("seq: invalid Zero increment value: '0'");
        process::exit(1);
    }

    // Determine precision from input strings
    let precision = positional.iter().map(|s| decimal_places(s)).max().unwrap_or(0);

    // Determine width for equal-width mode
    let width = if equal_width {
        equal_width_len(first, last, precision)
    } else {
        0
    };

    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());

    let mut printed_first = false;
    let mut current;

    // Use integer step counting to avoid floating-point drift
    let mut step: u64 = 0;
    loop {
        current = first + increment * step as f64;

        // Round to the appropriate precision to avoid floating-point artifacts
        if precision > 0 {
            let factor = 10f64.powi(precision as i32);
            current = (current * factor).round() / factor;
        }

        if increment > 0.0 && current > last {
            break;
        }
        if increment < 0.0 && current < last {
            break;
        }

        if printed_first {
            let _ = writer.write_all(separator.as_bytes());
        }
        printed_first = true;

        let s = format_number(current, precision, width, &format);
        let _ = writer.write_all(s.as_bytes());

        step += 1;
    }

    if printed_first {
        let _ = writer.write_all(b"\n");
    }
    let _ = writer.flush();
}

fn unescape(s: &str) -> String {
    let mut result = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => result.push('\n'),
                Some('t') => result.push('\t'),
                Some('\\') => result.push('\\'),
                Some('r') => result.push('\r'),
                Some('0') => result.push('\0'),
                Some(other) => {
                    result.push('\\');
                    result.push(other);
                }
                None => result.push('\\'),
            }
        } else {
            result.push(c);
        }
    }
    result
}
