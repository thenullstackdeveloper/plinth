//! What Plinth writes of its own in an imported template: the buttons of the
//! sidebar, and the name of a folder that has none. They are the contents of
//! a template, as its author would write them, and not what Plinth says.

use super::yaml::TextYaml;

/// A text in each language Plinth speaks, English first.
pub type Word = &'static [(&'static str, &'static str)];

pub const BACK: Word = &[
    ("en", "Back"),
    ("es", "Atrás"),
    ("pt-BR", "Voltar"),
    ("fr", "Retour"),
    ("de", "Zurück"),
    ("pl", "Wstecz"),
    ("ru", "Назад"),
    ("zh-Hans", "返回"),
    ("ja", "戻る"),
    ("ko", "뒤로"),
];
pub const HOME: Word = &[
    ("en", "Home"),
    ("es", "Inicio"),
    ("pt-BR", "Início"),
    ("fr", "Accueil"),
    ("de", "Startseite"),
    ("pl", "Start"),
    ("ru", "Домой"),
    ("zh-Hans", "主页"),
    ("ja", "ホーム"),
    ("ko", "홈"),
];
pub const LOCK: Word = &[
    ("en", "Lock"),
    ("es", "Bloquear"),
    ("pt-BR", "Bloquear"),
    ("fr", "Verrou"),
    ("de", "Sperren"),
    ("pl", "Blokada"),
    ("ru", "Блокировка"),
    ("zh-Hans", "锁定"),
    ("ja", "ロック"),
    ("ko", "잠금"),
];
pub const MOUSE: Word = &[
    ("en", "Mouse"),
    ("es", "Ratón"),
    ("pt-BR", "Mouse"),
    ("fr", "Souris"),
    ("de", "Maus"),
    ("pl", "Mysz"),
    ("ru", "Мышь"),
    ("zh-Hans", "鼠标"),
    ("ja", "マウス"),
    ("ko", "마우스"),
];
pub const QUIT: Word = &[
    ("en", "Quit"),
    ("es", "Salir"),
    ("pt-BR", "Sair"),
    ("fr", "Quitter"),
    ("de", "Beenden"),
    ("pl", "Wyjdź"),
    ("ru", "Выход"),
    ("zh-Hans", "退出"),
    ("ja", "終了"),
    ("ko", "종료"),
];

/// The name of the folder `{n}`.
const FOLDER: Word = &[
    ("en", "Folder {n}"),
    ("es", "Carpeta {n}"),
    ("pt-BR", "Pasta {n}"),
    ("fr", "Dossier {n}"),
    ("de", "Ordner {n}"),
    ("pl", "Folder {n}"),
    ("ru", "Папка {n}"),
    ("zh-Hans", "文件夹 {n}"),
    ("ja", "フォルダー {n}"),
    ("ko", "폴더 {n}"),
];

/// `word` as a template writes it.
pub fn text(word: Word) -> TextYaml {
    TextYaml::ByLanguage(
        word.iter()
            .map(|&(language, text)| (language, text.to_string()))
            .collect(),
    )
}

/// The name of the folder `number`, which has none of its own.
pub fn folder(number: usize) -> TextYaml {
    TextYaml::ByLanguage(
        FOLDER
            .iter()
            .map(|&(language, text)| (language, text.replace("{n}", &number.to_string())))
            .collect(),
    )
}
