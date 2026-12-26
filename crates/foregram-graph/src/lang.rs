// ForegramPM — how the texts of a drawing are written: the language, the emoji.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

/// The language whose forms a drawing takes for its CJK texts. Unicode
/// gives one code to an ideograph that Japan, Korea, mainland China and
/// Taiwan draw differently: the characters alone do not say which form is
/// meant. The exchange format carries no text, hence no language; the
/// source format declares one, and the renderer picks the forms by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// Japanese.
    Ja,
    /// Chinese in simplified characters, as mainland China draws them.
    ZhHans,
    /// Chinese in traditional characters, as Taiwan draws them.
    ZhHant,
    /// Korean.
    Ko,
}

impl Lang {
    /// Every language, in the order the messages list them.
    pub const ALL: [Lang; 4] = [Lang::Ja, Lang::ZhHans, Lang::ZhHant, Lang::Ko];

    /// The BCP 47 tag of the language, as the source format writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Ja => "ja",
            Lang::ZhHans => "zh-Hans",
            Lang::ZhHant => "zh-Hant",
            Lang::Ko => "ko",
        }
    }
}

/// How a drawing shows an emoji whose text does not say it by a selector,
/// U+FE0F for the colours or U+FE0E for the ink.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Emoji {
    /// In its own colours.
    #[default]
    Color,
    /// In the ink of the text around it.
    Mono,
}

impl Emoji {
    /// Both, in the order the messages list them.
    pub const ALL: [Emoji; 2] = [Emoji::Color, Emoji::Mono];

    /// The word the source format writes.
    pub fn as_str(self) -> &'static str {
        match self {
            Emoji::Color => "color",
            Emoji::Mono => "mono",
        }
    }
}

/// What a file declares about all its texts, and the characters alone do
/// not say. The default is what a file that declares nothing gets: no
/// language, emoji in colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Writing {
    /// The language of the CJK texts; none refuses a character that needs
    /// one.
    pub lang: Option<Lang>,
    /// How an emoji without a selector is shown.
    pub emoji: Emoji,
}
