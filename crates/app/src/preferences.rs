use std::{fs, io, path::PathBuf};

use directories::ProjectDirs;
use ui::{Language, Preferences};

fn path() -> io::Result<PathBuf> {
    let dirs = ProjectDirs::from("", "", "MadonePlayer")
        .ok_or_else(|| io::Error::other("No user configuration directory"))?;
    Ok(dirs.config_dir().join("settings.json"))
}

pub fn load() -> Preferences {
    match path()
        .and_then(fs::read)
        .and_then(|data| Ok(serde_json::from_slice(&data)?))
    {
        Ok(prefs) => return prefs,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => eprintln!("Could not load settings: {error}"),
    }
    let chinese = sys_locale::get_locale().is_some_and(|tag| {
        tag.split(['-', '_'])
            .next()
            .is_some_and(|code| code.eq_ignore_ascii_case("zh"))
    });
    Preferences {
        language: if chinese {
            Language::Chinese
        } else {
            Language::English
        },
        ..Preferences::default()
    }
}

pub fn save(prefs: Preferences) -> io::Result<()> {
    let path = path()?;
    fs::create_dir_all(path.parent().unwrap())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(&prefs)?)?;
    fs::rename(temporary, path)
}
