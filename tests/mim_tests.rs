use std::fs;
use std::path::{Path, PathBuf};

use m17n_db_indic_check::{extract_maps, lint_mim_file};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn all_mims_parse_with_no_unquoted_map_symbols() {
    let mut files: Vec<PathBuf> = fs::read_dir(repo_root())
        .unwrap()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("mim"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "expected .mim files in repo root");

    for path in files {
        let rep = lint_mim_file(&path);
        assert!(
            rep.errors.is_empty(),
            "{}: static lint errors: {:?}",
            path.display(),
            rep.errors
        );
    }
}

#[test]
fn sa_vedic_and_hi_itrans_clean_of_starters_dups_and_long_desc() {
    for fname in ["sa-vedic-itrans.mim", "hi-itrans.mim"] {
        let path = repo_root().join(fname);
        let rep = lint_mim_file(&path);
        assert!(
            rep.missing_starters.is_empty(),
            "{fname} has missing starters: {:?}",
            rep.missing_starters
        );
        assert!(
            rep.duplicate_keys.is_empty(),
            "{fname} has duplicate keys: {:?}",
            rep.duplicate_keys
        );
        assert!(
            rep.long_description_lines.is_empty(),
            "{fname} has description lines > 76 cols: {:?}",
            rep.long_description_lines
        );
    }
}

