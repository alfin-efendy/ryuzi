use super::*;
use crate::adapters::output::profile::tests::Scratch;

fn places(dir: &Scratch) -> Places {
    Places {
        home: dir.0.clone(),
        app_data: Some(dir.0.join("roaming")),
        config_home: Some(dir.0.join("xdg")),
    }
}

fn seed(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn backups(path: &Path) -> Vec<String> {
    fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "bak"))
        .map(|p| fs::read_to_string(p).unwrap())
        .collect()
}

#[test]
fn invalid_keybindings_are_never_replaced_by_a_new_array() {
    let dir = Scratch::new("bad-bindings");
    let folder = editor_folder(Editor::VsCode, &dir.0);
    let path = folder.join("keybindings.json");
    for original in [r#"[{"key":"ctrl+k"},"#, "{}", "[] /* unfinished"] {
        seed(&path, original);
        let result = editor_setup(Editor::VsCode, &dir.0);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(
            result.unwrap_err(),
            "Error: Couldn't install the VSCode terminal Shift+Enter key binding"
        );
        assert!(!folder.join("settings.json").exists());
    }
}

#[test]
fn unreadable_settings_are_left_alone() {
    let dir = Scratch::new("bad-settings");
    let path = dir.0.join("settings.json");
    for original in ["[]", "{", "{} /* unfinished"] {
        seed(&path, original);
        let message = setting("Cursor", &path, SCROLLING, Value::from(3));
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert!(
            message.starts_with("Cursor settings.json isn't a JSON object; not modifying it.\n")
        );
        assert!(backups(&path).is_empty());
    }
}

#[test]
fn existing_gpu_setting_is_replaced_in_place_after_backup() {
    let dir = Scratch::new("gpu-setting");
    let path = dir.0.join("settings.json");
    let original = format!("{{\r\n  \"{GPU}\": \"auto\", // graphics\r\n  \"x\": 2\r\n}}\r\n");
    seed(&path, &original);
    let message = setting("Cursor", &path, GPU, Value::from("off"));
    assert!(message.starts_with("Turned off Cursor GPU acceleration"));
    assert_eq!(backups(&path), [original.as_str()]);
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        original.replace("auto", "off")
    );
}

#[test]
fn a_failed_settings_backup_prevents_the_write() {
    let dir = Scratch::new("failed-backup");
    // The file fits the component limit, but appending the backup suffix exceeds it.
    let path = dir.0.join("a".repeat(250));
    seed(&path, "{}");
    let message = setting("VSCode", &path, SCROLLING, Value::from(3));
    assert_eq!(message, format!("Couldn't back up VSCode settings.json; not modifying it.\nFor smoother scrolling, set \"{SCROLLING}\": 3 in VSCode settings.\n"));
    assert_eq!(fs::read_to_string(path).unwrap(), "{}");
}

#[test]
fn devin_uses_its_own_existing_folder_and_preserves_other_args() {
    let dir = Scratch::new("devin");
    let folder = dir.0.join("AppData/Roaming/Devin/User");
    let path = folder.join("keybindings.json");
    let original = r#"[{"key":"shift+enter","command":"workbench.action.terminal.sendSequence","args":{"text":"other"},"when":"terminalFocus"}]"#;
    seed(&path, original);
    let message = editor_setup(Editor::Devin, &dir.0).unwrap();
    assert!(message.starts_with("Devin Desktop already has a Shift+Enter terminal binding with different args; leaving it as-is.\n"));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    assert!(folder.join("settings.json").exists());
    assert!(!dir.0.join("AppData/Roaming/Windsurf").exists());
}

#[test]
fn alacritty_prefers_xdg_then_appdata_and_backs_up_before_appending() {
    let dir = Scratch::new("alacritty-config");
    let places = places(&dir);
    let config = |root: &str| dir.0.join(root).join("alacritty").join("alacritty.toml");
    let xdg = config("xdg");
    let roaming = config("roaming");
    for path in [&roaming, &xdg] {
        seed(path, "# user");
        let message = alacritty(&places).unwrap();
        assert!(message.ends_with(&format!("See {}\n", path.display())));
        assert_eq!(backups(path), ["# user"]);
        assert!(fs::read_to_string(path)
            .unwrap()
            .starts_with("# user\n\n[[keyboard.bindings]]\n"));
    }
    assert!(!dir.0.join(".config").exists());
}

