//! The widgets, each in its folder `plugins/<name>/`: its card
//! (`plugin.json`), its brain (`brain.wasm`), which only runs in a cage, and its
//! looks.

pub mod look_svg;
pub mod manifest;
pub mod settings;
#[cfg(test)]
mod testing;
pub mod wasm;

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use plinth_application::{Stopped, WidgetCard, WidgetError, Widgets};
use plinth_domain::{WidgetAnswer, WidgetAsk, WidgetName, Word};

pub use look_svg::{check_look, LookProblem};
use manifest::{CardProblem, Manifest, MAX_CARD};
pub use wasm::QUESTION_FUEL;
use wasm::{Brain, BrainProblem, MAX_BRAIN};

/// The failures in a row that stop a widget.
const MOST_FAILURES: u32 = 3;

/// The widgets whose brains are WebAssembly.
#[derive(Debug, Default)]
pub struct WasmWidgets {
    all: BTreeMap<WidgetName, Plugin>,
}

/// One of them, whole: its brain is prepared and its looks are checked.
#[derive(Debug)]
struct Plugin {
    card: Arc<WidgetCard>,
    brain: Brain,
    looks: BTreeMap<Word, Arc<str>>,
    /// How many questions in a row it has failed, in all the panels.
    failures: Mutex<u32>,
}

/// Why a folder is not used, for the log.
#[derive(Debug, thiserror::Error)]
enum PluginProblem {
    #[error("`{file}` could not be read: {why}")]
    Unread { file: String, why: String },
    #[error("`{file}` weighs more than {most} bytes")]
    TooLarge { file: String, most: usize },
    #[error("its card is refused: {}", .0.0)]
    Card(CardProblem),
    #[error("its card says it is `{0}`")]
    AnotherName(String),
    #[error("its brain is refused: {0:?}")]
    Brain(BrainProblem),
    #[error("its look `{look}` is refused: {why:?}")]
    Look { look: String, why: LookProblem },
}

impl WasmWidgets {
    /// Those Plinth comes with: the folders of `plugins/` in `resources`, each
    /// prepared once, here. One that cannot be used is left out, and the log says
    /// why.
    pub fn builtin(resources: &Path) -> Self {
        let folder = resources.join("plugins");
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(e) => {
                eprintln!("plinth: could not read `{}`: {e}", folder.display());
                return Self::default();
            }
        };
        let mut all = BTreeMap::new();
        for entry in entries.flatten() {
            let named = entry.file_name();
            // Anything else there is not a widget: where Plinth is built, so is
            // what compiles the brains.
            let Some(name) = named.to_str().and_then(WidgetName::new) else {
                continue;
            };
            if !entry.path().join("plugin.json").is_file() {
                continue;
            }
            match Plugin::read(&entry.path(), &name) {
                Ok(plugin) => {
                    all.insert(name, plugin);
                }
                Err(why) => eprintln!("plinth: the widget `{}` is not used: {why}", name.as_str()),
            }
        }
        Self { all }
    }
}

impl Plugin {
    /// The one in `folder`, which is called `name`.
    fn read(folder: &Path, name: &WidgetName) -> Result<Self, PluginProblem> {
        let card = text_of(folder, "plugin.json", MAX_CARD)?;
        let Manifest { card, brain, looks } = manifest::read(&card).map_err(PluginProblem::Card)?;
        if card.name != *name {
            return Err(PluginProblem::AnotherName(card.name.as_str().to_string()));
        }
        let brain = Brain::load(&bytes_of(folder, &brain, MAX_BRAIN)?);
        let brain = brain.map_err(PluginProblem::Brain)?;
        let looks = looks
            .into_iter()
            .map(|(look, file)| {
                let svg = text_of(folder, &file, look_svg::MAX_LOOK)?;
                check_look(&svg).map_err(|why| PluginProblem::Look {
                    look: look.as_str().to_string(),
                    why,
                })?;
                Ok((look, Arc::from(svg)))
            })
            .collect::<Result<_, PluginProblem>>()?;
        Ok(Self {
            card: Arc::new(card),
            brain,
            looks,
            failures: Mutex::default(),
        })
    }
}

