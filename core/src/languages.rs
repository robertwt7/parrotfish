//! The languages, and which model knows them.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Language {
    /// What the name of a subtitle file says, as players expect it.
    pub code: &'static str,
    pub name: &'static str,
    /// What Whisper calls it, if it knows it.
    #[serde(serialize_with = "known")]
    pub whisper: Option<&'static str>,
    #[serde(serialize_with = "known")]
    pub parakeet: Option<&'static str>,
    /// What Hy-MT3 calls it, if it can translate into it.
    #[serde(serialize_with = "known")]
    pub translate: Option<&'static str>,
}

/// The window only wants to know whether, and not under which name.
fn known<S: serde::Serializer>(name: &Option<&str>, to: S) -> std::result::Result<S::Ok, S::Error> {
    to.serialize_bool(name.is_some())
}

/// w: Whisper hears it. p: Parakeet too. t: Hy-MT3 translates it.
const fn l(code: &'static str, name: &'static str, knows: &'static str) -> Language {
    let b = knows.as_bytes();
    let (mut whisper, mut parakeet, mut translate) = (None, None, None);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'w' => whisper = Some(code),
            b'p' => parakeet = Some(code),
            b't' => translate = Some(name),
            _ => {}
        }
        i += 1;
    }
    Language { code, name, whisper, parakeet, translate }
}

const fn called(mut language: Language, whisper: Option<&'static str>, translate: Option<&'static str>) -> Language {
    language.whisper = whisper;
    language.translate = translate;
    language
}

pub const LANGUAGES: &[Language] = &[
    l("af", "Afrikaans", "wt"),
    l("sq", "Albanian", "wt"),
    l("am", "Amharic", "wt"),
    l("ar", "Arabic", "wt"),
    l("hy", "Armenian", "wt"),
    l("as", "Assamese", "wt"),
    l("az", "Azerbaijani", "wt"),
    l("ba", "Bashkir", "wt"),
    l("eu", "Basque", "wt"),
    l("be", "Belarusian", "wt"),
    l("bn", "Bengali", "wt"),
    l("bs", "Bosnian", "w"),
    l("br", "Breton", "w"),
    l("bg", "Bulgarian", "wpt"),
    l("my", "Burmese", "wt"),
    l("yue", "Cantonese", "wt"),
    l("ca", "Catalan", "wt"),
    l("ceb", "Cebuano", "t"),
    l("ckb", "Central Kurdish", "t"),
    l("zh", "Chinese", "wt"),
    called(l("zh-TW", "Chinese (Traditional)", ""), None, Some("Traditional Chinese")),
    l("hr", "Croatian", "wpt"),
    l("cs", "Czech", "wpt"),
    l("da", "Danish", "wpt"),
    l("nl", "Dutch", "wpt"),
    l("en", "English", "wpt"),
    l("eo", "Esperanto", "t"),
    l("et", "Estonian", "wpt"),
    l("fo", "Faroese", "w"),
    called(l("fil", "Filipino", ""), Some("tl"), Some("Filipino")),
    l("fi", "Finnish", "wpt"),
    l("fr", "French", "wpt"),
    l("gl", "Galician", "wt"),
    l("ka", "Georgian", "wt"),
    l("de", "German", "wpt"),
    l("el", "Greek", "wpt"),
    l("gu", "Gujarati", "wt"),
    l("ht", "Haitian Creole", "wt"),
    l("ha", "Hausa", "w"),
    l("haw", "Hawaiian", "w"),
    l("he", "Hebrew", "wt"),
    l("hi", "Hindi", "wt"),
    l("hu", "Hungarian", "wpt"),
    l("is", "Icelandic", "wt"),
    l("id", "Indonesian", "wt"),
    l("ga", "Irish", "t"),
    l("it", "Italian", "wpt"),
    l("ja", "Japanese", "wt"),
    called(l("jv", "Javanese", ""), Some("jw"), Some("Javanese")),
    l("kn", "Kannada", "wt"),
    called(l("kk", "Kazakh", ""), Some("kk"), Some("Cyrillic Kazakh")),
    l("km", "Khmer", "wt"),
    l("ko", "Korean", "wt"),
    l("ku", "Kurdish", "t"),
    l("ky", "Kyrgyz", "t"),
    l("lo", "Lao", "wt"),
    l("la", "Latin", "w"),
    l("lv", "Latvian", "wpt"),
    l("ln", "Lingala", "w"),
    l("lt", "Lithuanian", "wpt"),
    l("lb", "Luxembourgish", "wt"),
    l("mk", "Macedonian", "wt"),
    l("mg", "Malagasy", "wt"),
    l("ms", "Malay", "wt"),
    l("ml", "Malayalam", "wt"),
    l("mt", "Maltese", "wpt"),
    l("mi", "Maori", "w"),
    l("mr", "Marathi", "wt"),
    called(l("mn", "Mongolian", ""), Some("mn"), Some("Cyrillic Mongolian")),
    l("ne", "Nepali", "wt"),
    l("no", "Norwegian", "wt"),
    called(l("nn", "Norwegian Nynorsk", ""), Some("nn"), Some("Norwegian Nynorsk")),
    l("oc", "Occitan", "w"),
    l("or", "Odia", "t"),
    l("ps", "Pashto", "wt"),
    l("fa", "Persian", "wt"),
    l("pl", "Polish", "wpt"),
    l("pt", "Portuguese", "wpt"),
    l("pa", "Punjabi", "wt"),
    l("ro", "Romanian", "wpt"),
    l("ru", "Russian", "wpt"),
    l("sa", "Sanskrit", "wt"),
    l("gd", "Scottish Gaelic", "t"),
    l("sr", "Serbian", "wt"),
    l("sn", "Shona", "w"),
    l("sd", "Sindhi", "wt"),
    l("si", "Sinhala", "wt"),
    l("sk", "Slovak", "wpt"),
    l("sl", "Slovenian", "wpt"),
    l("so", "Somali", "wt"),
    l("es", "Spanish", "wpt"),
    l("su", "Sundanese", "wt"),
    l("sw", "Swahili", "wt"),
    l("sv", "Swedish", "wpt"),
    l("tg", "Tajik", "wt"),
    l("ta", "Tamil", "wt"),
    l("tt", "Tatar", "wt"),
    l("te", "Telugu", "wt"),
    l("th", "Thai", "wt"),
    l("bo", "Tibetan", "wt"),
    l("tr", "Turkish", "wt"),
    l("tk", "Turkmen", "wt"),
    l("uk", "Ukrainian", "wpt"),
    l("ur", "Urdu", "wt"),
    l("ug", "Uyghur", "t"),
    l("uz", "Uzbek", "wt"),
    l("vi", "Vietnamese", "wt"),
    l("war", "Waray", "t"),
    l("cy", "Welsh", "wt"),
    l("yi", "Yiddish", "wt"),
    l("yo", "Yoruba", "w"),
];

