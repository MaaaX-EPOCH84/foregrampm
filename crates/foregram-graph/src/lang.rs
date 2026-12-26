// ForegramPM — the language of a drawing's CJK texts.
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
