//! The settings screen: showing the stored settings and changing them.

use slint::{ComponentHandle, ModelRc, SharedString};

use super::{Bridge, Choices, Notice, Prefs, Question, Section, Setting, View, now};
use crate::app::locale::{self, LANGS};
use crate::platform::autostart;
use crate::store::{
    Accent, Density, FirstDay, Motion, NewTaskPosition, Page, Settings, TextSize, ThemeChoice,
};

// The options in the order the screen shows them.
const FIRST_DAYS: [FirstDay; 4] = [
    FirstDay::System,
    FirstDay::Monday,
    FirstDay::Sunday,
    FirstDay::Saturday,
];
const PAGES: [Page; 4] = [Page::Home, Page::Day, Page::Week, Page::Month];
const THEMES: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Light, ThemeChoice::Dark];
const ACCENTS: [Accent; 6] = [
    Accent::Blue,
    Accent::Green,
    Accent::Purple,
    Accent::Orange,
    Accent::Pink,
    Accent::Gray,
];
const TEXT_SIZES: [TextSize; 3] = [TextSize::Small, TextSize::Normal, TextSize::Large];
const DENSITIES: [Density; 2] = [Density::Comfortable, Density::Compact];
const MOTIONS: [Motion; 3] = [Motion::System, Motion::On, Motion::Off];
const POSITIONS: [NewTaskPosition; 2] = [NewTaskPosition::Bottom, NewTaskPosition::Top];
/// The latest hour a day can start at.
const LAST_HOUR: i8 = 6;

fn index_of<T: PartialEq>(options: &[T], value: &T) -> i32 {
    let index = options.iter().position(|option| option == value);
    index.unwrap_or(0) as i32
}

fn pick<T: Copy>(options: &[T], index: i32, value: &mut T) {
    let option = usize::try_from(index).ok().and_then(|i| options.get(i));
    if let Some(option) = option {
        *value = *option;
    }
}

impl Bridge {
    pub(super) fn open_settings(&self) {
        if !self.leave_detail() {
            return;
        }
        self.show_section(Section::General);
        self.ui(|_, app| app.set_view(View::Settings));
        self.check_autostart();
    }

    pub(super) fn show_section(&self, section: Section) {
        self.ui(|window, _| window.global::<Prefs>().set_section(section));
        self.check_autostart();
        self.list_backups();
    }

    /// The user can switch the start of a program off in Windows itself, at any time.
    pub(super) fn check_autostart(&self) {
        if self.section_shown() == Some(Section::General) {
            let name = self.run_value.as_deref();
            let off = name.is_some_and(autostart::switched_off);
            self.ui(|window, _| window.global::<Prefs>().set_autostart_overruled(off));
        }
    }

    /// The section on the screen, if the settings are.
    pub(super) fn section_shown(&self) -> Option<Section> {
        self.ui(|window, app| {
            (app.get_view() == View::Settings).then(|| window.global::<Prefs>().get_section())
        })
    }

    /// Shows `settings` in the controls.
    pub(super) fn show_choices(&self, settings: &Settings) {
        let lang = self.lang.get();
        // The first entry follows Windows.
        let language = settings
            .language
            .as_ref()
            .and_then(|code| LANGS.iter().position(|lang| lang.code == code))
            .map_or(0, |index| index as i32 + 1);
        let names: Vec<SharedString> = LANGS.iter().map(|lang| lang.name.into()).collect();
        let hours: Vec<SharedString> = (0..=LAST_HOUR)
            .map(|hour| locale::hour_of_day(lang, hour).into())
            .collect();
        self.ui(|window, _| {
            let prefs = window.global::<Prefs>();
            prefs.set_languages(ModelRc::from(names.as_slice()));
            prefs.set_hours(ModelRc::from(hours.as_slice()));
            prefs.set_now(Choices {
                language,
                first_day: index_of(&FIRST_DAYS, &settings.first_day),
                day_start: settings.day_start_hour.into(),
                first_page: index_of(&PAGES, &settings.first_page),
                autostart: settings.autostart,
                always_on_top: settings.always_on_top,
                theme: index_of(&THEMES, &settings.theme),
                accent: index_of(&ACCENTS, &settings.accent),
                text_size: index_of(&TEXT_SIZES, &settings.text_size),
                density: index_of(&DENSITIES, &settings.density),
                motion: index_of(&MOTIONS, &settings.motion),
                new_task: index_of(&POSITIONS, &settings.new_task_position),
                done_to_bottom: settings.done_to_bottom,
                hide_done: settings.hide_done,
            });
        });
    }