#[test]
fn a_folder_in_place_of_the_first_alacritty_candidate_stops_the_setup() {
    let dir = Scratch::new("alacritty-folder");
    let places = places(&dir);
    fs::create_dir_all(dir.0.join("xdg/alacritty/alacritty.toml")).unwrap();
    let roaming = dir.0.join("roaming/alacritty/alacritty.toml");
    seed(&roaming, "[window]\nopacity = 0.9\n");
    assert_eq!(
        alacritty(&places).unwrap_err(),
        "Error: EISDIR: illegal operation on a directory, read"
    );
    assert_eq!(
        fs::read_to_string(&roaming).unwrap(),
        "[window]\nopacity = 0.9\n"
    );
    assert!(backups(&roaming).is_empty());
    assert!(dir.0.join("xdg/alacritty/alacritty.toml").is_dir());
}

#[test]
fn read_errors_the_reference_skips_go_on_to_the_next_candidate() {
    use io::ErrorKind::*;
    // ENOENT, EACCES and EPERM, ENOTDIR, ENAMETOOLONG and an invalid name, EROFS.
    for kind in [
        NotFound,
        PermissionDenied,
        NotADirectory,
        InvalidFilename,
        ReadOnlyFilesystem,
    ] {
        assert!(skips_candidate(&kind.into()), "{kind:?}");
    }
    for kind in [
        IsADirectory,
        ResourceBusy,
        InvalidData,
        InvalidInput,
        Interrupted,
        OutOfMemory,
        Other,
    ] {
        assert!(!skips_candidate(&kind.into()), "{kind:?}");
    }
}

/// The Windows errors of a failed read and the code the reference's runtime gives each.
#[cfg(windows)]
#[test]
fn windows_read_errors_skip_as_the_reference_does() {
    let skipped = [
        (2, "ENOENT: ERROR_FILE_NOT_FOUND"),
        (3, "ENOENT: ERROR_PATH_NOT_FOUND"),
        (123, "ENOENT: ERROR_INVALID_NAME"),
        (161, "ENOENT: ERROR_BAD_PATHNAME"),
        (5, "EPERM or EACCES: ERROR_ACCESS_DENIED"),
        (1314, "EPERM: ERROR_PRIVILEGE_NOT_HELD"),
        (267, "ENOTDIR or ENOENT: ERROR_DIRECTORY"),
        (1921, "ELOOP: ERROR_CANT_RESOLVE_FILENAME"),
        (206, "ENAMETOOLONG: ERROR_FILENAME_EXCED_RANGE"),
        (19, "EROFS: ERROR_WRITE_PROTECT"),
    ];
    for (code, name) in skipped {
        assert!(
            skips_candidate(&io::Error::from_raw_os_error(code)),
            "{name}"
        );
    }
    let failed = [
        (32, "EBUSY: ERROR_SHARING_VIOLATION"),
        (33, "EBUSY: ERROR_LOCK_VIOLATION"),
        (1117, "EIO: ERROR_IO_DEVICE"),
        (87, "EINVAL: ERROR_INVALID_PARAMETER"),
        (8, "ENOMEM: ERROR_NOT_ENOUGH_MEMORY"),
    ];
    for (code, name) in failed {
        assert!(
            !skips_candidate(&io::Error::from_raw_os_error(code)),
            "{name}"
        );
    }
}

/// A first candidate that another handle holds without sharing (a sharing violation, EBUSY to
/// the reference): neither skipped nor read on, so the setup fails as a whole.
#[cfg(windows)]
#[test]
fn another_read_error_keeps_the_generic_failure() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = Scratch::new("alacritty-busy");
    let places = places(&dir);
    let first = dir.0.join("xdg/alacritty/alacritty.toml");
    seed(&first, "# held");
    let roaming = dir.0.join("roaming/alacritty/alacritty.toml");
    seed(&roaming, "# user");
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&first)
        .unwrap();
    let result = alacritty(&places);
    drop(held);
    assert_eq!(
        result.unwrap_err(),
        "Error: Couldn't install the Alacritty Shift+Enter key binding"
    );
    assert_eq!(fs::read_to_string(&first).unwrap(), "# held");
    assert_eq!(fs::read_to_string(&roaming).unwrap(), "# user");
}

#[test]
fn alacritty_reports_an_install_error_when_it_cannot_create_the_folder() {
    let dir = Scratch::new("alacritty-install");
    let path = dir.0.join("xdg/alacritty");
    seed(&path, "# user");
    assert_eq!(
        alacritty(&places(&dir)).unwrap_err(),
        "Error: Couldn't install the Alacritty Shift+Enter key binding"
    );
    assert_eq!(fs::read_to_string(path).unwrap(), "# user");
}

