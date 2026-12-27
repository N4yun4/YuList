use std::path::Path;

use yulist::platform::{autostart, instance, shell};

/// Removes the test's Run value even when an assertion fails.
struct RunValue(String);

impl Drop for RunValue {
    fn drop(&mut self) {
        let _ = autostart::set(&self.0, None);
    }
}

#[test]
fn autostart_round_trip() {
    let value = RunValue(format!("YuList-test-{}", std::process::id()));
    let exe = Path::new(r"C:\Program Files\Yu List\yulist.exe");

    autostart::set(&value.0, Some(exe)).unwrap();
    assert_eq!(
        autostart::get(&value.0).as_deref(),
        Some(r#""C:\Program Files\Yu List\yulist.exe""#)
    );

    autostart::set(&value.0, None).unwrap();
    assert_eq!(autostart::get(&value.0), None);
    // Turning it off twice is not an error.
    autostart::set(&value.0, None).unwrap();
}

#[test]
fn autostart_refuses_interior_nul() {
    let value = RunValue(format!("YuList-test-nul-{}", std::process::id()));
    let cut = format!("{}\0tail", value.0);

    let error = autostart::set(&cut, Some(Path::new(r"C:\yulist.exe"))).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    let error = autostart::set(&value.0, Some(Path::new("C:\\yu\0list.exe"))).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(autostart::get(&value.0), None);
}

#[test]
fn autostart_reads_long_commands() {
    let value = RunValue(format!("YuList-test-long-{}", std::process::id()));
    let exe = format!(r"C:\{}\yulist.exe", "a".repeat(2000));

    autostart::set(&value.0, Some(Path::new(&exe))).unwrap();
    assert_eq!(autostart::get(&value.0), Some(format!("\"{exe}\"")));
}

#[test]
fn second_instance_is_refused() {
    let name = format!("YuList-test-{}", std::process::id());
    let first = instance::acquire(&name);
    assert!(first.is_some());
    assert!(instance::acquire(&name).is_none());
    drop(first);
    assert!(instance::acquire(&name).is_some());
}

#[test]
fn shell_refuses_anything_but_folders_and_https() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("note.txt");
    std::fs::write(&file, "x").unwrap();
    let missing = dir.path().join("missing");

    for target in [
        "",
        "notepad.exe",
        "http://example.com",
        "file:///C:/Windows",
        "https://",
        r"\\localhost\c$",
        "//localhost/c$",
        r"\\?\UNC\localhost\c$",
        file.to_str().unwrap(),
        missing.to_str().unwrap(),
    ] {
        let error = shell::open(target).expect_err(target);
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{target}");
    }
}
