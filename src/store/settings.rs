use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};

/// Declares a setting stored by variant name; the first variant is the default.
macro_rules! choice {
    ($name:ident { $first:ident, $($rest:ident),+ }) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            #[default]
            $first,
            $($rest),+
        }
    };
}

choice!(FirstDay {
    System,
    Monday,
    Sunday,
    Saturday
});
choice!(Page {
    Home,
    Day,
    Week,
    Month
});
choice!(ThemeChoice {
    System,
    Light,
    Dark
});
choice!(Accent {
    Blue,
    Green,
    Purple,
    Orange,
    Pink,
    Gray
});

/// Declared smallest first, so the default is not the first variant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
}

choice!(Density {
    Comfortable,
    Compact
});
choice!(Motion { System, On, Off });
choice!(NewTaskPosition { Bottom, Top });

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(deserialize_with = "or_default")]
    pub sidebar_closed: bool,
    /// `None` follows Windows.
    #[serde(deserialize_with = "or_default")]
    pub language: Option<String>,
    #[serde(deserialize_with = "or_default")]
    pub first_day: FirstDay,
    /// What the app opens with.
    #[serde(deserialize_with = "or_default")]
    pub first_page: Page,
    #[serde(deserialize_with = "day_start_hour")]
    pub day_start_hour: i8,
    #[serde(deserialize_with = "or_default")]
    pub autostart: bool,
    #[serde(deserialize_with = "or_default")]
    pub always_on_top: bool,
    #[serde(deserialize_with = "or_default")]
    pub theme: ThemeChoice,
    #[serde(deserialize_with = "or_default")]
    pub accent: Accent,
    #[serde(deserialize_with = "or_default")]
    pub text_size: TextSize,
    #[serde(deserialize_with = "or_default")]
    pub density: Density,
    #[serde(deserialize_with = "or_default")]
    pub motion: Motion,
    #[serde(deserialize_with = "or_default")]
    pub new_task_position: NewTaskPosition,
    #[serde(deserialize_with = "or_default")]
    pub done_to_bottom: bool,
    #[serde(deserialize_with = "or_default")]
    pub hide_done: bool,
    #[serde(deserialize_with = "or_default")]
    pub window: Option<WindowPlace>,
}

/// One unreadable value must not cost the user every other setting.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

fn day_start_hour<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i8, D::Error> {
    let hour: i8 = or_default(deserializer)?;
    Ok(if (0..=6).contains(&hour) { hour } else { 0 })
}
