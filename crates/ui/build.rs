use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

fn load(locale: &str) -> BTreeMap<String, String> {
    let path = format!("../../assets/language/{locale}.lang");
    println!("cargo:rerun-if-changed={path}");
    let contents = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut entries = BTreeMap::new();
    for (i, line) in contents.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let number = i + 1;
        let (key, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("{path}:{number}: expected Key=value"));
        let (key, value) = (key.trim(), value.trim());
        assert!(
            key.starts_with(|c: char| c.is_ascii_uppercase())
                && key.chars().all(|c| c.is_ascii_alphanumeric())
                && !value.is_empty(),
            "{path}:{number}: expected a PascalCase key and a nonempty value"
        );
        assert!(
            entries.insert(key.to_owned(), value.to_owned()).is_none(),
            "{path}:{number}: duplicate key {key}"
        );
    }
    entries
}

fn main() {
    let en = load("en");
    let zh = load("zh-CN");
    for (source, other, locale) in [(&en, &zh, "zh-CN"), (&zh, &en, "en")] {
        for key in source.keys() {
            assert!(other.contains_key(key), "{locale}.lang: missing key {key}");
        }
    }

    let mut code = String::from("#[derive(Clone, Copy)] pub(crate) enum Label {\n");
    for key in en.keys() {
        writeln!(code, "{key},").unwrap();
    }
    code.push_str("}\nconst LABELS: &[(&str, &str)] = &[\n");
    for (key, value) in en {
        writeln!(code, "({value:?}, {:?}),", zh[&key]).unwrap();
    }
    code.push_str("];\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("labels.rs"), code).unwrap();
}
