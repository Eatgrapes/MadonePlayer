use serde::{Deserialize, Serialize};

use crate::{Language, Page, i18n::Label};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: Language,
    pub startup: Startup,
    pub keep_search: bool,
    pub appearance: Appearance,
    pub accent: Accent,
    pub reduce_transparency: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: Language::English,
            startup: Startup::Home,
            keep_search: true,
            appearance: Appearance::Dark,
            accent: Accent::Red,
            reduce_transparency: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Startup {
    Home,
    Search,
    Songs,
    FavoriteSongs,
}

impl Startup {
    pub(crate) const ALL: [Self; 4] = [Self::Home, Self::Search, Self::Songs, Self::FavoriteSongs];

    pub(crate) fn page(self) -> Page {
        match self {
            Self::Home => Page::Home,
            Self::Search => Page::Search,
            Self::Songs => Page::Songs,
            Self::FavoriteSongs => Page::FavoriteSongs,
        }
    }

    pub(crate) fn label(self) -> Label {
        match self {
            Self::Home => Label::Home,
            Self::Search => Label::Search,
            Self::Songs => Label::Songs,
            Self::FavoriteSongs => Label::FavoriteSongs,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    Red,
    Orange,
    Green,
    Blue,
    Purple,
    Pink,
}

impl Accent {
    pub(crate) const ALL: [Self; 6] = [
        Self::Red,
        Self::Orange,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Pink,
    ];

    pub(crate) fn color(self) -> u32 {
        match self {
            Self::Red => 0xffed3555,
            Self::Orange => 0xffed831b,
            Self::Green => 0xff30ae5c,
            Self::Blue => 0xff0a84ff,
            Self::Purple => 0xff9954de,
            Self::Pink => 0xffed4f9b,
        }
    }
}
