use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const FILE_NAME: &str = "settings.json";

/// What the app remembers between launches. The frontend decides which themes exist.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    theme: Option<String>,
}

/// The saved settings, or the defaults when there are none or they cannot be read.
fn load(directory: &Path) -> Settings {
    let path = directory.join(FILE_NAME);
    let contents = match fs::read(&path) {
        Ok(contents) => contents,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                eprintln!("Could not read {}: {error}", path.display());
            }
            return Settings::default();
        }
    };
    serde_json::from_slice(&contents).unwrap_or_else(|error| {
        eprintln!("Ignoring invalid settings in {}: {error}", path.display());
        Settings::default()
    })
}

fn save(directory: &Path, settings: &Settings) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    // Renaming a finished file means a crash cannot leave half-written settings behind.
    let temporary = directory.join(format!("{FILE_NAME}.tmp"));
    fs::write(&temporary, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(temporary, directory.join(FILE_NAME))
}

fn config_directory(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path_resolver()
        .app_config_dir()
        .ok_or_else(|| "Could not find the app config folder".to_string())
}

// These commands are not async, so Tauri runs them one at a time and saves stay in order.

#[tauri::command]
pub(crate) fn load_settings(app: tauri::AppHandle) -> Result<Settings, String> {
    Ok(load(&config_directory(&app)?))
}

#[tauri::command]
pub(crate) fn save_settings(app: tauri::AppHandle, settings: Settings) -> Result<(), String> {
    save(&config_directory(&app)?, &settings)
        .map_err(|error| format!("Could not save settings: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that does not exist yet, removed again when the test ends.
    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("levelwise-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Self(path)
        }

        fn containing(name: &str, contents: &str) -> Self {
            let directory = Self::new(name);
            fs::create_dir_all(&directory.0).unwrap();
            fs::write(directory.0.join(FILE_NAME), contents).unwrap();
            directory
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn theme(name: &str) -> Settings {
        Settings {
            theme: Some(name.to_string()),
        }
    }

    #[test]
    fn saved_settings_are_loaded_again() {
        let directory = TestDirectory::new("round-trip");
        for name in ["calm", "studio"] {
            save(&directory.0, &theme(name)).unwrap();
            assert_eq!(load(&directory.0), theme(name));
        }
    }

    #[test]
    fn missing_settings_load_as_defaults() {
        let directory = TestDirectory::new("missing");
        assert_eq!(load(&directory.0), Settings::default());
    }

    #[test]
    fn corrupt_settings_load_as_defaults_and_can_be_replaced() {
        for (index, contents) in ["", "{\"theme\": \"ca", "[]]", "{\"theme\": 5}"]
            .iter()
            .enumerate()
        {
            let directory = TestDirectory::containing(&format!("corrupt-{index}"), contents);
            assert_eq!(load(&directory.0), Settings::default());
            save(&directory.0, &theme("calm")).unwrap();
            assert_eq!(load(&directory.0), theme("calm"));
        }
    }

    #[test]
    fn settings_from_other_versions_still_load() {
        let older = TestDirectory::containing("older", "{}");
        assert_eq!(load(&older.0), Settings::default());
        let newer = TestDirectory::containing("newer", r#"{"theme": "calm", "volume": 3}"#);
        assert_eq!(load(&newer.0), theme("calm"));
    }
}