pub fn find(code: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|l| l.code == code)
}

/// From what a film says about its tracks, which is mostly in three letters.
pub fn from_tag(tag: &str) -> Option<&'static Language> {
    let tag = tag.trim().to_lowercase();
    let short = match tag.as_str() {
        "alb" | "sqi" => "sq",
        "ara" => "ar",
        "arm" | "hye" => "hy",
        "baq" | "eus" => "eu",
        "ben" => "bn",
        "bul" => "bg",
        "bur" | "mya" => "my",
        "cat" => "ca",
        "chi" | "zho" | "cmn" | "zh-cn" | "zh-hans" => "zh",
        "zh-tw" | "zh-hant" | "zh-hk" => "zh-TW",
        "cze" | "ces" => "cs",
        "dan" => "da",
        "dut" | "nld" => "nl",
        "eng" => "en",
        "est" => "et",
        "fin" => "fi",
        "fre" | "fra" => "fr",
        "geo" | "kat" => "ka",
        "ger" | "deu" => "de",
        "glg" => "gl",
        "gre" | "ell" => "el",
        "heb" | "iw" => "he",
        "hin" => "hi",
        "hrv" => "hr",
        "hun" => "hu",
        "ice" | "isl" => "is",
        "ind" | "in" => "id",
        "ita" => "it",
        "jpn" => "ja",
        "kan" => "kn",
        "kaz" => "kk",
        "khm" => "km",
        "kor" => "ko",
        "lav" => "lv",
        "lit" => "lt",
        "mac" | "mkd" => "mk",
        "mal" => "ml",
        "mar" => "mr",
        "may" | "msa" => "ms",
        "nob" | "nor" | "nb" => "no",
        "nno" => "nn",
        "per" | "fas" => "fa",
        "pol" => "pl",
        "por" => "pt",
        "rum" | "ron" => "ro",
        "rus" => "ru",
        "slo" | "slk" => "sk",
        "slv" => "sl",
        "spa" => "es",
        "srp" => "sr",
        "swe" => "sv",
        "tam" => "ta",
        "tel" => "te",
        "tgl" | "tl" => "fil",
        "tha" => "th",
        "tur" => "tr",
        "ukr" => "uk",
        "urd" => "ur",
        "vie" => "vi",
        "jw" => "jv",
        other => other,
    };
    find(short).or_else(|| find(short.split(['-', '_']).next()?))
}

/// Parakeet doesn't say which language it heard, so this looks at the words.
pub fn guess(text: &str) -> Option<&'static Language> {
    let found = whatlang::detect(text)?;
    from_tag(found.lang().code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_is_there_once_and_can_be_found() {
        for language in LANGUAGES {
            assert_eq!(LANGUAGES.iter().filter(|l| l.code == language.code).count(), 1, "{}", language.code);
            assert_eq!(from_tag(language.code).unwrap().code, language.code);
            assert!(
                language.whisper.is_some() || language.translate.is_some(),
                "{} is known by nothing",
                language.name
            );
        }
    }

    #[test]
    fn counts_match_the_models() {
        assert_eq!(LANGUAGES.iter().filter(|l| l.parakeet.is_some()).count(), 25);
        assert!(LANGUAGES.iter().filter(|l| l.whisper.is_some()).count() >= 95);
    }

    #[test]
    fn films_name_languages_in_their_own_way() {
        assert_eq!(from_tag("fre").unwrap().code, "fr");
        assert_eq!(from_tag("deu").unwrap().code, "de");
        assert_eq!(from_tag("pt-BR").unwrap().code, "pt");
        assert_eq!(from_tag("zh-Hant").unwrap().code, "zh-TW");
        assert!(from_tag("und").is_none());
    }

    #[test]
    fn guesses_from_words() {
        let text = "Je ne sais pas ce que tu veux dire, mais nous devons partir maintenant avant qu'il ne revienne.";
        assert_eq!(guess(text).unwrap().code, "fr");
    }
}