    /// `option` counts as in `Choices`; for a switch 1 is on.
    pub(super) fn choose(&self, setting: Setting, option: i32) {
        let on = option != 0;
        self.change_settings(|new| match setting {
            Setting::Language => {
                let index = usize::try_from(option - 1).ok();
                let lang = index.and_then(|index| LANGS.get(index));
                new.language = lang.map(|lang| lang.code.to_owned());
            }
            Setting::FirstDay => pick(&FIRST_DAYS, option, &mut new.first_day),
            Setting::DayStart => {
                new.day_start_hour = option.clamp(0, LAST_HOUR.into()) as i8;
            }
            Setting::FirstPage => pick(&PAGES, option, &mut new.first_page),
            Setting::Autostart => new.autostart = on,
            Setting::AlwaysOnTop => new.always_on_top = on,
            Setting::Theme => pick(&THEMES, option, &mut new.theme),
            Setting::Accent => pick(&ACCENTS, option, &mut new.accent),
            Setting::TextSize => pick(&TEXT_SIZES, option, &mut new.text_size),
            Setting::Density => pick(&DENSITIES, option, &mut new.density),
            Setting::Motion => pick(&MOTIONS, option, &mut new.motion),
            Setting::NewTask => pick(&POSITIONS, option, &mut new.new_task_position),
            Setting::DoneToBottom => new.done_to_bottom = on,
            Setting::HideDone => new.hide_done = on,
        });
    }

    pub(super) fn ask_reset(&self) {
        self.ask(Question::Reset, "", 0, None);
    }

    pub(super) fn toggle_sidebar(&self) {
        self.change_settings(|settings| settings.sidebar_closed = !settings.sidebar_closed);
    }

    /// The place of the window and the sidebar are remembered, not chosen, so they stay.
    pub(super) fn reset_settings(&self) {
        self.change_settings(|settings| {
            *settings = Settings {
                window: settings.window,
                sidebar_closed: settings.sidebar_closed,
                ..Settings::default()
            };
        });
    }

    /// Saves the change and makes it visible. What could not be done is shown as it was.
    fn change_settings(&self, change: impl FnOnce(&mut Settings)) {
        let Some(old) = self.stored_settings() else {
            return;
        };
        let mut new = old.clone();
        change(&mut new);
        let refused = new.autostart != old.autostart && !self.set_autostart(new.autostart);
        if refused {
            new.autostart = old.autostart;
        }
        if new != old {
            let result = self
                .state
                .borrow_mut()
                .as_mut()
                .map(|state| state.update_settings(new.clone(), now()));
            if let Some(Err(error)) = result {
                self.finish(Some(&error.into()));
                // Read again by now: the change may be stored although it was reported as failed.
                let stored = self.stored_settings().unwrap_or(old);
                if stored.autostart != new.autostart {
                    self.set_autostart(stored.autostart);
                }
                if self.state.borrow().is_some() {
                    self.apply_settings(&stored);
                }
                return;
            }
            self.apply_settings(&new);
        }
        if refused {
            self.show_notice(Notice::AutostartRefused);
        } else if !super::is_good_news(self.ui(|_, app| app.get_notice())) {
            // Whatever did not work before, this did.
            self.dismiss_notice();
        }
    }

    fn stored_settings(&self) -> Option<Settings> {
        let state = self.state.borrow();
        state.as_ref().map(|state| state.settings().clone())
    }

    /// Returns whether Windows took it.
    pub(super) fn set_autostart(&self, on: bool) -> bool {
        let Some(name) = &self.run_value else {
            return false;
        };
        let written = match on {
            true => std::env::current_exe().and_then(|exe| autostart::set(name, Some(&exe))),
            false => autostart::set(name, None),
        };
        written.is_ok()
    }
}
