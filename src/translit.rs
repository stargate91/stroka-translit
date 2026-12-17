#[derive(Clone, Copy)]
struct SuffixRule {
    prefix: &'static str,
    out: &'static str,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveTranslitResult {
    pub value: String,
    pub cursor_chars: usize,
}

pub const STRESS_MARK: char = '\u{0301}';
pub const STRESS_MARK_STR: &str = "\u{0301}";

/// Returns `true` for Russian Cyrillic vowels that take an acute stress mark (excluding `ё`/`Ё`).
#[must_use]
pub const fn is_stressable_cyrillic_vowel(ch: char) -> bool {
    matches!(
        ch,
        'а' | 'е'
            | 'и'
            | 'о'
            | 'у'
            | 'ы'
            | 'э'
            | 'ю'
            | 'я'
            | 'А'
            | 'Е'
            | 'И'
            | 'О'
            | 'У'
            | 'Ы'
            | 'Э'
            | 'Ю'
            | 'Я'
    )
}

#[derive(Clone, Copy)]
pub struct MappingHint {
    pub lat: &'static str,
    pub cyr: &'static str,
}

pub const MAPPING_HINTS: &[MappingHint] = &[
    MappingHint {
        lat: "jo / yo / ö",
        cyr: "ё",
    },
    MappingHint {
        lat: "zh",
        cyr: "ж",
    },
    MappingHint {
        lat: "h / x",
        cyr: "х",
    },
    MappingHint {
        lat: "c", cyr: "ц"
    },
    MappingHint {
        lat: "ch",
        cyr: "ч",
    },
    MappingHint {
        lat: "sh",
        cyr: "ш",
    },
    MappingHint {
        lat: "shh / w",
        cyr: "щ",
    },
    MappingHint {
        lat: "# / tvz",
        cyr: "ъ",
    },
    MappingHint {
        lat: "##",
        cyr: "Ъ",
    },
    MappingHint {
        lat: "y", cyr: "ы"
    },
    MappingHint {
        lat: "' / mjz",
        cyr: "ь",
    },
    MappingHint {
        lat: "''",
        cyr: "Ь",
    },
    MappingHint {
        lat: "je / ä",
        cyr: "э",
    },
    MappingHint {
        lat: "ju / yu / ü",
        cyr: "ю",
    },
    MappingHint {
        lat: "ja / ya / q",
        cyr: "я",
    },
    MappingHint {
        lat: "^",
        cyr: STRESS_MARK_STR,
    },
];

