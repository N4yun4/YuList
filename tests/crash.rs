use std::collections::HashSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::civil::date;
use yulist::domain::Period;
use yulist::store::Store;

/// Runs the writer, kills it after `delay`, and returns the ids it acknowledged.
fn write_then_kill(dir: &Path, delay: Duration) -> Vec<u64> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_crash_writer"))
        .arg(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(delay);
    let exited = child.try_wait().unwrap();
    child.kill().unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        exited.is_none(),
        "writer stopped by itself: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut text = String::new();
    output.stdout.as_slice().read_to_string(&mut text).unwrap();
    // A line without its newline was cut off by the kill and acknowledges nothing.
    text.split_inclusive('\n')
        .filter_map(|line| line.strip_suffix('\n'))
        .map(|line| line.trim().parse().unwrap())
        .collect()
}

/// Every acknowledged task is readable, listed on its day, and its id will not be handed out again.
fn assert_kept(store: &Store, acknowledged: &[u64], context: &str) {
    let listed: HashSet<u64> = store
        .in_period(Period::Day(date(2027, 1, 1)))
        .unwrap()
        .iter()
        .map(|task| task.id)
        .collect();
    let next_id = store.next_id().unwrap();
    for &id in acknowledged {
        assert!(
            store.get(id).unwrap().is_some(),
            "{context}: task {id} was lost"
        );
        assert!(listed.contains(&id), "{context}: task {id} is not listed");
        assert!(next_id > id, "{context}: id {id} would be reused");
    }
}

/// A value in `0..span` that differs between rounds and between runs.
fn jitter(round: u64, span: u64) -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    (u64::from(nanos / 100) + round * 37) % span
}

#[test]
fn acknowledged_tasks_survive_kill() {
    let dir = tempfile::tempdir().unwrap();
    let mut acknowledged = Vec::new();
    for round in 0..50 {
        let delay = Duration::from_millis(20 + jitter(round, 101));
        acknowledged.extend(write_then_kill(dir.path(), delay));

        let store = Store::open(dir.path())
            .unwrap_or_else(|e| panic!("round {round}, after {delay:?}: {e:?}"));
        assert_kept(&store, &acknowledged, &format!("round {round}"));
    }
    assert!(!acknowledged.is_empty(), "no write was ever acknowledged");
    println!("{} acknowledged writes", acknowledged.len());
}

/// Killing the very first run must not leave a half-made file that reads as damaged.
#[test]
fn kill_while_the_database_is_created() {
    for round in 0..150 {
        let dir = tempfile::tempdir().unwrap();
        let delay = Duration::from_micros(2_000 + jitter(round, 30_000));
        let acknowledged = write_then_kill(dir.path(), delay);

        let store = Store::open(dir.path())
            .unwrap_or_else(|e| panic!("round {round}, after {delay:?}: {e:?}"));
        assert_kept(&store, &acknowledged, &format!("round {round}"));
    }
}
