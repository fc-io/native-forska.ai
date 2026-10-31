//! The panic log: what a panic on another thread writes there, and the
//! log starting over once it is past its size. The hook is the process's,
//! so these tests have a binary of their own.

use std::{fs, thread};

use forska::panic_log;

#[test]
fn a_panic_on_another_thread_is_written_with_where_and_a_backtrace() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("logs/panics.log");
    panic_log::install(path.clone());

    let line = line!() + 3;
    let worker = thread::Builder::new()
        .name("worker".into())
        .spawn(|| panic!("the worker gave up"))
        .unwrap();
    assert!(worker.join().is_err());

    let log = fs::read_to_string(&path).unwrap();
    let mut lines = log.lines();
    let header = lines.next().unwrap();
    assert!(header.starts_with("--- "), "{header}");
    assert!(
        header.ends_with(&format!(", forska.ai {}", version_and_platform())),
        "{header}"
    );
    let at = lines.next().unwrap();
    let expected = format!("thread 'worker' panicked at {}:{line}:", file!());
    assert!(at.starts_with(&expected) && at.ends_with(':'), "{at}");
    assert_eq!(lines.next(), Some("the worker gave up"));
    if cfg!(target_os = "macos") {
        assert!(lines.next().unwrap().starts_with("slide: 0x"));
    }
    assert_eq!(lines.next(), Some("stack backtrace:"));
    // Every frame has its address, which is all a stripped build has.
    let frame = lines.next().unwrap();
    let (index, rest) = frame.split_once(':').unwrap();
    assert_eq!(index.trim(), "0", "{frame}");
    assert!(rest.trim_start().starts_with("0x"), "{frame}");
}

#[test]
fn a_log_past_its_size_starts_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("panics.log");
    panic_log::append(&path, "first\n").unwrap();
    panic_log::append(&path, "second\n").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first\nsecond\n");

    let full = "x".repeat(panic_log::MAX_LEN as usize + 1);
    fs::write(&path, &full).unwrap();
    panic_log::append(&path, "third\n").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "third\n");
}

fn version_and_platform() -> String {
    let (os, arch) = (std::env::consts::OS, std::env::consts::ARCH);
    format!("{} on {os} {arch}", env!("CARGO_PKG_VERSION"))
}