/// The bytes of `file` of `folder`, `most` of them at the most: no more than that
/// is ever read.
fn bytes_of(folder: &Path, file: &str, most: usize) -> Result<Vec<u8>, PluginProblem> {
    let unread = |why: std::io::Error| PluginProblem::Unread {
        file: file.to_string(),
        why: why.to_string(),
    };
    let open = std::fs::File::open(folder.join(file)).map_err(unread)?;
    let mut bytes = Vec::new();
    open.take(most as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(unread)?;
    if bytes.len() > most {
        return Err(PluginProblem::TooLarge {
            file: file.to_string(),
            most,
        });
    }
    Ok(bytes)
}

/// The same, as a text.
fn text_of(folder: &Path, file: &str, most: usize) -> Result<String, PluginProblem> {
    String::from_utf8(bytes_of(folder, file, most)?).map_err(|e| PluginProblem::Unread {
        file: file.to_string(),
        why: e.to_string(),
    })
}

/// `text` without what would not be seen or would turn what is around it: the
/// control characters, those that change the direction, and those with no width.
pub(crate) fn plain_text(text: &str) -> String {
    let is_hidden = |one: char| {
        one.is_control()
            || matches!(
                one,
                '\u{ad}'
                    | '\u{61c}'
                    | '\u{200b}'..='\u{200f}'
                    | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'
                    | '\u{2066}'..='\u{2069}'
                    | '\u{feff}'
                    | '\u{e0000}'..='\u{e007f}'
            )
    };
    text.chars().filter(|one| !is_hidden(*one)).collect()
}

impl Widgets for WasmWidgets {
    fn cards(&self) -> Vec<Arc<WidgetCard>> {
        let all = self.all.values();
        all.map(|plugin| Arc::clone(&plugin.card)).collect()
    }

    fn card(&self, name: &WidgetName) -> Option<Arc<WidgetCard>> {
        Some(Arc::clone(&self.all.get(name)?.card))
    }

    fn ask(&self, ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError> {
        let plugin = self.all.get(&ask.name).ok_or(WidgetError::Unknown)?;
        plugin.brain.ask(ask)
    }

    fn look(&self, name: &WidgetName, look: &Word) -> Option<Arc<str>> {
        self.all.get(name)?.looks.get(look).cloned()
    }

    fn settle(&self, name: &WidgetName, result: Result<(), &WidgetError>) -> Option<Stopped> {
        let plugin = self.all.get(name)?;
        let mut failures = plugin
            .failures
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let why = match result {
            Ok(()) => {
                *failures = 0;
                return None;
            }
            // Nobody asked its brain anything.
            Err(WidgetError::Off | WidgetError::Unknown) => return None,
            Err(why) => why,
        };
        *failures = failures.saturating_add(1);
        if *failures != MOST_FAILURES {
            return None;
        }
        eprintln!(
            "plinth: the widget `{}` has failed {MOST_FAILURES} times in a row: {why:?}",
            name.as_str()
        );
        Some(Stopped { why: why.clone() })
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{the_ask, Folder, Wasm, CARD, LOOK};
    use super::*;
    use plinth_domain::testing::word;
    use plinth_domain::Level;

    fn meter() -> WidgetName {
        WidgetName::new("performance-meter").unwrap()
    }

    #[test]
    fn a_widget_is_read_from_its_folder() {
        let folder = Folder::new("whole");
        folder.plugin(CARD, &Wasm::says(r#"{"level":"warn"}"#), LOOK);

        let widgets = WasmWidgets::builtin(folder.path());

        let card = widgets.card(&meter()).expect("the widget is there");
        assert_eq!(card.name, meter());
        let look = widgets.look(&meter(), &word("radar"));
        assert_eq!(look.as_deref(), Some(LOOK));
        assert_eq!(widgets.look(&meter(), &word("other")), None);
        let answer = widgets.ask(&the_ask()).expect("the brain answers");
        assert_eq!(answer.level, Level::Warn);
    }

    /// Plinth settings list them.
    #[test]
    fn those_there_are_can_be_listed() {
        let folder = Folder::new("listed");
        assert_eq!(WasmWidgets::builtin(folder.path()).cards(), vec![]);
        folder.plugin(CARD, &Wasm::says(r#"{"level":"ok"}"#), LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        let card = widgets.card(&meter()).expect("the widget is there");
        assert_eq!(widgets.cards(), vec![card]);
    }

    #[test]
    fn a_widget_that_is_not_there_is_unknown() {
        let folder = Folder::new("none");
        let widgets = WasmWidgets::builtin(folder.path());
        assert_eq!(widgets.card(&meter()), None);
        assert_eq!(widgets.look(&meter(), &word("radar")), None);
        assert_eq!(widgets.ask(&the_ask()), Err(WidgetError::Unknown));
    }

    /// Why each brain is refused is in `wasm.rs`, and why each look is, in
    /// `look_svg.rs`. Here, that what they say is heard.
    #[test]
    fn a_folder_with_something_refused_is_never_used() {
        let good = Wasm::says(r#"{"level":"ok"}"#);
        let asks_for_a_file = Wasm {
            imports: vec![("wasi_snapshot_preview1", "path_open", Wasm::FUNCTION)],
            ..good.clone()
        };
        let folder = Folder::new("brain");
        folder.plugin(CARD, &asks_for_a_file, LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        assert!(widgets.ask(&the_ask()).is_err());

        let folder = Folder::new("look");
        folder.plugin(CARD, &good, &LOOK.replace("<g", "<script/><g"));
        let widgets = WasmWidgets::builtin(folder.path());
        assert_eq!(widgets.look(&meter(), &word("radar")), None);

        let folder = Folder::new("card");
        folder.plugin(&CARD.replace("\"author\"", "\"autor\""), &good, LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        assert_eq!(widgets.card(&meter()), None);
        assert_eq!(widgets.ask(&the_ask()), Err(WidgetError::Unknown));
    }

    #[test]
    fn a_widget_stops_at_its_third_failure_in_a_row() {
        let folder = Folder::new("settle");
        folder.plugin(CARD, &Wasm::says(r#"{"level":"ok"}"#), LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        let crash = WidgetError::Crashed("x".into());
        let fails = |why: &WidgetError| widgets.settle(&meter(), Err(why));

        assert_eq!(fails(&crash), None);
        assert_eq!(fails(&crash), None);
        // A good one in the middle, and it starts over.
        assert_eq!(widgets.settle(&meter(), Ok(())), None);
        assert_eq!(fails(&crash), None);
        assert_eq!(fails(&crash), None);
        // It says why the last one failed.
        let why = WidgetError::OutOfTime;
        assert_eq!(fails(&why), Some(Stopped { why }));
    }

    /// Turning it on again tells it so with a good one: from there it has three more.
    #[test]
    fn a_widget_that_stopped_can_stop_again() {
        let folder = Folder::new("again");
        folder.plugin(CARD, &Wasm::says(r#"{"level":"ok"}"#), LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        let fails = || widgets.settle(&meter(), Err(&WidgetError::OutOfTime));
        for turn in 0..3 {
            // It may have failed once more before it was off.
            let stops: Vec<bool> = (0..4).map(|_| fails().is_some()).collect();
            assert_eq!(stops, [false, false, true, false], "{turn}");
            assert_eq!(widgets.settle(&meter(), Ok(())), None);
        }
    }

    /// Set for the program that fails in [`why_a_widget_stops_is_whole_in_the_log`].
    const FAILS: &str = "PLINTH_PLUGINS_TEST_FAILS";

    /// The panel says it in words of anybody, so what the interpreter says is only here. The log
    /// is what Plinth writes on its standard error: this runs again as a program of its own, to
    /// read it from outside.
    #[test]
    fn why_a_widget_stops_is_whole_in_the_log() {
        let why = "wasm trap: unreachable at 0x1f";
        if std::env::var_os(FAILS).is_some() {
            let folder = Folder::new("log-inside");
            folder.plugin(CARD, &Wasm::says(r#"{"level":"ok"}"#), LOOK);
            let widgets = WasmWidgets::builtin(folder.path());
            for _ in 0..5 {
                widgets.settle(&meter(), Err(&WidgetError::Crashed(why.into())));
            }
            return;
        }
        let (_, module) = module_path!().split_once("::").unwrap();
        let name = format!("{module}::why_a_widget_stops_is_whole_in_the_log");
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name.as_str(), "--exact", "--nocapture"])
            .env(FAILS, "1")
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{log}");
        let lines: Vec<&str> = log.lines().filter(|line| line.contains(why)).collect();
        let [line] = lines[..] else {
            panic!("it is told once: {log}");
        };
        assert!(
            line.starts_with("plinth: the widget `performance-meter` "),
            "{line}"
        );
    }

    /// What the card says it is called is what a template asks for.
    #[test]
    fn a_folder_with_the_name_of_another_is_never_used() {
        let folder = Folder::new("another");
        let card = CARD.replace("\"performance-meter\"", "\"my-clock\"");
        folder.plugin(&card, &Wasm::says(r#"{"level":"ok"}"#), LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        assert_eq!(widgets.card(&meter()), None);
        assert_eq!(widgets.card(&WidgetName::new("my-clock").unwrap()), None);
    }

    /// Two of them, with the brain of one that never ends: the other goes on, and so
    /// does the one that failed once it is asked something it can answer.
    #[test]
    fn a_brain_that_hangs_leaves_the_rest_as_they_were() {
        use plinth_application::{ask_widgets, Asked};
        use plinth_domain::testing::{performance_meter, ComponentBuilder, TemplateFixture};
        use plinth_domain::{ComponentId, PageId, RuntimeState, SidebarSide, WidgetUse};

        let folder = Folder::new("hangs");
        let second = CARD.replace("\"performance-meter\"", "\"second\"");
        folder.plugin(&second, &Wasm::says(r#"{"level":"warn"}"#), LOOK);
        let plugins = folder.path().join("plugins");
        std::fs::rename(plugins.join("performance-meter"), plugins.join("second")).unwrap();
        let hangs = Wasm::says("{}").after(&super::testing::forever());
        folder.plugin(CARD, &hangs, LOOK);
        let widgets = WasmWidgets::builtin(folder.path());

        let named = |name: &str| WidgetUse {
            name: WidgetName::new(name).unwrap(),
            ..performance_meter(&[])
        };
        let buttons = ["performance-meter", "second"].map(|name| {
            let button = ComponentBuilder::button(name).no_tap().widget(named(name));
            button.at(0, u16::from(name == "second")).build()
        });
        let template = TemplateFixture::new().page(buttons.into()).build();
        let ids = ["performance-meter", "second"].map(ComponentId::new);
        let mut state = RuntimeState::new(SidebarSide::Right, PageId::declared("p0").unwrap());

        let asked = ask_widgets(
            &ids,
            &template,
            &mut state,
            &super::testing::the_readings(),
            &widgets,
            &BTreeMap::new(),
            &mut || true,
        );

        assert_eq!(
            asked,
            Asked {
                changed: true,
                left: vec![]
            }
        );
        assert_eq!(state.widgets().get(&ids[0]), None);
        assert_eq!(state.widgets()[&ids[1]].1.level, Level::Warn);
    }

    /// Nobody asked its brain anything, so it has not failed.
    #[test]
    fn a_widget_that_is_off_does_not_fail() {
        let folder = Folder::new("off");
        folder.plugin(CARD, &Wasm::says(r#"{"level":"ok"}"#), LOOK);
        let widgets = WasmWidgets::builtin(folder.path());
        for _ in 0..4 {
            assert_eq!(widgets.settle(&meter(), Err(&WidgetError::Off)), None);
        }
        // It stops once, and not at each failure after that.
        let fails = || widgets.settle(&meter(), Err(&WidgetError::OutOfTime));
        let stops: Vec<bool> = (0..6).map(|_| fails().is_some()).collect();
        assert_eq!(stops, [false, false, true, false, false, false]);
    }
}
