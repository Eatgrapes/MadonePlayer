use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    Chinese,
}

include!(concat!(env!("OUT_DIR"), "/labels.rs"));

impl Language {
    pub(crate) fn text(self, label: Label) -> &'static str {
        let (en, zh) = LABELS[label as usize];
        match self {
            Self::English => en,
            Self::Chinese => zh,
        }
    }

    pub fn settings_title(self) -> &'static str {
        self.text(Label::Settings)
    }

    pub(crate) fn name(self) -> &'static str {
        self.text(Label::LanguageName)
    }
}
