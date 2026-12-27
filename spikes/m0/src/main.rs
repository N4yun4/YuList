#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! M0: prototipe pembuktian. Bukan kode produk.

use std::{cell::Cell, path::PathBuf, rc::Rc, time::Duration};

use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

slint::include_modules!();

const TASKS: TableDefinition<u64, &[u8]> = TableDefinition::new("tasks");
type Res<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Serialize, Deserialize)]
struct Task {
    title: String,
    note: String,
    done: bool,
    important: bool,
}

fn arg(name: &str) -> Option<String> {
    let mut it = std::env::args().skip_while(move |a| a != name);
    it.next()?;
    it.next()
}

fn seed(db: &Database, count: u64) -> Res<()> {
    let samples = [
        ("Kumpulkan laporan praktikum", "", false, true),
        ("Olahraga pagi 30 menit", "", true, false),
        ("Draf bab 3: metodologi", "Januari", false, false),
        ("Finish the quarterly report", "", false, false),
        ("Größenänderung überprüfen", "", true, false),
        ("Купить продукты на неделю", "", false, false),
        ("買い物に行く、宿題をする", "", false, true),
        ("보고서 제출하기", "", false, false),
        ("设置任务目标并总结", "", true, false),
        ("Beli galon", "", false, false),
    ];
    let tx = db.begin_write()?;
    {
        let mut table = tx.open_table(TASKS)?;
        for i in 0..count {
            let (t, n, done, important) = samples[i as usize % samples.len()];
            let title = if i < 10 { t.into() } else { format!("{t} ({i})") };
            let task = Task { title, note: n.into(), done, important };
            table.insert(i, serde_json::to_vec(&task)?.as_slice())?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn load(db: &Database) -> Res<Vec<TaskRow>> {
    let tx = db.begin_read()?;
    let table = tx.open_table(TASKS)?;
    let mut rows = Vec::new();
    for item in table.iter()? {
        let (id, bytes) = item?;
        let t: Task = serde_json::from_slice(bytes.value())?;
        rows.push(TaskRow {
            id: id.value() as i32,
            font: font_for(&t.title).into(),
            title: t.title.into(),
            note: t.note.into(),
            done: t.done,
            important: t.important,
        });
    }
    Ok(rows)
}

fn save_done(db: &Database, id: u64, done: bool) -> Res<()> {
    let tx = db.begin_write()?;
    {
        let mut table = tx.open_table(TASKS)?;
        let Some(mut task) = table.get(id)?.map(|b| serde_json::from_slice::<Task>(b.value())).transpose()? else {
            return Ok(());
        };
        task.done = done;
        table.insert(id, serde_json::to_vec(&task)?.as_slice())?;
    }
    tx.commit()?;
    Ok(())
}

/// Pilih huruf menurut isi teks. Tanpa ini, Han sederhana jatuh ke huruf Jepang
/// yang tidak punya sebagian karakternya, sehingga huruf hilang.
fn font_for(text: &str) -> &'static str {
    let has = |r: std::ops::RangeInclusive<char>| text.chars().any(|c| r.contains(&c));
    if has('\u{3040}'..='\u{30FF}') {
        "Yu Gothic UI"
    } else if has('\u{AC00}'..='\u{D7AF}') {
        "Malgun Gothic"
    } else if has('\u{3400}'..='\u{9FFF}') {
        "Microsoft YaHei UI"
    } else {
        "Segoe UI"
    }
}

/// Format tanggal memakai data bahasa milik Windows. `format` kosong = tanggal panjang.
fn win_date(locale: &str, d: jiff::civil::Date, format: Option<&str>) -> SharedString {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, Globalization::GetDateFormatEx};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (loc, fmt) = (wide(locale), format.map(wide));
    let st = SYSTEMTIME { wYear: d.year() as u16, wMonth: d.month() as u16, wDay: d.day() as u16, ..Default::default() };
    let mut buf = [0u16; 128];
    let n = unsafe {
        GetDateFormatEx(
            loc.as_ptr(),
            if fmt.is_some() { 0 } else { 2 },
            &st,
            fmt.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
            buf.as_mut_ptr(),
            buf.len() as i32,
            std::ptr::null(),
        )
    };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize]).into()
}

