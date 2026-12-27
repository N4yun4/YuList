use jiff::civil::{Weekday, date};
use yulist::app::locale::{
    LANGS, day_title, font_for, hour_of_day, month_title, pick, short_date, ui_font, weekday_short,
    windows_languages,
};

#[test]
fn saved_language_wins_then_windows_then_english() {
    assert_eq!(pick(None, &["id-ID".into()]).code, "id");
    assert_eq!(pick(None, &["fr-FR".into(), "id".into()]).code, "id");
    assert_eq!(pick(None, &["fr-FR".into()]).code, "en");
    assert_eq!(pick(None, &[]).code, "en");
    assert_eq!(pick(Some("en"), &["id-ID".into()]).code, "en");
    assert_eq!(pick(Some("xx"), &["id-ID".into()]).code, "id");
}

#[test]
fn windows_reports_at_least_one_language() {
    let languages = windows_languages();
    assert!(!languages.is_empty());
    assert!(languages.iter().all(|l| !l.is_empty() && !l.contains('\0')));
}

#[test]
fn dates_follow_the_app_language() {
    let day = date(2026, 12, 28);
    let (en, id) = (&LANGS[0], &LANGS[1]);
    assert!(day_title(id, day).contains("Desember"));
    assert!(day_title(en, day).contains("December"));
    assert!(short_date(id, day).contains("28"));
    assert!(!short_date(id, day).contains("Desember"));
    assert_eq!(month_title(id, day), "Desember 2026");
    assert_eq!(month_title(en, day), "December 2026");
    assert_eq!(weekday_short(id, Weekday::Monday), "Sen");
    assert_eq!(weekday_short(en, Weekday::Sunday), "Sun");
}

#[test]
fn hours_are_written_the_way_of_the_language() {
    let (en, id) = (&LANGS[0], &LANGS[1]);
    assert_eq!(hour_of_day(id, 0), "00.00");
    assert_eq!(hour_of_day(id, 6), "06.00");
    assert!(hour_of_day(en, 0).starts_with("12:00"));
    assert!(hour_of_day(en, 6).starts_with("6:00"));
}

#[test]
fn dates_windows_cannot_format_fall_back_to_iso() {
    assert_eq!(day_title(&LANGS[0], date(1500, 1, 2)), "1500-01-02");
}

#[test]
fn fonts_cover_the_script_of_the_text() {
    assert_eq!(font_for("Beli galon"), "Segoe UI");
    assert_eq!(font_for("買い物に行く"), "Yu Gothic UI");
    assert_eq!(font_for("보고서 제출"), "Malgun Gothic");
    assert_eq!(font_for("设置任务目标"), "Microsoft YaHei UI");
    assert_eq!(ui_font(&LANGS[1]), "Segoe UI");
}
