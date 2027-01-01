use ferraqua_icons::{IconData, icons};

use crate::i18n::Label;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Search,
    Home,
    Pins,
    Songs,
    Artists,
    Albums,
    Genres,
    AllPlaylists,
    FavoriteSongs,
    Settings,
}

pub(super) enum Element {
    Section(Label),
    Link(Page, Label, IconData),
    Footer(Page, IconData),
}

pub(super) const SIDEBAR: &[Element] = &[
    Element::Link(Page::Search, Label::Search, icons::SEARCH),
    Element::Link(Page::Home, Label::Home, icons::HOUSE),
    Element::Section(Label::Library),
    Element::Link(Page::Pins, Label::Pins, icons::PIN),
    Element::Link(Page::Songs, Label::Songs, icons::MUSIC_NOTE),
    Element::Link(Page::Artists, Label::Artists, icons::MUSIC_MIC),
    Element::Link(Page::Albums, Label::Albums, icons::SQUARE_STACK),
    Element::Link(Page::Genres, Label::Genres, icons::GUITARS),
    Element::Section(Label::Playlists),
    Element::Link(
        Page::AllPlaylists,
        Label::AllPlaylists,
        icons::MUSIC_NOTE_LIST,
    ),
    Element::Link(Page::FavoriteSongs, Label::FavoriteSongs, icons::STAR_FILL),
    Element::Footer(Page::Settings, icons::GEAR),
];