fn ms_since_process_start() -> f64 {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::{SystemInformation::GetSystemTimePreciseAsFileTime, Threading::{GetCurrentProcess, GetProcessTimes}},
    };
    let t = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    let (mut c, mut e, mut k, mut u, mut now) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut c, &mut e, &mut k, &mut u);
        GetSystemTimePreciseAsFileTime(&mut now);
    }
    t(now).saturating_sub(t(c)) as f64 / 10_000.0
}

fn main() -> Res<()> {
    let lang = arg("--lang").unwrap_or_else(|| "id".into());
    let count: u64 = arg("--count").and_then(|c| c.parse().ok()).unwrap_or(1000);
    let path = arg("--db").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("yulist-m0.redb"));

    let fresh = !path.exists();
    let db = Rc::new(Database::builder().set_cache_size(4 << 20).create(&path)?);
    if fresh {
        seed(&db, count)?;
    }

    let ui = MainWindow::new()?;
    slint::select_bundled_translation(&lang)?;
    ui.set_ui_font(match lang.as_str() { "ja" => "Yu Gothic UI", "ko" => "Malgun Gothic", "zh" => "Microsoft YaHei UI", _ => "Segoe UI" }.into());
    ui.global::<Theme>().set_dark(arg("--theme").as_deref() == Some("dark"));
    if arg("--view").as_deref() == Some("summary") {
        ui.set_view(3);
    }

    let rows = load(&db)?;
    ui.set_done_count(rows.iter().filter(|r| r.done).count() as i32);
    let model = Rc::new(VecModel::from(rows));
    ui.set_tasks(ModelRc::from(model.clone()));

    let locale = match lang.as_str() {
        "id" => "id-ID", "ja" => "ja-JP", "ru" => "ru-RU", "de" => "de-DE", "ko" => "ko-KR", "zh" => "zh-CN", _ => "en-US",
    };
    let day = jiff::civil::date(2026, 12, 28);
    ui.set_date_title(win_date(locale, day, None));
    let span = |n: i64| day.checked_add(jiff::Span::new().days(n)).unwrap();
    ui.set_range_title(slint::format!("{} – {}", win_date(locale, day, Some("d MMM yyyy")), win_date(locale, span(6), Some("d MMM yyyy"))));
    let data = [(4, 5), (5, 5), (2, 4), (3, 3), (3, 4), (1, 2), (0, 1)];
    let bars: Vec<DayBar> = data.iter().enumerate().map(|(i, &(done, total))| DayBar {
        label: win_date(locale, span(i as i64), Some("ddd")), done, total,
    }).collect();
    ui.set_best_day(win_date(locale, span(1), Some("dddd")));
    ui.set_bars(ModelRc::from(Rc::new(VecModel::from(bars))));

    let (weak, db2) = (ui.as_weak(), db.clone());
    ui.on_toggle(move |index| {
        let Some(mut row) = model.row_data(index as usize) else { return };
        row.done = !row.done;
        if save_done(&db2, row.id as u64, row.done).is_err() {
            return;
        }
        let ui = weak.unwrap();
        ui.set_done_count(ui.get_done_count() + if row.done { 1 } else { -1 });
        model.set_row_data(index as usize, row);
    });

    // Catat waktu saat baris pertama benar-benar dibuat untuk digambar.
    let shown = Rc::new(Cell::new(false));
    let timer = slint::Timer::default();
    if let Some(out) = arg("--bench") {
        let s = shown.clone();
        ui.on_first_row_shown(move || s.set(true));
        let done = Cell::new(false);
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(1), move || {
            if shown.get() && !done.replace(true) {
                let _ = std::fs::write(&out, format!("{:.1}", ms_since_process_start()));
                let _ = slint::quit_event_loop();
            }
        });
    }
    ui.run()?;
    Ok(())
}