#[allow(clippy::too_many_lines)]
fn suffix_rules_for(ch: char) -> Option<&'static [SuffixRule]> {
    const A_LOWER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "й+",
            out: "йа",
        },
        SuffixRule {
            prefix: "ы+",
            out: "ыа",
        },
        SuffixRule {
            prefix: "Й+",
            out: "Йа",
        },
        SuffixRule {
            prefix: "Ы+",
            out: "Ыа",
        },
        SuffixRule {
            prefix: "й",
            out: "я",
        },
        SuffixRule {
            prefix: "ы",
            out: "я",
        },
        SuffixRule {
            prefix: "Й",
            out: "Я",
        },
        SuffixRule {
            prefix: "Ы",
            out: "Я",
        },
        SuffixRule {
            prefix: "",
            out: "а",
        },
    ];
    const A_UPPER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "Й+",
            out: "ЙА",
        },
        SuffixRule {
            prefix: "Ы+",
            out: "ЫА",
        },
        SuffixRule {
            prefix: "Й",
            out: "Я",
        },
        SuffixRule {
            prefix: "Ы",
            out: "Я",
        },
        SuffixRule {
            prefix: "",
            out: "А",
        },
    ];
    const E_LOWER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "й+",
            out: "йе",
        },
        SuffixRule {
            prefix: "Й+",
            out: "Йе",
        },
        SuffixRule {
            prefix: "й",
            out: "э",
        },
        SuffixRule {
            prefix: "Й",
            out: "Э",
        },
        SuffixRule {
            prefix: "",
            out: "е",
        },
    ];
    const E_UPPER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "Й+",
            out: "ЙЕ",
        },
        SuffixRule {
            prefix: "Й",
            out: "Э",
        },
        SuffixRule {
            prefix: "",
            out: "Е",
        },
    ];
    const O_LOWER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "й+",
            out: "йо",
        },
        SuffixRule {
            prefix: "ы+",
            out: "ыо",
        },
        SuffixRule {
            prefix: "Й+",
            out: "Йо",
        },
        SuffixRule {
            prefix: "Ы+",
            out: "Ыо",
        },
        SuffixRule {
            prefix: "й",
            out: "ё",
        },
        SuffixRule {
            prefix: "ы",
            out: "ё",
        },
        SuffixRule {
            prefix: "Й",
            out: "Ё",
        },
        SuffixRule {
            prefix: "Ы",
            out: "Ё",
        },
        SuffixRule {
            prefix: "",
            out: "о",
        },
    ];
    const O_UPPER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "Й+",
            out: "ЙО",
        },
        SuffixRule {
            prefix: "Ы+",
            out: "ЫО",
        },
        SuffixRule {
            prefix: "Й",
            out: "Ё",
        },
        SuffixRule {
            prefix: "Ы",
            out: "Ё",
        },
        SuffixRule {
            prefix: "",
            out: "О",
        },
    ];
    const H_LOWER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "сх+",
            out: "схх",
        },
        SuffixRule {
            prefix: "Сх+",
            out: "Схх",
        },
        SuffixRule {
            prefix: "сх",
            out: "щ",
        },
        SuffixRule {
            prefix: "Сх",
            out: "Щ",
        },
        SuffixRule {
            prefix: "з+",
            out: "зх",
        },
        SuffixRule {
            prefix: "ц+",
            out: "цх",
        },
        SuffixRule {
            prefix: "с+",
            out: "сх",
        },
        SuffixRule {
            prefix: "ш+",
            out: "шх",
        },
        SuffixRule {
            prefix: "З+",
            out: "Зх",
        },
        SuffixRule {
            prefix: "Ц+",
            out: "Цх",
        },
        SuffixRule {
            prefix: "С+",
            out: "Сх",
        },
        SuffixRule {
            prefix: "Ш+",
            out: "Шх",
        },
        SuffixRule {
            prefix: "з",
            out: "ж",
        },
        SuffixRule {
            prefix: "ц",
            out: "ч",
        },
        SuffixRule {
            prefix: "с",
            out: "ш",
        },
        SuffixRule {
            prefix: "ш",
            out: "щ",
        },
        SuffixRule {
            prefix: "З",
            out: "Ж",
        },
        SuffixRule {
            prefix: "Ц",
            out: "Ч",
        },
        SuffixRule {
            prefix: "С",
            out: "Ш",
        },
        SuffixRule {
            prefix: "Ш",
            out: "Щ",
        },
        SuffixRule {
            prefix: "",
            out: "х",
        },
    ];
    const H_UPPER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "СХ+",
            out: "СХХ",
        },
        SuffixRule {
            prefix: "СХ",
            out: "Щ",
        },
        SuffixRule {
            prefix: "З+",
            out: "ЗХ",
        },
        SuffixRule {
            prefix: "Ц+",
            out: "ЦХ",
        },
        SuffixRule {
            prefix: "С+",
            out: "СХ",
        },
        SuffixRule {
            prefix: "Ш+",
            out: "ШХ",
        },
        SuffixRule {
            prefix: "З",
            out: "Ж",
        },
        SuffixRule {
            prefix: "Ц",
            out: "Ч",
        },
        SuffixRule {
            prefix: "С",
            out: "Ш",
        },
        SuffixRule {
            prefix: "Ш",
            out: "Щ",
        },
        SuffixRule {
            prefix: "",
            out: "Х",
        },
    ];
    const Z_LOWER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "тв+",
            out: "твз",
        },
        SuffixRule {
            prefix: "мй+",
            out: "мйз",
        },
        SuffixRule {
            prefix: "Тв+",
            out: "Твз",
        },
        SuffixRule {
            prefix: "Мй+",
            out: "Мйз",
        },
        SuffixRule {
            prefix: "тв",
            out: "ъ",
        },
        SuffixRule {
            prefix: "мй",
            out: "ь",
        },
        SuffixRule {
            prefix: "Тв",
            out: "Ъ",
        },
        SuffixRule {
            prefix: "Мй",
            out: "Ь",
        },
        SuffixRule {
            prefix: "",
            out: "з",
        },
    ];
    const Z_UPPER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "ТВ+",
            out: "ТВЗ",
        },
        SuffixRule {
            prefix: "МЙ+",
            out: "МЙЗ",
        },
        SuffixRule {
            prefix: "ТВ",
            out: "Ъ",
        },
        SuffixRule {
            prefix: "МЙ",
            out: "Ь",
        },
        SuffixRule {
            prefix: "",
            out: "З",
        },
    ];
    const U_LOWER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "й+",
            out: "йу",
        },
        SuffixRule {
            prefix: "ы+",
            out: "ыу",
        },
        SuffixRule {
            prefix: "Й+",
            out: "Йу",
        },
        SuffixRule {
            prefix: "Ы+",
            out: "Ыу",
        },
        SuffixRule {
            prefix: "й",
            out: "ю",
        },
        SuffixRule {
            prefix: "ы",
            out: "ю",
        },
        SuffixRule {
            prefix: "Й",
            out: "Ю",
        },
        SuffixRule {
            prefix: "Ы",
            out: "Ю",
        },
        SuffixRule {
            prefix: "",
            out: "у",
        },
    ];
    const U_UPPER: &[SuffixRule] = &[
        SuffixRule {
            prefix: "Й+",
            out: "ЙУ",
        },
        SuffixRule {
            prefix: "Ы+",
            out: "ЫУ",
        },
        SuffixRule {
            prefix: "Й",
            out: "Ю",
        },
        SuffixRule {
            prefix: "Ы",
            out: "Ю",
        },
        SuffixRule {
            prefix: "",
            out: "У",
        },
    ];
    const HASH: &[SuffixRule] = &[
        SuffixRule {
            prefix: "ъ+",
            out: "ъъ",
        },
        SuffixRule {
            prefix: "ъ",
            out: "Ъ",
        },
        SuffixRule {
            prefix: "",
            out: "ъ",
        },
    ];
    const APOSTROPHE: &[SuffixRule] = &[
        SuffixRule {
            prefix: "ь+",
            out: "ьь",
        },
        SuffixRule {
            prefix: "ь",
            out: "Ь",
        },
        SuffixRule {
            prefix: "",
            out: "ь",
        },
    ];
    const ONE_B: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "б",
    }];
    const ONE_BU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Б",
    }];
    const ONE_V: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "в",
    }];
    const ONE_VU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "В",
    }];
    const ONE_G: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "г",
    }];
    const ONE_GU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Г",
    }];
    const ONE_D: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "д",
    }];
    const ONE_DU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Д",
    }];
    const ONE_YO: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "ё",
    }];
    const ONE_YOU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Ё",
    }];
    const ONE_I: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "и",
    }];
    const ONE_IU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "И",
    }];
    const ONE_J: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "й",
    }];
    const ONE_JU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Й",
    }];
    const ONE_K: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "к",
    }];
    const ONE_KU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "К",
    }];
    const ONE_L: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "л",
    }];
    const ONE_LU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Л",
    }];
    const ONE_M: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "м",
    }];
    const ONE_MU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "М",
    }];
    const ONE_N: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "н",
    }];
    const ONE_NU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Н",
    }];
    const ONE_P: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "п",
    }];
    const ONE_PU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "П",
    }];
    const ONE_R: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "р",
    }];
    const ONE_RU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Р",
    }];
    const ONE_S: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "с",
    }];
    const ONE_SU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "С",
    }];
    const ONE_T: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "т",
    }];
    const ONE_TU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Т",
    }];
    const ONE_F: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "ф",
    }];
    const ONE_FU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Ф",
    }];
    const ONE_H: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "х",
    }];
    const ONE_HU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Х",
    }];
    const ONE_C: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "ц",
    }];
    const ONE_CU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Ц",
    }];
    const ONE_SHH: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "щ",
    }];
    const ONE_SHHU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Щ",
    }];
    const ONE_Y: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "ы",
    }];
    const ONE_YU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Ы",
    }];
    const ONE_EE: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "э",
    }];
    const ONE_EEU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Э",
    }];
    const ONE_JUU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "ю",
    }];
    const ONE_JUUU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Ю",
    }];
    const ONE_JA: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "я",
    }];
    const ONE_JAU: &[SuffixRule] = &[SuffixRule {
        prefix: "",
        out: "Я",
    }];

    match ch {
        'a' => Some(A_LOWER),
        'A' => Some(A_UPPER),
        'b' => Some(ONE_B),
        'B' => Some(ONE_BU),
        'v' => Some(ONE_V),
        'V' => Some(ONE_VU),
        'g' => Some(ONE_G),
        'G' => Some(ONE_GU),
        'd' => Some(ONE_D),
        'D' => Some(ONE_DU),
        'e' => Some(E_LOWER),
        'E' => Some(E_UPPER),
        'o' => Some(O_LOWER),
        'O' => Some(O_UPPER),
        'ö' => Some(ONE_YO),
        'Ö' => Some(ONE_YOU),
        'h' => Some(H_LOWER),
        'H' => Some(H_UPPER),
        'z' => Some(Z_LOWER),
        'Z' => Some(Z_UPPER),
        'i' => Some(ONE_I),
        'I' => Some(ONE_IU),
        'j' => Some(ONE_J),
        'J' => Some(ONE_JU),
        'k' => Some(ONE_K),
        'K' => Some(ONE_KU),
        'l' => Some(ONE_L),
        'L' => Some(ONE_LU),
        'm' => Some(ONE_M),
        'M' => Some(ONE_MU),
        'n' => Some(ONE_N),
        'N' => Some(ONE_NU),
        'p' => Some(ONE_P),
        'P' => Some(ONE_PU),
        'r' => Some(ONE_R),
        'R' => Some(ONE_RU),
        's' => Some(ONE_S),
        'S' => Some(ONE_SU),
        't' => Some(ONE_T),
        'T' => Some(ONE_TU),
        'u' => Some(U_LOWER),
        'U' => Some(U_UPPER),
        'f' => Some(ONE_F),
        'F' => Some(ONE_FU),
        'x' => Some(ONE_H),
        'X' => Some(ONE_HU),
        'c' => Some(ONE_C),
        'C' => Some(ONE_CU),
        'w' => Some(ONE_SHH),
        'W' => Some(ONE_SHHU),
        '#' => Some(HASH),
        'y' => Some(ONE_Y),
        'Y' => Some(ONE_YU),
        '\'' => Some(APOSTROPHE),
        'ä' => Some(ONE_EE),
        'Ä' => Some(ONE_EEU),
        'ü' => Some(ONE_JUU),
        'Ü' => Some(ONE_JUUU),
        'q' => Some(ONE_JA),
        'Q' => Some(ONE_JAU),
        _ => None,
    }
}