#[test]
fn an_invalid_first_candidate_name_falls_back_to_appdata() {
    let dir = Scratch::new("alacritty-name");
    let mut places = places(&dir);
    // A name Windows refuses (ERROR_INVALID_NAME, ENOENT to the reference).
    places.config_home = Some(dir.0.join("bad<name"));
    let roaming = dir
        .0
        .join("roaming")
        .join("alacritty")
        .join("alacritty.toml");
    seed(&roaming, "# user");
    let message = alacritty(&places).unwrap();
    assert!(
        message.ends_with(&format!("See {}\n", roaming.display())),
        "{message}"
    );
    assert_eq!(backups(&roaming), ["# user"]);
}

#[test]
fn zed_adds_shift_enter_to_the_existing_terminal_context_on_windows() {
    let dir = Scratch::new("zed-existing");
    let path = dir.0.join(".config/zed/keymap.json");
    let original =
        "[\r\n  // keep\r\n  {\"context\":\"Terminal\",\"bindings\":{\"ctrl-x\":\"cut\"}}\r\n]";
    seed(&path, original);
    assert!(zed(&places(&dir))
        .unwrap()
        .starts_with("Installed Zed Shift+Enter key binding\n"));
    assert_eq!(backups(&path), [original]);
    let text = fs::read_to_string(path).unwrap();
    assert!(text.starts_with("[\r\n  // keep\r\n"));
    assert_eq!(
        jsonc::parse(&text).unwrap(),
        serde_json::json!([{"context":"Terminal","bindings":{"ctrl-x":"cut","shift-enter":["terminal::SendText","\u{1b}\r"]}}])
    );
}

#[test]
fn zed_rejects_unfinished_comments_without_changing_the_keymap() {
    let dir = Scratch::new("zed-bad");
    let path = dir.0.join(".config/zed/keymap.json");
    seed(&path, "[] /* unfinished");
    let result = zed(&places(&dir));
    assert_eq!(fs::read_to_string(&path).unwrap(), "[] /* unfinished");
    assert!(result.unwrap_err().starts_with(
        "Your Zed keymap isn't a readable list of keybindings, so it was left unchanged.\n"
    ));
    assert!(backups(&path).is_empty());
}

#[cfg(unix)]
use std::os::unix::fs::symlink;
#[cfg(windows)]
use std::os::windows::fs::symlink_file as symlink;

#[test]
fn unreadable_zed_keymap_reports_the_read_failure_and_manual_binding() {
    let dir = Scratch::new("zed-read");
    let path = dir.0.join(".config/zed/keymap.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(&path, &path).unwrap();
    let message = zed(&places(&dir)).unwrap_err();
    assert!(message.starts_with(
        "Couldn't read your Zed keymap, so it was left unchanged.\nTo add the binding yourself,"
    ), "{message}");
    assert!(message.contains("terminal::SendText"));
    assert_eq!(fs::read_link(&path).unwrap(), path);
    assert!(backups(&path).is_empty());
}

#[test]
fn zed_never_writes_through_a_symbolic_link() {
    let dir = Scratch::new("zed-link");
    let path = dir.0.join(".config/zed/keymap.json");
    let target = dir.0.join("other.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(&target, &path).unwrap();
    for original in ["[]", ""] {
        seed(&target, original);
        let result = zed(&places(&dir));
        assert_eq!(fs::read_to_string(&target).unwrap(), original);
        let message = result.unwrap_err();
        assert!(
            message.starts_with("Your Zed keymap is a symbolic link, so it was left unchanged.\n")
        );
        assert!(message.ends_with("Then run /terminal-setup.\n"));
        assert!(backups(&path).is_empty());
    }
}

#[test]
fn zed_publishes_the_edit_without_modifying_other_links_to_the_original() {
    let dir = Scratch::new("zed-publish");
    let path = dir.0.join(".config/zed/keymap.json");
    let other = dir.0.join("other.json");
    seed(&path, "[]");
    fs::hard_link(&path, &other).unwrap();
    zed(&places(&dir)).unwrap();
    assert_eq!(fs::read_to_string(other).unwrap(), "[]");
    assert!(fs::read_to_string(path).unwrap().contains("shift-enter"));
}

#[test]
fn unreadable_files_report_which_installation_failed() {
    let dir = Scratch::new("failed-setup");
    let places = places(&dir);
    for path in [
        "xdg/alacritty/alacritty.toml",
        ".config/zed/keymap.json",
        "AppData/Roaming/Code/User/keybindings.json",
    ] {
        fs::create_dir_all(dir.0.join(path)).unwrap();
    }
    assert_eq!(
        alacritty(&places).unwrap_err(),
        "Error: EISDIR: illegal operation on a directory, read"
    );
    assert_eq!(
        zed(&places).unwrap_err(),
        "Error: Couldn't install the Zed Shift+Enter key binding"
    );
    assert_eq!(
        editor_setup(Editor::VsCode, &dir.0).unwrap_err(),
        "Error: Couldn't install the VSCode terminal Shift+Enter key binding"
    );
}
