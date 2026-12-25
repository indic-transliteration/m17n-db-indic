use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use m17n_db_indic_check::lint_mim_file;

fn collect_mims(paths: &[String]) -> Vec<PathBuf> {
    if paths.is_empty() {
        let mut files: Vec<PathBuf> = fs::read_dir(".")
            .expect("failed to read current directory")
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("mim"))
            .collect();
        files.sort();
        files
    } else {
        paths.iter().map(PathBuf::from).collect()
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let files = collect_mims(&args);
    let mut error_count = 0usize;

    for path in &files {
        let rep = lint_mim_file(path);
        let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("?");
        for err in &rep.errors {
            eprintln!("ERROR [{name}]: {err}");
            error_count += 1;
        }
        for warn in &rep.warnings {
            eprintln!("WARN  [{name}]: {warn}");
        }
        for (sec, chars) in &rep.missing_starters {
            eprintln!("INFO  [{name}] [{sec}] missing from starter: {chars:?}");
        }
        for (sec, dups) in &rep.duplicate_keys {
            eprintln!("INFO  [{name}] [{sec}] duplicate keys: {dups:?}");
        }
    }

    #[cfg(target_os = "linux")]
    {
        if m17n_db_indic_check::runtime::is_available() {
            let repo = Path::new(".");
            let checks: &[(&str, &str, &[&str], &str)] = &[
                ("sa", "vedic-itrans", &["W"], "ॵ"),
                ("sa", "vedic-itrans", &["k", "W"], "कॏ"),
                ("sa", "vedic-itrans", &["Y"], "ꣾ"),
                ("sa", "vedic-itrans", &["k", "Y"], "कꣿ"),
                ("sa", "vedic-itrans", &["o", "o", "e"], "ॴ"),
                ("sa", "vedic-itrans", &["k", "o", "o", "e"], "कऻ"),
                ("sa", "vedic-itrans", &["g", "H", "a"], "ॻ"),
                ("sa", "vedic-itrans", &["j", "H", "a"], "ॼ"),
                ("sa", "vedic-itrans", &["B", "a"], "भ"),
                ("sa", "vedic-itrans", &["P", "a"], "फ"),
                ("sa", "vedic-itrans", &["[", "k", "a", "]"], "[क]"),
                ("hi", "itrans", &["k", "W"], "कॏ"),
                ("hi", "itrans", &["k", "Y"], "कꣿ"),
                ("hi", "itrans", &["k", "o", "o", "e"], "कऻ"),
                ("sa", "itrans", &["k", "W"], "कॏ"),
                ("sa", "itrans", &["k", "Y"], "कꣿ"),
                ("sa", "itrans", &["k", "o", "o", "e"], "कऻ"),
                ("hi", "optitransv2", &["k", "W"], "कॏ"),
                ("hi", "optitransv2", &["k", "Y"], "कꣿ"),
                ("hi", "optitransv2", &["k", "o", "o", "e"], "कऻ"),
            ];
            for &(lang, im, seq, expected) in checks {
                match m17n_db_indic_check::runtime::eval_sequences(repo, lang, im, &[seq]) {
                    Ok(got) => {
                        if got[0] != expected {
                            eprintln!(
                                "ERROR [{lang}-{im}] {:?}: got {:?}, expected {:?}",
                                seq, got[0], expected
                            );
                            error_count += 1;
                        }
                    }
                    Err(e) => {
                        eprintln!("ERROR [{lang}-{im}] runtime: {e}");
                        error_count += 1;
                    }
                }
            }
        } else {
            eprintln!("INFO: libm17n runtime not available; skipped live keystroke checks.");
        }
    }

    if error_count > 0 {
        eprintln!("mim-check failed with {error_count} error(s).");
        process::exit(1);
    }
    println!("mim-check OK ({} file(s) checked).", files.len());
}