fn step_char(acc: &mut String, ch: char) {
    if ch == '^' {
        let mut rev = acc.chars().rev();
        if rev.next() == Some('+') && rev.next().is_some_and(is_stressable_cyrillic_vowel) {
            acc.pop();
            acc.push('^');
        } else if acc
            .chars()
            .next_back()
            .is_some_and(is_stressable_cyrillic_vowel)
        {
            acc.push(STRESS_MARK);
        } else {
            acc.push('^');
        }
        return;
    }

    let Some(rules) = suffix_rules_for(ch) else {
        acc.push(ch);
        return;
    };
    for rule in rules {
        if rule.prefix.is_empty() {
            acc.push_str(rule.out);
            return;
        }
        if let Some(new_len) = acc.len().checked_sub(rule.prefix.len()) {
            if acc.ends_with(rule.prefix) {
                acc.truncate(new_len);
                acc.push_str(rule.out);
                return;
            }
        }
    }
    acc.push(ch);
}

/// Computes the minimal incremental replacement `(replace_back_chars, replacement)` for inserting
/// `ch` immediately after the up-to-3-character UTF-8 context `lookback`.
#[must_use]
pub fn live_char_patch(lookback: &str, ch: char) -> (usize, String) {
    let mut out = String::with_capacity(lookback.len() + 8);
    out.push_str(lookback);
    step_char(&mut out, ch);

    let lookback_chars: Vec<char> = lookback.chars().collect();
    let out_chars: Vec<char> = out.chars().collect();

    let mut shared = 0usize;
    let max_shared = lookback_chars.len().min(out_chars.len());
    while shared < max_shared && lookback_chars[shared] == out_chars[shared] {
        shared += 1;
    }

    let replace_back_chars = lookback_chars.len() - shared;
    let replacement: String = out_chars[shared..].iter().collect();
    (replace_back_chars, replacement)
}

