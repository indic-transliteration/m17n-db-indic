//! S-expression linter and `libm17n` runtime test harness for `m17n-db-indic` `.mim` files.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sexp {
    Str(String),
    Sym(String),
    List(Vec<Sexp>),
}

/// Parse all top-level S-expressions in a `.mim` file.
pub fn parse_sexps(input: &str) -> Result<Vec<Sexp>, String> {
    #[derive(Debug)]
    enum Tok {
        LParen,
        RParen,
        Str(String),
        Sym(String),
    }

    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let n = chars.len();
    let mut i = 0;

    while i < n {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c == ';' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '(' {
            tokens.push(Tok::LParen);
            i += 1;
        } else if c == ')' {
            tokens.push(Tok::RParen);
            i += 1;
        } else if c == '"' {
            i += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < n {
                if chars[i] == '\\' {
                    if i + 1 < n {
                        let esc = chars[i + 1];
                        match esc {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            _ => s.push(esc),
                        }
                        i += 2;
                    } else {
                        return Err("Unterminated escape in string literal".to_string());
                    }
                } else if chars[i] == '"' {
                    closed = true;
                    i += 1;
                    break;
                } else {
                    s.push(chars[i]);
                    i += 1;
                }
            }
            if !closed {
                return Err("Unterminated string literal".to_string());
            }
            tokens.push(Tok::Str(s));
        } else {
            let start = i;
            while i < n && !chars[i].is_whitespace() && chars[i] != '(' && chars[i] != ')' && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < n {
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let sym: String = chars[start..i].iter().collect();
            tokens.push(Tok::Sym(sym));
        }
    }

    fn read_from(tokens: &[Tok], idx: &mut usize) -> Result<Sexp, String> {
        if *idx >= tokens.len() {
            return Err("Unexpected end of tokens".to_string());
        }
        match &tokens[*idx] {
            Tok::LParen => {
                *idx += 1;
                let mut items = Vec::new();
                while *idx < tokens.len() {
                    if matches!(tokens[*idx], Tok::RParen) {
                        *idx += 1;
                        return Ok(Sexp::List(items));
                    }
                    items.push(read_from(tokens, idx)?);
                }
                Err("Unclosed '(' in S-expression".to_string())
            }
            Tok::RParen => Err("Unexpected ')' in S-expression".to_string()),
            Tok::Str(s) => {
                *idx += 1;
                Ok(Sexp::Str(s.clone()))
            }
            Tok::Sym(s) => {
                *idx += 1;
                Ok(Sexp::Sym(s.clone()))
            }
        }
    }

    let mut out = Vec::new();
    let mut idx = 0;
    while idx < tokens.len() {
        out.push(read_from(&tokens, &mut idx)?);
    }
    Ok(out)
}

#[derive(Debug, Default, Clone)]
pub struct MimLintReport {
    pub file: PathBuf,
    pub language: Option<String>,
    pub name: Option<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub missing_starters: BTreeMap<String, Vec<char>>,
    pub duplicate_keys: BTreeMap<String, Vec<String>>,
    pub long_description_lines: Vec<(usize, usize)>,
}

/// Extract `(map ...)` sections from a `.mim` file keyed by section name.
pub fn extract_maps(path: &Path) -> Result<BTreeMap<String, Vec<Sexp>>, String> {
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let forms = parse_sexps(&content)?;
    let mut maps = BTreeMap::new();
    for form in forms {
        let Sexp::List(items) = form else { continue };
        if !matches!(items.first(), Some(Sexp::Sym(s)) if s == "map") {
            continue;
        }
        for sec in items.into_iter().skip(1) {
            let Sexp::List(mut sec_items) = sec else {
                continue;
            };
            if sec_items.is_empty() {
                continue;
            }
            if let Sexp::Sym(sec_name) = sec_items.remove(0) {
                maps.insert(sec_name, sec_items);
            }
        }
    }
    Ok(maps)
}

fn is_valid_char_literal(sym: &str) -> bool {
    sym.starts_with('?') || sym.starts_with("0x") || sym.starts_with("0X")
}

/// Lint a single `.mim` file statically.
pub fn lint_mim_file(path: &Path) -> MimLintReport {
    let mut report = MimLintReport {
        file: path.to_path_buf(),
        ..Default::default()
    };

    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            report.errors.push(format!("Failed to read file: {e}"));
            return report;
        }
    };

    let forms = match parse_sexps(&content) {
        Ok(f) => f,
        Err(e) => {
            report.errors.push(format!("S-expression parse error: {e}"));
            return report;
        }
    };

    let mut maps: BTreeMap<String, Vec<&Vec<Sexp>>> = BTreeMap::new();

    for form in &forms {
        let Sexp::List(items) = form else { continue };
        let Some(Sexp::Sym(head)) = items.first() else {
            continue;
        };
        match head.as_str() {
            "input-method" => {
                if let Some(Sexp::Sym(lang)) = items.get(1) {
                    report.language = Some(lang.clone());
                }
                if let Some(Sexp::Sym(name) | Sexp::Str(name)) = items.get(2) {
                    if name != "nil" {
                        report.name = Some(name.clone());
                    } else if let Some(Sexp::Sym(n2)) = items.get(3) {
                        report.name = Some(n2.clone());
                    }
                }
            }
            "description" => {
                if let Some(Sexp::Str(desc)) = items.get(1) {
                    for (idx, line) in desc.lines().enumerate() {
                        let cols = line.chars().count();
                        if cols > 76 {
                            report.long_description_lines.push((idx + 1, cols));
                            report.warnings.push(format!(
                                "description line {} has {} columns (> 76 Doxygen limit)",
                                idx + 1,
                                cols
                            ));
                        }
                    }
                }
            }
            "map" => {
                for sec in &items[1..] {
                    let Sexp::List(sec_items) = sec else {
                        continue;
                    };
                    let Some(Sexp::Sym(sec_name)) = sec_items.first() else {
                        continue;
                    };
                    let entries = maps.entry(sec_name.clone()).or_default();
                    for rule in &sec_items[1..] {
                        let Sexp::List(rule_items) = rule else {
                            continue;
                        };
                        entries.push(rule_items);
                        if rule_items.len() >= 2 {
                            if let Some(Sexp::Sym(val)) = rule_items.last() {
                                if !is_valid_char_literal(val) {
                                    report.errors.push(format!(
                                        "map [{sec_name}] has unquoted symbol {val:?} (missing quotes?)"
                                    ));
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let starters: Option<BTreeSet<char>> = maps.get("starter").map(|entries| {
        entries
            .iter()
            .filter_map(|rule| match rule.first() {
                Some(Sexp::Str(s)) => s.chars().next(),
                _ => None,
            })
            .collect()
    });

    for sec_name in ["consonant", "independent", "dependent", "danda", "udattta", "trans"] {
        let Some(entries) = maps.get(sec_name) else {
            continue;
        };
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut missing_first = BTreeSet::new();

        for rule in entries {
            let Some(Sexp::Str(key)) = rule.first() else {
                continue;
            };
            *counts.entry(key.clone()).or_insert(0) += 1;

            if matches!(sec_name, "consonant" | "independent" | "danda") {
                if let Some(ref st) = starters {
                    if let Some(first_ch) = key.chars().next() {
                        if !st.contains(&first_ch) {
                            missing_first.insert(first_ch);
                        }
                    }
                }
            }
        }

        let dups: Vec<String> = counts
            .into_iter()
            .filter_map(|(k, c)| if c > 1 { Some(k) } else { None })
            .collect();
        if !dups.is_empty() {
            report.duplicate_keys.insert(sec_name.to_string(), dups);
        }
        if !missing_first.is_empty() {
            report
                .missing_starters
                .insert(sec_name.to_string(), missing_first.into_iter().collect());
        }
    }

    report
}

/// Runtime evaluator backed by system `libm17n.so.0` (via `dlopen` on Linux).
#[cfg(target_os = "linux")]
pub mod runtime {
    use std::collections::HashMap;
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::sync::{Mutex, OnceLock};

    const RTLD_NOW: c_int = 0x2;
    const RTLD_GLOBAL: c_int = 0x100;

    extern "C" {
        fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    type FnInit = unsafe extern "C" fn();
    type FnSymbol = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type FnOpenIm = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
    type FnCloseIm = unsafe extern "C" fn(*mut c_void);
    type FnCreateIc = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type FnDestroyIc = unsafe extern "C" fn(*mut c_void);
    type FnFilter = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int;
    type FnLookup =
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> c_int;
    type FnResetIc = unsafe extern "C" fn(*mut c_void);
    type FnMtext = unsafe extern "C" fn() -> *mut c_void;
    type FnMtextLen = unsafe extern "C" fn(*mut c_void) -> c_int;
    type FnMtextRefChar = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type FnUnref = unsafe extern "C" fn(*mut c_void) -> c_int;

    struct M17nApi {
        msymbol: FnSymbol,
        minput_open_im: FnOpenIm,
        #[allow(dead_code)]
        minput_close_im: FnCloseIm,
        minput_create_ic: FnCreateIc,
        minput_destroy_ic: FnDestroyIc,
        minput_filter: FnFilter,
        minput_lookup: FnLookup,
        minput_reset_ic: FnResetIc,
        mtext: FnMtext,
        mtext_len: FnMtextLen,
        mtext_ref_char: FnMtextRefChar,
        m17n_object_unref: FnUnref,
    }

    unsafe impl Send for M17nApi {}
    unsafe impl Sync for M17nApi {}

    static M17N_INIT: OnceLock<Result<M17nApi, String>> = OnceLock::new();
    static M17N_LOCK: Mutex<()> = Mutex::new(());
    static OPEN_IMS: OnceLock<Mutex<HashMap<(String, String), usize>>> = OnceLock::new();

    unsafe fn sym<T>(handle: *mut c_void, name: &str) -> Result<T, String> {
        let cname = CString::new(name).map_err(|e| e.to_string())?;
        let ptr = dlsym(handle, cname.as_ptr());
        if ptr.is_null() {
            return Err(format!("dlsym failed for {name}"));
        }
        Ok(std::mem::transmute_copy(&ptr))
    }

    fn prepare_overlay(repo_dir: &Path) -> Result<std::path::PathBuf, String> {
        let sys_dir = Path::new("/usr/share/m17n");
        if !sys_dir.is_dir() {
            return Err("/usr/share/m17n directory not found".to_string());
        }
        let overlay = std::env::temp_dir().join("m17n_db_indic_rust_overlay");
        if overlay.exists() {
            fs::remove_dir_all(&overlay).map_err(|e| e.to_string())?;
        }
        fs::create_dir_all(&overlay).map_err(|e| e.to_string())?;

        let mut repo_mims = std::collections::HashSet::new();
        for entry in fs::read_dir(repo_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("mim") {
                if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                    repo_mims.insert(name.to_string());
                    fs::copy(&path, overlay.join(name)).map_err(|e| e.to_string())?;
                }
            }
        }
        for entry in fs::read_dir(sys_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                if !repo_mims.contains(name) {
                    symlink(&path, overlay.join(name)).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(overlay)
    }

    fn get_api(repo_dir: &Path) -> Result<&'static M17nApi, String> {
        let res = M17N_INIT.get_or_init(|| unsafe {
            let overlay = prepare_overlay(repo_dir)?;
            std::env::set_var("M17NDIR", &overlay);

            let core_name = CString::new("libm17n-core.so.0").unwrap();
            let core = dlopen(core_name.as_ptr(), RTLD_NOW | RTLD_GLOBAL);
            if core.is_null() {
                return Err("libm17n-core.so.0 not available".to_string());
            }
            let lib_name = CString::new("libm17n.so.0").unwrap();
            let lib = dlopen(lib_name.as_ptr(), RTLD_NOW | RTLD_GLOBAL);
            if lib.is_null() {
                return Err("libm17n.so.0 not available".to_string());
            }

            let m17n_init: FnInit = sym(lib, "m17n_init")?;
            m17n_init();

            Ok(M17nApi {
                msymbol: sym(core, "msymbol")?,
                minput_open_im: sym(lib, "minput_open_im")?,
                minput_close_im: sym(lib, "minput_close_im")?,
                minput_create_ic: sym(lib, "minput_create_ic")?,
                minput_destroy_ic: sym(lib, "minput_destroy_ic")?,
                minput_filter: sym(lib, "minput_filter")?,
                minput_lookup: sym(lib, "minput_lookup")?,
                minput_reset_ic: sym(lib, "minput_reset_ic")?,
                mtext: sym(core, "mtext")?,
                mtext_len: sym(core, "mtext_len")?,
                mtext_ref_char: sym(core, "mtext_ref_char")?,
                m17n_object_unref: sym(core, "m17n_object_unref")?,
            })
        });
        res.as_ref().map_err(Clone::clone)
    }

    pub fn is_available() -> bool {
        unsafe {
            let core_name = CString::new("libm17n-core.so.0").unwrap();
            let lib_name = CString::new("libm17n.so.0").unwrap();
            !dlopen(core_name.as_ptr(), RTLD_NOW | RTLD_GLOBAL).is_null()
                && !dlopen(lib_name.as_ptr(), RTLD_NOW | RTLD_GLOBAL).is_null()
                && Path::new("/usr/share/m17n").is_dir()
        }
    }

    /// Evaluate a single keystroke sequence without sending a trailing flush key,
    /// returning `(committed_text, final_filter_ret)` for each key.
    pub fn eval_key_events(
        repo_dir: &Path,
        lang: &str,
        name: &str,
        keys: &[&str],
    ) -> Result<Vec<(String, i32)>, String> {
        let _guard = M17N_LOCK.lock().map_err(|e| e.to_string())?;
        let api = get_api(repo_dir)?;
        let c_lang = CString::new(lang).map_err(|e| e.to_string())?;
        let c_name = CString::new(name).map_err(|e| e.to_string())?;

        unsafe {
            let cache = OPEN_IMS.get_or_init(|| Mutex::new(HashMap::new()));
            let mut map = cache.lock().map_err(|e| e.to_string())?;
            let key = (lang.to_string(), name.to_string());
            let im = if let Some(&ptr) = map.get(&key) {
                ptr as *mut c_void
            } else {
                let opened = (api.minput_open_im)(
                    (api.msymbol)(c_lang.as_ptr()),
                    (api.msymbol)(c_name.as_ptr()),
                    std::ptr::null_mut(),
                );
                if opened.is_null() {
                    return Err(format!("minput_open_im failed for {lang}-{name}"));
                }
                map.insert(key, opened as usize);
                opened
            };
            drop(map);

            let ic = (api.minput_create_ic)(im, std::ptr::null_mut());
            if ic.is_null() {
                return Err(format!("minput_create_ic failed for {lang}-{name}"));
            }

            (api.minput_reset_ic)(ic);
            let mut events = Vec::with_capacity(keys.len());
            for &k in keys {
                let c_key = CString::new(k).map_err(|e| e.to_string())?;
                let sym = (api.msymbol)(c_key.as_ptr());
                let f = (api.minput_filter)(ic, sym, std::ptr::null_mut());
                let mut out = String::new();
                if f == 0 {
                    let mt = (api.mtext)();
                    let lret = (api.minput_lookup)(ic, sym, std::ptr::null_mut(), mt);
                    let len = (api.mtext_len)(mt);
                    for idx in 0..len {
                        let ch = (api.mtext_ref_char)(mt, idx) as u32;
                        if let Some(c) = char::from_u32(ch) {
                            out.push(c);
                        }
                    }
                    (api.m17n_object_unref)(mt);
                    if lret != 0 && k.chars().count() == 1 {
                        out.push_str(k);
                    }
                }
                events.push((out, f));
            }
            (api.minput_destroy_ic)(ic);
            Ok(events)
        }
    }

    /// Evaluate a list of keystroke sequences against `(input-method <lang> <name>)`.
    pub fn eval_sequences(
        repo_dir: &Path,
        lang: &str,
        name: &str,
        sequences: &[&[&str]],
    ) -> Result<Vec<String>, String> {
        let _guard = M17N_LOCK.lock().map_err(|e| e.to_string())?;
        let api = get_api(repo_dir)?;

        let c_lang = CString::new(lang).map_err(|e| e.to_string())?;
        let c_name = CString::new(name).map_err(|e| e.to_string())?;

        unsafe {
            let cache = OPEN_IMS.get_or_init(|| Mutex::new(HashMap::new()));
            let mut map = cache.lock().map_err(|e| e.to_string())?;
            let key = (lang.to_string(), name.to_string());
            let im = if let Some(&ptr) = map.get(&key) {
                ptr as *mut c_void
            } else {
                let opened = (api.minput_open_im)(
                    (api.msymbol)(c_lang.as_ptr()),
                    (api.msymbol)(c_name.as_ptr()),
                    std::ptr::null_mut(),
                );
                if opened.is_null() {
                    return Err(format!("minput_open_im failed for {lang}-{name}"));
                }
                map.insert(key, opened as usize);
                opened
            };
            drop(map);

            let ic = (api.minput_create_ic)(im, std::ptr::null_mut());
            if ic.is_null() {
                return Err(format!("minput_create_ic failed for {lang}-{name}"));
            }

            let mut results = Vec::with_capacity(sequences.len());
            let flush_sym = (api.msymbol)(CString::new("S-C-Return").unwrap().as_ptr());

            for seq in sequences {
                (api.minput_reset_ic)(ic);
                let mut out = String::new();
                for &key in *seq {
                    let c_key = CString::new(key).map_err(|e| e.to_string())?;
                    let sym = (api.msymbol)(c_key.as_ptr());
                    if (api.minput_filter)(ic, sym, std::ptr::null_mut()) == 0 {
                        let mt = (api.mtext)();
                        let lret = (api.minput_lookup)(ic, sym, std::ptr::null_mut(), mt);
                        let len = (api.mtext_len)(mt);
                        for idx in 0..len {
                            let ch = (api.mtext_ref_char)(mt, idx) as u32;
                            if let Some(c) = char::from_u32(ch) {
                                out.push(c);
                            }
                        }
                        (api.m17n_object_unref)(mt);
                        if lret != 0 && key.chars().count() == 1 {
                            out.push_str(key);
                        }
                    }
                }
                if (api.minput_filter)(ic, flush_sym, std::ptr::null_mut()) == 0 {
                    let mt = (api.mtext)();
                    (api.minput_lookup)(ic, flush_sym, std::ptr::null_mut(), mt);
                    let len = (api.mtext_len)(mt);
                    for idx in 0..len {
                        let ch = (api.mtext_ref_char)(mt, idx) as u32;
                        if let Some(c) = char::from_u32(ch) {
                            out.push(c);
                        }
                    }
                    (api.m17n_object_unref)(mt);
                }
                results.push(out);
            }

            (api.minput_destroy_ic)(ic);
            Ok(results)
        }
    }
}
