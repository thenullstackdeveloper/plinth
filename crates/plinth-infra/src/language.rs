//! The languages of the user interface, in the order the user prefers them,
//! as the system names them: on Windows, `GetUserPreferredUILanguages` with
//! `MUI_LANGUAGE_NAME` (`es-ES`, `en-US`); elsewhere, the `LANG` variable
//! (`es_ES.UTF-8` is `es-ES`). They are read once, when Plinth starts.

/// The languages of the user interface, the one the user prefers first. None
/// when the system says none, or cannot be read.
#[cfg(target_os = "windows")]
pub fn ui_languages() -> Vec<String> {
    windows_ui::preferred()
}

/// The languages of the user interface, the one the user prefers first: the
/// one the `LANG` variable names, or none.
#[cfg(not(target_os = "windows"))]
pub fn ui_languages() -> Vec<String> {
    languages_from_lang(std::env::var("LANG").ok().as_deref())
}

/// The language a `LANG` value names, as the system writes it: `es_ES.UTF-8`
/// is `es-ES`, without its encoding or its modifier. `C`, `POSIX`, an empty
/// value or none name no language.
pub fn languages_from_lang(lang: Option<&str>) -> Vec<String> {
    let Some(lang) = lang else {
        return Vec::new();
    };
    let name = lang.split(['.', '@']).next().unwrap_or_default();
    if matches!(name, "" | "C" | "POSIX") {
        return Vec::new();
    }
    vec![name.replace('_', "-")]
}

#[cfg(target_os = "windows")]
mod windows_ui {
    use windows::core::PWSTR;
    use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

    /// The names `GetUserPreferredUILanguages` gives, in order. Any failure
    /// gives none.
    pub(super) fn preferred() -> Vec<String> {
        let mut count = 0u32;
        let mut len = 0u32;
        // SAFETY: with no buffer, the call only writes the count and the
        // length the buffer needs, in characters, to the two places given.
        let sized =
            unsafe { GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len) };
        if sized.is_err() || len == 0 {
            return Vec::new();
        }
        let Ok(size) = usize::try_from(len) else {
            return Vec::new();
        };
        let mut buffer = vec![0u16; size];
        // SAFETY: `buffer` holds `len` characters, the length the call
        // asked for, and lives until it returns.
        let read = unsafe {
            GetUserPreferredUILanguages(
                MUI_LANGUAGE_NAME,
                &mut count,
                Some(PWSTR(buffer.as_mut_ptr())),
                &mut len,
            )
        };
        if read.is_err() {
            return Vec::new();
        }
        names(&buffer)
    }

    /// The names of a list of nul-ended names that ends with an empty one.
    fn names(buffer: &[u16]) -> Vec<String> {
        buffer
            .split(|&unit| unit == 0)
            .take_while(|name| !name.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_double_nul_list_gives_its_names() {
            let buffer: Vec<u16> = "es-ES\0en-US\0\0".encode_utf16().collect();
            assert_eq!(names(&buffer), vec!["es-ES", "en-US"]);
            assert!(names(&[0, 0]).is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn languages_from_lang() {
        assert_eq!(
            super::languages_from_lang(Some("es_ES.UTF-8")),
            vec!["es-ES"]
        );
        assert_eq!(super::languages_from_lang(Some("pt_BR")), vec!["pt-BR"]);
        assert_eq!(
            super::languages_from_lang(Some("ca_ES@valencia")),
            vec!["ca-ES"]
        );
        assert_eq!(super::languages_from_lang(Some("en")), vec!["en"]);
        for lang in [Some("C"), Some("C.UTF-8"), Some("POSIX"), Some(""), None] {
            assert!(super::languages_from_lang(lang).is_empty(), "{lang:?}");
        }
    }
}