/// Convert an entire Latin string to Cyrillic following `translit.ru` ("Osnovnoj") rules in O(N).
#[must_use]
pub fn latin_to_cyrillic(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        step_char(&mut out, ch);
    }
    out
}

fn cyr_char_to_lat(ch: char) -> Option<&'static str> {
    match ch {
        'а' => Some("a"),
        'А' => Some("A"),
        'б' => Some("b"),
        'Б' => Some("B"),
        'в' => Some("v"),
        'В' => Some("V"),
        'г' => Some("g"),
        'Г' => Some("G"),
        'д' => Some("d"),
        'Д' => Some("D"),
        'е' => Some("e"),
        'Е' => Some("E"),
        'ё' => Some("jo"),
        'Ё' => Some("Jo"),
        'ж' => Some("zh"),
        'Ж' => Some("Zh"),
        'з' => Some("z"),
        'З' => Some("Z"),
        'и' => Some("i"),
        'И' => Some("I"),
        'й' => Some("j"),
        'Й' => Some("J"),
        'к' => Some("k"),
        'К' => Some("K"),
        'л' => Some("l"),
        'Л' => Some("L"),
        'м' => Some("m"),
        'М' => Some("M"),
        'н' => Some("n"),
        'Н' => Some("N"),
        'о' => Some("o"),
        'О' => Some("O"),
        'п' => Some("p"),
        'П' => Some("P"),
        'р' => Some("r"),
        'Р' => Some("R"),
        'с' => Some("s"),
        'С' => Some("S"),
        'т' => Some("t"),
        'Т' => Some("T"),
        'у' => Some("u"),
        'У' => Some("U"),
        'ф' => Some("f"),
        'Ф' => Some("F"),
        'х' => Some("h"),
        'Х' => Some("H"),
        'ц' => Some("c"),
        'Ц' => Some("C"),
        'ч' => Some("ch"),
        'Ч' => Some("Ch"),
        'ш' => Some("sh"),
        'Ш' => Some("Sh"),
        'щ' => Some("shh"),
        'Щ' => Some("Shh"),
        'ъ' => Some("#"),
        'Ъ' => Some("##"),
        'ы' => Some("y"),
        'Ы' => Some("Y"),
        'ь' => Some("'"),
        'Ь' => Some("''"),
        'э' => Some("je"),
        'Э' => Some("Je"),
        'ю' => Some("ju"),
        'Ю' => Some("Ju"),
        'я' => Some("ja"),
        'Я' => Some("Ja"),
        STRESS_MARK => Some("^"),
        _ => None,
    }
}

