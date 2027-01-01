use ferraqua_icons::{IconData, icons};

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
    Section(&'static str),
    Link(Page, &'static str, IconData),
    Footer(Page, IconData),
}

pub(super) const SIDEBAR: &[Element] = &[
    Element::Link(Page::Search, "Search", icons::SEARCH),
    Element::Link(Page::Home, "Home", icons::HOUSE),
    Element::Section("Library"),
    Element::Link(Page::Pins, "Pins", icons::PIN),
    Element::Link(Page::Songs, "Songs", icons::MUSIC_NOTE),
    Element::Link(Page::Artists, "Artists", icons::MUSIC_MIC),
    Element::Link(Page::Albums, "Albums", icons::SQUARE_STACK),
    Element::Link(Page::Genres, "Genres", icons::GUITARS),
    Element::Section("Playlists"),
    Element::Link(Page::AllPlaylists, "All Playlists", icons::MUSIC_NOTE_LIST),
    Element::Link(Page::FavoriteSongs, "Favorite Songs", icons::STAR_FILL),
    Element::Footer(Page::Settings, icons::GEAR),
];