#[test]
fn hi_itrans_and_sa_vedic_itrans_shared_maps_in_sync() {
    let hi_maps = extract_maps(&repo_root().join("hi-itrans.mim")).unwrap();
    let sa_maps = extract_maps(&repo_root().join("sa-vedic-itrans.mim")).unwrap();
    for sec in [
        "starter",
        "consonant",
        "digit",
        "dot",
        "eo-dot-c",
        "danda",
        "commit-key",
        "backspace",
    ] {
        assert_eq!(
            hi_maps.get(sec),
            sa_maps.get(sec),
            "shared map [{sec}] drifted between hi-itrans.mim and sa-vedic-itrans.mim"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn libm17n_runtime_smoke_tests() {
    use m17n_db_indic_check::runtime::{eval_sequences, is_available};
    if !is_available() {
        eprintln!("Skipping libm17n runtime test: libm17n.so.0 or /usr/share/m17n not installed");
        return;
    }
    let repo: &Path = &repo_root();

    let sa_vedic_cases: &[(&[&str], &str)] = &[
        (&["B", "a"], "भ"),
        (&["P", "a"], "फ"),
        (&["g", "H", "a"], "ॻ"),
        (&["j", "H", "a"], "ॼ"),
        (&["D", "H", "a"], "ॾ"),
        (&["b", "H", "a"], "ॿ"),
        (&["W"], "ॵ"),
        (&["k", "W"], "कॏ"),
        (&[".", "W"], "ॏ"),
        (&["Y"], "ꣾ"),
        (&["k", "Y"], "कꣿ"),
        (&[".", "Y"], "ꣿ"),
        (&["y", "h", "a"], "य़"),
        (&[".", "y", "a"], "य़"),
        (&["o", "o", "e"], "ॴ"),
        (&["k", "o", "o", "e"], "कऻ"),
        (&[".", "o", "o", "e"], "ऻ"),
        (&["k", "a", ".", "N"], "कँ"),
        (&["k", "a", ".", "n"], "कं"),
        (&["k", "a", "M"], "कं"),
        (&["[", "k", "a", "]"], "[क]"),
        (&["[", "k", "a", ".", "]"], "[क।]"),
        (&["k", "a", "]"], "क]"),
        (&["k", "a", ".", "Return"], "क।"),
        (&["k", "a", ".", "\""], "क।\""),
        (&["q", "a"], "क़"),
        (&["z", "a"], "ज़"),
    ];
    let seqs: Vec<&[&str]> = sa_vedic_cases.iter().map(|c| c.0).collect();
    let got = eval_sequences(repo, "sa", "vedic-itrans", &seqs).unwrap();
    for ((seq, expected), actual) in sa_vedic_cases.iter().zip(got.iter()) {
        assert_eq!(actual, expected, "sa-vedic-itrans {seq:?}");
    }

    let hi_itrans_cases: &[(&[&str], &str)] = &[
        (&["k", "a"], "क"),
        (&["W"], "ॵ"),
        (&["k", "W"], "कॏ"),
        (&[".", "W"], "ॏ"),
        (&["Y"], "ꣾ"),
        (&["k", "Y"], "कꣿ"),
        (&[".", "Y"], "ꣿ"),
        (&["y", "h", "a"], "य़"),
        (&["o", "o", "e"], "ॴ"),
        (&["k", "o", "o", "e"], "कऻ"),
        (&[".", "o", "o", "e"], "ऻ"),
        (&["o", "o"], "ऒ"),
        (&["k", "o", "o"], "कॊ"),
        (&["B", "a"], "भ"),
        (&["P", "a"], "फ"),
        (&["g", "H", "a"], "ॻ"),
        (&["j", "H", "a"], "ॼ"),
        (&["[", "k", "a", "]"], "[क]"),
    ];
    let seqs: Vec<&[&str]> = hi_itrans_cases.iter().map(|c| c.0).collect();
    let got = eval_sequences(repo, "hi", "itrans", &seqs).unwrap();
    for ((seq, expected), actual) in hi_itrans_cases.iter().zip(got.iter()) {
        assert_eq!(actual, expected, "hi-itrans {seq:?}");
    }

    // Also verifies sa-itrans still works when opened and typed *after* hi-itrans.
    let sa_itrans_cases: &[(&[&str], &str)] = &[
        (&["k", "a"], "क"),
        (&["W"], "ॵ"),
        (&["k", "W"], "कॏ"),
        (&["Y"], "ꣾ"),
        (&["k", "Y"], "कꣿ"),
        (&["o", "o", "e"], "ॴ"),
        (&["k", "o", "o", "e"], "कऻ"),
        (&["B", "a"], "भ"),
        (&["P", "a"], "फ"),
        (&["g", "H", "a"], "ॻ"),
        (&["j", "H", "a"], "ॼ"),
    ];
    let seqs: Vec<&[&str]> = sa_itrans_cases.iter().map(|c| c.0).collect();
    let got = eval_sequences(repo, "sa", "itrans", &seqs).unwrap();
    for ((seq, expected), actual) in sa_itrans_cases.iter().zip(got.iter()) {
        assert_eq!(actual, expected, "sa-itrans {seq:?}");
    }

    let hi_opti_cases: &[(&[&str], &str)] = &[
        (&["W"], "ॵ"),
        (&["k", "W"], "कॏ"),
        (&["Y"], "ꣾ"),
        (&["k", "Y"], "कꣿ"),
        (&["o", "o", "e"], "ॴ"),
        (&["k", "o", "o", "e"], "कऻ"),
        (&["y", "h", "a"], "य़"),
        (&["[", "k", "a", "]"], "[क]"),
    ];
    let seqs: Vec<&[&str]> = hi_opti_cases.iter().map(|c| c.0).collect();
    let got = eval_sequences(repo, "hi", "optitransv2", &seqs).unwrap();
    for ((seq, expected), actual) in hi_opti_cases.iter().zip(got.iter()) {
        assert_eq!(actual, expected, "hi-optitransv2 {seq:?}");
    }

    for (lang, im, exp_k, exp_g, exp_j) in [
        ("hi", "brahmi-itrans", "𑀓", "𑀕", "𑀚"),
        ("sa", "brahmi-itrans", "𑀓", "𑀕", "𑀚"),
        ("ks", "sharada-itrans", "𑆑", "𑆓", "𑆘"),
        ("sa", "sharada-itrans", "𑆑", "𑆓", "𑆘"),
        ("mr", "modi-itrans", "𑘎", "𑘐", "𑘕"),
        ("sa", "grantha-itrans", "𑌕", "𑌗", "𑌜"),
    ] {
        let got = eval_sequences(
            repo,
            lang,
            im,
            &[&["k", "a"], &["g", "H", "a"], &["j", "H", "a"]],
        )
        .unwrap();
        assert_eq!(got[0], exp_k, "{lang}-{im} ka");
        assert_eq!(got[1], exp_g, "{lang}-{im} gHa");
        assert_eq!(got[2], exp_j, "{lang}-{im} jHa");
    }

    // Regression: typing M must commit 'ं' immediately (filter == 0) without lingering in preedit.
    let seq = [
        "k", "i", "m", "a", "r", "t", "h", "a", " ", "j", "A", "t", "a", "H",
        "Left", "Left", "Left", "Left", "Left", "M",
    ];
    let events = m17n_db_indic_check::runtime::eval_key_events(repo, "sa", "vedic-itrans", &seq).unwrap();
    assert_eq!(events.last().unwrap(), &("ं".to_string(), 0));
}