/// Convert Cyrillic text back into `translit.ru` ("Osnovnoj") Latin transliteration in a single O(N) pass.
#[must_use]
pub fn cyrillic_to_latin(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for ch in input.chars() {
        if let Some(lat) = cyr_char_to_lat(ch) {
            out.push_str(lat);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Apply `translit.ru` incremental transliteration only to newly inserted chars before `cursor_chars`.
#[cfg(test)]
#[must_use]
pub fn apply_live_translit(
    prev_value: &str,
    next_value: &str,
    cursor_chars: usize,
) -> LiveTranslitResult {
    let prev_chars: Vec<char> = prev_value.chars().collect();
    let next_chars: Vec<char> = next_value.chars().collect();

    let mut prefix_len = 0;
    let max_prefix = prev_chars.len().min(next_chars.len());
    while prefix_len < max_prefix && prev_chars[prefix_len] == next_chars[prefix_len] {
        prefix_len += 1;
    }

    let mut suffix_len = 0;
    let max_suffix = (prev_chars.len() - prefix_len).min(next_chars.len() - prefix_len);
    while suffix_len < max_suffix
        && prev_chars[prev_chars.len() - 1 - suffix_len]
            == next_chars[next_chars.len() - 1 - suffix_len]
    {
        suffix_len += 1;
    }

    let inserted_end = next_chars.len() - suffix_len;
    if prefix_len >= inserted_end || cursor_chars < prefix_len {
        return LiveTranslitResult {
            value: next_value.to_string(),
            cursor_chars,
        };
    }

    let lookback_start = prefix_len.saturating_sub(3);
    let mut tail: String = next_chars[lookback_start..prefix_len].iter().collect();
    for &ch in &next_chars[prefix_len..inserted_end] {
        step_char(&mut tail, ch);
    }

    let mut final_value: String = next_chars[..lookback_start].iter().collect();
    let tail_chars = tail.chars().count();
    final_value.push_str(&tail);
    final_value.extend(&next_chars[inserted_end..]);

    LiveTranslitResult {
        value: final_value,
        cursor_chars: lookback_start + tail_chars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn type_sequence(seq: &str) -> String {
        let mut value = String::new();
        let mut cursor_chars = 0;
        for ch in seq.chars() {
            let mut chars: Vec<char> = value.chars().collect();
            chars.insert(cursor_chars, ch);
            let next_value: String = chars.into_iter().collect();
            let res = apply_live_translit(&value, &next_value, cursor_chars + 1);
            value = res.value;
            cursor_chars = res.cursor_chars;
        }
        value
    }

    #[test]
    fn converts_full_words_live_character_by_character() {
        assert_eq!(type_sequence("privet"), "привет");
        assert_eq!(type_sequence("spasibo"), "спасибо");
        assert_eq!(type_sequence("horosho"), "хорошо");
        assert_eq!(type_sequence("zhizn'"), "жизнь");
        assert_eq!(type_sequence("borshh"), "борщ");
        assert_eq!(type_sequence("ja ljublju"), "я люблю");
        assert_eq!(type_sequence("jozhik"), "ёжик");
        assert_eq!(type_sequence("pod#ezd"), "подъезд");
        assert_eq!(type_sequence("podtvzezd"), "подъезд");
        assert_eq!(type_sequence("ex eh ye"), "ех ех ые");
        assert_eq!(type_sequence("ä ö ü q w"), "э ё ю я щ");
    }

    #[test]
    fn supports_signs_doubled_uppercase_and_plus_escape() {
        assert_eq!(type_sequence("mjz '' ##"), "ь Ь Ъ");
        assert_eq!(type_sequence("j+o s+h"), "йо сх");
    }

    #[test]
    fn preserves_uppercase_and_title_case() {
        assert_eq!(type_sequence("Privet"), "Привет");
        assert_eq!(type_sequence("Zdravstvuj"), "Здравствуй");
        assert_eq!(type_sequence("Shhuka"), "Щука");
        assert_eq!(type_sequence("SHH"), "Щ");
        assert_eq!(type_sequence("Ja"), "Я");
        assert_eq!(type_sequence("Tvz Mjz"), "Ъ Ь");
    }

    #[test]
    fn supports_mid_text_insertion_with_accurate_char_cursor() {
        let res = apply_live_translit("приет", "приvет", 4);
        assert_eq!(res.value, "привет");
        assert_eq!(res.cursor_chars, 4);

        let res2 = apply_live_translit("смир", "сhмир", 2);
        assert_eq!(res2.value, "шмир");
        assert_eq!(res2.cursor_chars, 1);
    }

    #[test]
    fn handles_deletions_without_modifying_text() {
        let res = apply_live_translit("привет", "приве", 5);
        assert_eq!(res.value, "приве");
        assert_eq!(res.cursor_chars, 5);
    }

    #[test]
    fn live_char_patch_matches_full_live_translit() {
        for seq in ["privet", "borshh", "podtvzezd", "j+o s+h", "zhizn'"] {
            let mut acc = String::new();
            for ch in seq.chars() {
                let lookback_start = acc.char_indices().rev().nth(2).map_or(0, |(idx, _)| idx);
                let (replace_back, replacement) = live_char_patch(&acc[lookback_start..], ch);
                let cut_start = if replace_back == 0 {
                    acc.len()
                } else {
                    acc.char_indices()
                        .rev()
                        .nth(replace_back - 1)
                        .map_or(0, |(idx, _)| idx)
                };
                acc.replace_range(cut_start.., &replacement);
            }
            assert_eq!(acc, type_sequence(seq));
        }
    }

    #[test]
    fn converts_batch_with_lossless_round_trip_parity() {
        let cyr = "Съешь ещё этих мягких французских булок! ЪЬЭЮЯЁЩ";
        let lat = cyrillic_to_latin(cyr);
        assert_eq!(
            lat,
            "S#esh' eshhjo jetih mjagkih francuzskih bulok! ##''JeJuJaJoShh"
        );
        assert_eq!(latin_to_cyrillic(&lat), cyr);
        assert_eq!(latin_to_cyrillic("w q x ex eh"), "щ я х ех ех");
    }

    #[test]
    fn supports_stress_mark_on_vowels_except_yo() {
        assert_eq!(type_sequence("prive^t"), "приве\u{0301}т");
        assert_eq!(
            type_sequence("za^mok zamo^k"),
            "за\u{0301}мок замо\u{0301}к"
        );
        assert_eq!(
            type_sequence("ja^ ju^ je^ y^"),
            "я\u{0301} ю\u{0301} э\u{0301} ы\u{0301}"
        );
        assert_eq!(type_sequence("A^ E^ I^ O^ U^ Y^ Je^ Ju^ Ja^"), "А\u{0301} Е\u{0301} И\u{0301} О\u{0301} У\u{0301} Ы\u{0301} Э\u{0301} Ю\u{0301} Я\u{0301}");
        // ё / Ё and non-vowels never receive combining acute
        assert_eq!(type_sequence("jo^ Jo^ ö^"), "ё^ Ё^ ё^");
        assert_eq!(type_sequence("t^ a+^ ^ ^^"), "т^ а^ ^ ^^");
        assert_eq!(type_sequence("a^^"), "а\u{0301}^");

        // live_char_patch matches full transliteration
        let (back, rep) = live_char_patch("приве", '^');
        assert_eq!((back, rep.as_str()), (0, "\u{0301}"));
        let (back_esc, rep_esc) = live_char_patch("а+", '^');
        assert_eq!((back_esc, rep_esc.as_str()), (1, "^"));

        // Lossless round-trip with stress marks
        let stressed = "За\u{0301}мок и замо\u{0301}к, я\u{0301}блоко, ещё";
        let lat = cyrillic_to_latin(stressed);
        assert_eq!(lat, "Za^mok i zamo^k, ja^bloko, eshhjo");
        assert_eq!(latin_to_cyrillic(&lat), stressed);
    }
}
