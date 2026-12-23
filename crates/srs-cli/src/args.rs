//! Command-line arguments.

use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, PartialEq)]
pub enum Source {
    Workspace(PathBuf),
    Preset { preset: String, inputs: Vec<PathBuf> },
}

#[derive(Debug, PartialEq)]
pub enum Command {
    Preview { source: Source },
    Rename { source: Source, yes: bool, skip_errors: bool },
    History,
    Undo { run_id: String, yes: bool },
    Help,
    Version,
}

#[derive(Debug, PartialEq)]
pub struct Args {
    pub command: Command,
    pub json: bool,
}

/// Parse the arguments after the program name. The error is a bilingual sentence.
pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Args, (String, String)> {
    let bad = |vi: String, en: String| Err((vi, en));
    let mut it = args.into_iter();
    let Some(cmd) = it.next() else { return Ok(Args { command: Command::Help, json: false }) };
    let cmd = cmd.to_string_lossy().into_owned();
    let (mut json, mut yes, mut skip_errors, mut help) = (false, false, false, false);
    let (mut workspace, mut preset, mut inputs, mut rest) = (None, None, Vec::new(), Vec::new());
    let mut taking_inputs = false;
    while let Some(a) = it.next() {
        let s = a.to_string_lossy().into_owned();
        let flag = s.starts_with("--") || s == "-h";
        if flag {
            taking_inputs = false;
        }
        match s.as_str() {
            "--json" => json = true,
            "--yes" => yes = true,
            "--skip-errors" => skip_errors = true,
            "--help" | "-h" => help = true,
            "--workspace" | "--preset" | "--input" => {
                let Some(v) = it.next().filter(|v| !v.to_string_lossy().starts_with("--")) else {
                    return bad(format!("Thiếu giá trị sau {s}"), format!("Missing value after {s}"));
                };
                match s.as_str() {
                    "--workspace" => workspace = Some(PathBuf::from(v)),
                    "--preset" => preset = Some(v.to_string_lossy().into_owned()),
                    _ => {
                        inputs.push(PathBuf::from(v));
                        taking_inputs = true;
                    }
                }
            }
            _ if flag => return bad(format!("Không có tuỳ chọn {s}"), format!("Unknown option {s}")),
            _ if taking_inputs => inputs.push(PathBuf::from(a)),
            _ => rest.push(s),
        }
    }
    if help {
        return Ok(Args { command: Command::Help, json });
    }
    let stray = |rest: &[String]| rest.first().map(|r| (format!("Không hiểu “{r}”"), format!("Unexpected “{r}”")));
    let command = match cmd.as_str() {
        "preview" | "rename" => {
            if let Some(e) = stray(&rest) {
                return Err(e);
            }
            let source = match (workspace, preset) {
                (Some(w), None) if inputs.is_empty() => Source::Workspace(w),
                (None, Some(preset)) if !inputs.is_empty() => Source::Preset { preset, inputs },
                _ => return bad("Cần --workspace FILE, hoặc --preset ID|FILE cùng --input PATH…".into(), "Give either --workspace FILE, or --preset ID|FILE with --input PATH…".into()),
            };
            if cmd == "preview" && (yes || skip_errors) {
                return bad("“preview” không đổi gì nên không nhận --yes hay --skip-errors".into(), "“preview” changes nothing, so it takes no --yes or --skip-errors".into());
            }
            if cmd == "preview" { Command::Preview { source } } else { Command::Rename { source, yes, skip_errors } }
        }
        "history" | "undo" if workspace.is_some() || preset.is_some() || !inputs.is_empty() || skip_errors || (cmd == "history" && yes) => {
            return bad(format!("“{cmd}” không nhận tuỳ chọn đó"), format!("“{cmd}” does not take that option"))
        }
        "history" => match stray(&rest) {
            Some(e) => return Err(e),
            None => Command::History,
        },
        "undo" => match rest.as_slice() {
            [id] => Command::Undo { run_id: id.clone(), yes },
            [] => return bad("Cần mã lần chạy (xem bằng “srs history”)".into(), "Give the run id (see “srs history”)".into()),
            [_, more @ ..] => return Err(stray(more).expect("not empty")),
        },
        "help" | "--help" | "-h" => Command::Help,
        "version" | "--version" | "-V" => Command::Version,
        _ => return bad(format!("Không có lệnh “{cmd}”"), format!("Unknown command “{cmd}”")),
    };
    Ok(Args { command, json })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Result<Args, (String, String)> {
        parse(s.split_whitespace().map(OsString::from))
    }

    #[test]
    fn commands() {
        assert_eq!(
            p("rename --preset sys.photo-date --input a b --yes --input c --json").unwrap(),
            Args { command: Command::Rename { source: Source::Preset { preset: "sys.photo-date".into(), inputs: vec!["a".into(), "b".into(), "c".into()] }, yes: true, skip_errors: false }, json: true }
        );
        assert_eq!(p("preview --workspace x.srsw").unwrap().command, Command::Preview { source: Source::Workspace("x.srsw".into()) });
        assert_eq!(p("undo run-1 --yes").unwrap().command, Command::Undo { run_id: "run-1".into(), yes: true });
        assert_eq!(p("history --json").unwrap(), Args { command: Command::History, json: true });
        assert_eq!(p("").unwrap().command, Command::Help);
        assert_eq!(p("rename --help").unwrap().command, Command::Help);
    }

    #[test]
    fn mistakes_are_refused_and_never_run_something_else() {
        for s in [
            "rename", "rename --yes", "rename --preset x", "rename --workspace a --input b", "rename --workspace a --preset b --input c", "rename --workspace", "rename --workspace --yes",
            "rename a --workspace b", "rename --workspace b --force", "preview --workspace a --yes", "undo", "undo a b", "undo a --skip-errors", "history x", "history --yes", "renam",
        ] {
            assert!(p(s).is_err(), "{s}");
        }
    }
}
