//! The plugins in Plinth settings: which there are, whether each is on, its settings and who
//! says each, and the templates that use it. What changes here is kept and told to every
//! panel at once.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use plinth_application::{
    resolve, GameKeybindProvider, OnePlugin, Origin, PluginPrefs, PluginStore, Said, Setting,
    SettingKind, StoreError, WidgetCard, Widgets,
};
use plinth_domain::{ParamValue, Values, WidgetName, Word};
use plinth_infra::keybinds_static::StaticKeybindProvider;
use plinth_infra::template_fs::FsTemplateSource;
use plinth_infra::template_head::{head_of, TemplateHead};
use serde::{Deserialize, Serialize};
use tauri::async_runtime::{spawn_blocking, Mutex as InLine};
use tauri::{AppHandle, Manager};

use crate::commands::{AppPanel, SETTINGS_CHANGED_EVENT};
use crate::panels::{tell_screen, Changed, Panels};
use crate::say::{language_now, Failure, ReasonDto, UiLanguage};
use crate::templates::{title_in, told_apart, TemplateFolders, BUILTIN_PREFIX};
use crate::tray::keys_in;

/// Event telling the panel that a plugin stopped by itself, so it asks which one
/// ([`take_plugin_stops`]) and says it on the error strip. Its page may not be there yet to hear
/// it, and then asks as it loads. Same name in `ui/src/adapters/panelApi.ts`.
pub const PLUGIN_STOPPED_EVENT: &str = "plugin-stopped";

/// A value of a setting, as the page sends it and gets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamDto {
    Flag(bool),
    Number(i32),
    Choice(String),
}

impl ParamDto {
    /// It as a value; `None` for a choice that none can be.
    fn value(self) -> Option<ParamValue> {
        match self {
            Self::Flag(on) => Some(ParamValue::Flag(on)),
            Self::Number(n) => Some(ParamValue::Number(n)),
            Self::Choice(word) => Word::new(&word).map(ParamValue::Choice),
        }
    }
}

impl From<&ParamValue> for ParamDto {
    fn from(value: &ParamValue) -> Self {
        match value {
            ParamValue::Flag(on) => Self::Flag(*on),
            ParamValue::Number(n) => Self::Number(*n),
            ParamValue::Choice(word) => Self::Choice(word.as_str().to_string()),
        }
    }
}

/// A plugin, in the language of Plinth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDto {
    pub id: String,
    pub name: String,
    pub description: String,
    /// `1.0.0`.
    pub version: String,
    /// Whether Plinth brings it.
    pub built_in: bool,
    /// Whether it is asked: neither off nor stopped.
    pub on: bool,
    /// Why it stopped by itself, for anybody to read; `null` if it did not.
    pub stopped: Option<String>,
    /// Why what was chosen of it is not known, for anybody to read: until it is, the rest is as
    /// it comes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
    pub settings: Vec<PluginSettingDto>,
    /// The templates with a button that has it, those of Plinth first, and how many have it.
    pub used_by: Vec<UsedByDto>,
}

/// A setting of a plugin, with the value it has now on the panel of this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSettingDto {
    pub id: String,
    pub label: String,
    /// `"number"`, `"flag"` or `"choice"`.
    pub kind: &'static str,
    /// The one it has, already moved if it had to be.
    pub value: ParamDto,
    /// Who says it: `"builtIn"`, `"template"` or `"user"`.
    pub from: &'static str,
    /// The title of the template, if it is the one that says it.
    pub from_title: Option<String>,
    /// What there would be without the user's: what the template on the panel says, or else
    /// what it comes with, as it is said and never moved. Of one that `moved` it is what it was.
    pub back: ParamDto,
    /// Of a number: the least and the most it can be.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<i32>,
    /// The setting it is always under, for the page to stop before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<String>,
    /// Of a choice: what there is to choose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<Vec<ParamOptionDto>>,
    /// Whether Plinth moved it, because the user's crosses it.
    pub moved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParamOptionDto {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsedByDto {
    pub title: String,
    pub buttons: usize,
}

/// A plugin that has just stopped: its name, and why, in the language of Plinth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PluginStoppedDto {
    pub name: String,
    pub reason: String,
}

/// Why a change was not done. Nothing changed then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginError {
    /// It could not be kept.
    Store(StoreError),
    /// There is no such plugin or setting, or the setting cannot have that value.
    NotThere,
}

/// What the user chose of the plugins, where it is kept, and the turn of whoever changes it.
///
/// The turn is held while the file is written and while the panels are told, one after another,
/// so nobody waits for it with a panel taken, nor on the main thread, which a panel may keep
/// waiting. What the panels have is only locked to copy it.
pub struct KeptPlugins {
    store: Arc<dyn PluginStore>,
    widgets: Arc<dyn Widgets>,
    /// What was chosen, which the next change starts from; why it cannot be read, until it is.
    chosen: Mutex<Result<PluginPrefs, StoreError>>,
    /// What the panels have, which is another while a button of the page is held down.
    shown: Mutex<PluginPrefs>,
    /// The templates there were the last time somebody looked.
    templates: Mutex<Vec<KnownTemplate>>,
    /// Where the commands of the page wait, each until those that came before have ended: of a
    /// number that goes up the last one asked for has to be the last one done.
    line: InLine<()>,
}

/// The panel of this computer, and what tells it a change.
pub type Screen<'a> = (&'a Mutex<AppPanel>, &'a dyn Fn(Changed));

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl KeptPlugins {
    /// With what `store` has now of `widgets`. What cannot be read is as if nothing was chosen.
    pub fn new(store: Arc<dyn PluginStore>, widgets: Arc<dyn Widgets>) -> Self {
        let chosen = store.load();
        if let Err(why) = &chosen {
            eprintln!("plinth: what was chosen of the plugins is not used: {why}");
        }
        Self {
            store,
            widgets,
            shown: Mutex::new(chosen.clone().unwrap_or_default()),
            chosen: Mutex::new(chosen),
            templates: Mutex::default(),
            line: InLine::default(),
        }
    }

    /// What the panels have now: for a panel that has just been made.
    pub fn prefs(&self) -> PluginPrefs {
        locked(&self.shown).clone()
    }

    /// The card of the plugin `id`.
    fn card(&self, id: &str) -> Result<Arc<WidgetCard>, PluginError> {
        let name = WidgetName::new(id).ok_or(PluginError::NotThere)?;
        self.widgets.card(&name).ok_or(PluginError::NotThere)
    }

    /// Gives `prefs` to every panel, and tells those in which what a button shows may change.
    fn show(&self, prefs: &PluginPrefs, screen: Screen<'_>, panels: &Panels) {
        *locked(&self.shown) = prefs.clone();
        panels.each(screen, |panel, changed| {
            // Let go before it is told.
            let is_another = locked(panel).set_plugin_prefs(prefs);
            if is_another {
                changed(Changed::Readings);
            }
        });
    }

    /// Does `change` to what was chosen of the plugin `name`: it is kept, unless it is not to
    /// `keep`, and then every panel has it. One that cannot be kept leaves everything as it was
    /// chosen, in the panels too.
    fn change(
        &self,
        name: &WidgetName,
        keep: bool,
        (screen, panels): (Screen<'_>, &Panels),
        change: impl FnOnce(&mut OnePlugin),
    ) -> Result<(), PluginError> {
        let mut chosen = locked(&self.chosen);
        if chosen.is_err() {
            // Perhaps now it can be read.
            *chosen = self.store.load();
        }
        let before = chosen.clone().map_err(PluginError::Store)?;
        let mut next = before.clone();
        change_one(&mut next, name, change);
        let kept = match keep && next != before {
            true => self.store.save(&next),
            false => Ok(()),
        };
        let is_kept = keep && kept.is_ok();
        let shown = if kept.is_ok() { &next } else { &before };
        self.show(shown, screen, panels);
        *chosen = Ok(if is_kept { next } else { before });
        kept.map_err(PluginError::Store)
    }
}

/// Does `change` to what `prefs` has of the plugin `name`. One that is as it comes is not there.
fn change_one(prefs: &mut PluginPrefs, name: &WidgetName, change: impl FnOnce(&mut OnePlugin)) {
    let mut one = prefs.plugins.remove(name).unwrap_or_default();
    change(&mut one);
    if one != OnePlugin::default() {
        prefs.plugins.insert(name.clone(), one);
    }
}

/// Turns the plugin `id` on, which also tries again one that stopped, or off: it is kept, and
/// then every panel has it and is told.
pub fn set_on(
    kept: &KeptPlugins,
    id: &str,
    on: bool,
    screen: Screen<'_>,
    panels: &Panels,
) -> Result<(), PluginError> {
    let name = kept.card(id)?.name.clone();
    if on {
        // It has three failures more.
        kept.widgets.settle(&name, Ok(()));
    }
    kept.change(&name, true, (screen, panels), |one| {
        one.off = !on;
        one.stopped = None;
        one.untold = false;
    })
}

/// Gives `setting` of the plugin `id` the user's `value`, or takes the user's away with
/// `None`: it is kept, and then every panel has it and is told. With `keep` false, which is
/// while a button of the page is held down, only the panels have it, until the next change.
pub fn set_setting(
    kept: &KeptPlugins,
    (id, setting): (&str, &str),
    value: Option<ParamDto>,
    keep: bool,
    screen: Screen<'_>,
    panels: &Panels,
) -> Result<(), PluginError> {
    let card = kept.card(id)?;
    let mut settings = card.settings.iter();
    let setting = settings.find(|one| one.id.as_str() == setting);
    let setting = setting.ok_or(PluginError::NotThere)?;
    let value = value.map(|value| {
        let value = value.value().filter(|value| setting.kind.takes(value));
        value.ok_or(PluginError::NotThere)
    });
    let value = value.transpose()?;
    kept.change(&card.name, keep, (screen, panels), |one| match value {
        Some(value) => {
            one.settings.insert(setting.id.clone(), value);
        }
        None => {
            one.settings.remove(&setting.id);
        }
    })
}

/// Keeps what the panels have that is not kept yet, if there is something: the settings were
/// closed with a button held down, and nobody will say that it was let go. What cannot be kept
/// goes back in every panel, as in any other change. It writes a file and waits for the panels, so
/// never on the main thread; and after the changes the page had asked for.
pub fn keep_held(
    kept: &KeptPlugins,
    screen: Screen<'_>,
    panels: &Panels,
) -> Result<(), PluginError> {
    let mut chosen = locked(&kept.chosen);
    let held = kept.prefs();
    // While it cannot be read there is nothing to compare with, and nothing could be held.
    let Some(before) = chosen.as_ref().ok().filter(|before| **before != held) else {
        return Ok(());
    };
    if let Err(why) = kept.store.save(&held) {
        kept.show(before, screen, panels);
        return Err(PluginError::Store(why));
    }
    *chosen = Ok(held);
    Ok(())
}

/// Plinth settings are gone: what was held there is kept, on a thread of its own.
pub fn settings_closed(app: &AppHandle) {
    tauri::async_runtime::spawn(keep_what_was_held(app.clone()));
}

/// How long Plinth waits at the end for what was chosen to be kept. It is a small file: one that
/// takes longer is not written, and Plinth has to close.
const AT_THE_END: Duration = Duration::from_secs(3);

/// Plinth is closing, which may be with a button of the settings held down: what was held is kept,
/// and so is what was asked for just before, and nothing ends until it is.
pub fn leaving(app: &AppHandle) {
    if !is_done_in(AT_THE_END, keep_what_was_held(app.clone())) {
        eprintln!("plinth: what was being changed of a plugin may not be kept: it took too long");
    }
}

/// Whether `work` ends before `most` goes by, which is how long this waits for it.
fn is_done_in(most: Duration, work: impl Future<Output = ()> + Send + 'static) -> bool {
    let (ended, end) = channel();
    tauri::async_runtime::spawn(async move {
        work.await;
        // Nobody waits any more if it was too late.
        let _ = ended.send(());
    });
    end.recv_timeout(most).is_ok()
}

/// [`keep_held`], after the changes the page had asked for.
async fn keep_what_was_held(app: AppHandle) {
    let done = in_turn(app, |_, kept, screen, panels| {
        if let Err(PluginError::Store(why)) = keep_held(kept, screen, panels) {
            eprintln!("plinth: what was being changed of a plugin is as it was: {why}");
        }
        Ok(())
    });
    if let Err(why) = done.await {
        eprintln!("plinth: what was being changed of a plugin may not be kept: {why:?}");
    }
}

/// Turns off the plugins that have failed three times in a row, in all the panels together,
/// since the last call, and keeps it: for after each round of readings. Gives each of them
/// once, for the panel to say it, also if it could not be kept.
pub fn stop_failed(
    kept: &KeptPlugins,
    screen: Screen<'_>,
    panels: &Panels,
    language: UiLanguage,
) -> Vec<PluginStoppedDto> {
    let mut failed = Vec::new();
    panels.each(screen, |panel, _| {
        // As in the round: one that a press has is for the next.
        if !panels.is_for_later(panel) {
            failed.extend(locked(panel).take_stopped());
        }
    });
    if failed.is_empty() {
        return Vec::new();
    }
    let mut chosen = locked(&kept.chosen);
    let is_known = chosen.is_ok();
    let mut next = chosen.clone().unwrap_or_else(|_| kept.prefs());
    let mut said = Vec::new();
    for (name, stopped) in failed {
        let Some(card) = kept.widgets.card(&name) else {
            continue;
        };
        let reason = language.explain(&Failure::PluginStopped(&stopped.why));
        change_one(&mut next, &name, |one| {
            // The user may have turned it off meanwhile.
            if !one.off && one.stopped.is_none() {
                one.stopped = Some(stopped);
                one.untold = true;
                let name = said_in(&card.title, language);
                said.push(PluginStoppedDto { name, reason });
            }
        });
    }
    if said.is_empty() {
        return said;
    }
    if is_known {
        if let Err(why) = kept.store.save(&next) {
            eprintln!("plinth: a plugin that stopped will be tried again after a restart: {why}");
        }
        *chosen = Ok(next.clone());
    }
    kept.show(&next, screen, panels);
    said
}

/// The plugins that stopped and nobody was told of, for the page of `panel` to say it: each of
/// them once, whoever asks and however often, also if the page was not there as it stopped, or
/// Plinth was closed before. With the panel off this computer nobody would see it, so it waits.
pub fn take_untold(
    kept: &KeptPlugins,
    panel: &Mutex<AppPanel>,
    language: UiLanguage,
) -> Vec<PluginStoppedDto> {
    if !locked(panel).is_on_screen() {
        return Vec::new();
    }
    let mut chosen = locked(&kept.chosen);
    let mut next = chosen.clone().unwrap_or_else(|_| kept.prefs());
    let mut untold = Vec::new();
    for (name, one) in &mut next.plugins {
        if !std::mem::take(&mut one.untold) {
            continue;
        }
        let (Some(card), Some(stopped)) = (kept.widgets.card(name), &one.stopped) else {
            continue;
        };
        untold.push(PluginStoppedDto {
            name: said_in(&card.title, language),
            reason: language.explain(&Failure::PluginStopped(&stopped.why)),
        });
    }
    if untold.is_empty() {
        return untold;
    }
    // What the panels do is the same: none of them is told.
    for one in locked(&kept.shown).plugins.values_mut() {
        one.untold = false;
    }
    if chosen.is_ok() {
        if let Err(why) = kept.store.save(&next) {
            eprintln!("plinth: that a plugin stopped will be told again after a restart: {why}");
        }
        *chosen = Ok(next);
    }
    untold
}

/// A template Plinth has, as it was read.
#[derive(Debug, Clone)]
struct KnownTemplate {
    key: String,
    head: TemplateHead,
    /// How many of its buttons have each widget. None of one that does not load.
    buttons: BTreeMap<WidgetName, usize>,
}

/// The templates in `folders`, those of Plinth first. Only those that may have a widget are
/// loaded, which reads their images too, so several are read at once: with fifty of them the
/// page does not wait.
fn templates_in(folders: &TemplateFolders) -> Vec<KnownTemplate> {
    let mut keys = keys_in(&folders.builtin, BUILTIN_PREFIX);
    keys.extend(keys_in(&folders.user, ""));
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let each = keys.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let parts = keys.chunks(each);
        let reading: Vec<_> = parts
            .map(|keys| scope.spawn(move || known_templates(folders, keys)))
            .collect();
        // One that broke is as if it had none.
        let read = reading.into_iter().map(|part| part.join());
        read.flat_map(Result::unwrap_or_default).collect()
    })
}

/// What there is to know of the templates `keys` of `folders`.
fn known_templates(folders: &TemplateFolders, keys: &[String]) -> Vec<KnownTemplate> {
    let source = FsTemplateSource::new(StaticKeybindProvider::none().catalog()).ok();
    let known = |key: &String| {
        let package = folders.read(key).ok();
        let yaml = package.as_ref().map(|package| package.yaml.as_str());
        let with_widget = package
            .as_ref()
            .filter(|package| package.yaml.contains("widget"));
        let template = with_widget.and_then(|package| source.as_ref()?.load_package(package).ok());
        let mut buttons = BTreeMap::new();
        for used in template
            .iter()
            .flat_map(|template| template.components())
            .filter_map(|button| button.widget.as_ref())
        {
            *buttons.entry(used.name.clone()).or_default() += 1;
        }
        KnownTemplate {
            key: key.clone(),
            head: yaml.map(head_of).unwrap_or_default(),
            buttons,
        }
    };
    keys.iter().map(known).collect()
}

/// What people call each of `templates`, by its key, as the list of the window does: two of a
/// folder that say the same are told apart.
fn titles_of(templates: &[KnownTemplate], language: UiLanguage) -> BTreeMap<&str, String> {
    let (builtin, user): (Vec<_>, Vec<_>) = templates
        .iter()
        .partition(|one| one.key.starts_with(BUILTIN_PREFIX));
    let titled = |group: Vec<&'_ KnownTemplate>| -> Vec<String> {
        let title = |one: &&KnownTemplate| {
            let title = title_in(&one.head, Some(&one.key), language);
            (one.key.clone(), title)
        };
        told_apart(&group.iter().map(title).collect::<Vec<_>>())
    };
    let titles = [builtin, user].map(titled).into_iter().flatten();
    // Those of Plinth are first in `templates` too.
    let keys = templates.iter().map(|one| one.key.as_str());
    keys.zip(titles).collect()
}

/// The plugins there are, with what each setting has on `panel`, that of this computer. The
/// files of the templates are read without it.
pub fn plugins_now(
    kept: &KeptPlugins,
    folders: &TemplateFolders,
    panel: &Mutex<AppPanel>,
    language: UiLanguage,
) -> Vec<PluginDto> {
    let templates = templates_in(folders);
    *locked(&kept.templates) = templates;
    plugins_after(kept, folders, panel, language)
}

/// The same after a change of them, with the templates there were the last time: a number that
/// goes up while a button is held down does not read them all again each time.
fn plugins_after(
    kept: &KeptPlugins,
    folders: &TemplateFolders,
    panel: &Mutex<AppPanel>,
    language: UiLanguage,
) -> Vec<PluginDto> {
    let templates = locked(&kept.templates).clone();
    let titles = titles_of(&templates, language);
    let (key, of_template) = {
        let panel = locked(panel);
        let key = panel.template_name().map(str::to_string);
        (key, panel.loaded_template().widgets().clone())
    };
    let title = key.as_deref().and_then(|key| titles.get(key).cloned());
    let title = title.unwrap_or_else(|| folders.title_of(key.as_deref(), language));
    let prefs = kept.prefs();
    // A change holds it while it is written, so with no panel taken.
    let unread = locked(&kept.chosen).as_ref().err().cloned();
    let unread = unread.map(|why| language.explain(&Failure::Store(&why)));
    let cards = kept.widgets.cards().into_iter();
    let plugin = |card: Arc<WidgetCard>| {
        let one = prefs.plugins.get(&card.name).cloned().unwrap_or_default();
        let of_template = of_template.get(&card.name);
        let of_template = of_template.map(|changed| changed.settings.clone());
        let why = one.stopped.as_ref().map(|stopped| &stopped.why);
        let using = templates.iter().filter_map(|template| {
            Some(UsedByDto {
                title: titles.get(template.key.as_str())?.clone(),
                buttons: *template.buttons.get(&card.name)?,
            })
        });
        PluginDto {
            id: card.name.as_str().to_string(),
            name: said_in(&card.title, language),
            description: said_in(&card.description, language),
            version: card.version.map(|part| part.to_string()).join("."),
            // There are no others yet.
            built_in: true,
            on: !one.off && one.stopped.is_none(),
            stopped: why.map(|why| language.explain(&Failure::PluginStopped(why))),
            unread: unread.clone(),
            settings: settings_of(
                &card,
                &one.settings,
                (&of_template.unwrap_or_default(), &title),
                language,
            ),
            used_by: using.collect(),
        }
    };
    cards.map(plugin).collect()
}

/// The settings of `card` with what the user chose, `mine`, and what the template on the panel
/// says, with its title.
fn settings_of(
    card: &WidgetCard,
    mine: &Values,
    (of_template, title): (&Values, &str),
    language: UiLanguage,
) -> Vec<PluginSettingDto> {
    let now = resolve(card, mine, of_template);
    let without_mine = resolve(card, &Values::new(), of_template);
    let setting = |setting: &Setting| {
        let id = &setting.id;
        let from = now.from.get(id).copied().unwrap_or(Origin::BuiltIn);
        // As the template says it, and not moved.
        let said = of_template
            .get(id)
            .filter(|_| without_mine.from.get(id) == Some(&Origin::Template));
        let back = said.cloned().unwrap_or_else(|| setting.kind.default());
        let (kind, limits, of) = match &setting.kind {
            SettingKind::Number { min, max, .. } => ("number", Some((*min, *max)), None),
            SettingKind::Flag { .. } => ("flag", None, None),
            SettingKind::Choice { of, .. } => ("choice", None, Some(of)),
        };
        PluginSettingDto {
            id: id.as_str().to_string(),
            label: said_in(&setting.label, language),
            kind,
            value: ParamDto::from(now.values.get(id).unwrap_or(&back)),
            from: match from {
                Origin::BuiltIn => "builtIn",
                Origin::Template => "template",
                Origin::User => "user",
            },
            from_title: (from == Origin::Template).then(|| title.to_string()),
            back: ParamDto::from(&back),
            min: limits.map(|(min, _)| min),
            max: limits.map(|(_, max)| max),
            below: setting.below.as_ref().map(|id| id.as_str().to_string()),
            of: of.map(|of| {
                let option = |(id, label): &(Word, Said)| ParamOptionDto {
                    id: id.as_str().to_string(),
                    label: said_in(label, language),
                };
                of.iter().map(option).collect()
            }),
            moved: now.moved.contains(id),
        }
    };
    card.settings.iter().map(setting).collect()
}

/// What a card says in `language`, or in English, which it always has.
fn said_in(said: &Said, language: UiLanguage) -> String {
    let own = said.get(&language.language());
    let own = own.or_else(|| said.get(&UiLanguage::English.language()));
    own.cloned().unwrap_or_default()
}

/// A round of the reading thread over what failed in it: [`stop_failed`], and what each window is
/// told of it with `emit`, by its event.
pub fn tell_stopped(
    kept: &KeptPlugins,
    screen: Screen<'_>,
    panels: &Panels,
    language: UiLanguage,
    emit: &dyn Fn(&str),
) {
    if !stop_failed(kept, screen, panels, language).is_empty() {
        emit(PLUGIN_STOPPED_EVENT);
        // Its page in Plinth settings, if it is open.
        emit(SETTINGS_CHANGED_EVENT);
    }
}

/// The plugins there are, as Plinth settings shows them.
#[tauri::command]
pub async fn list_plugins(app: AppHandle) -> Result<Vec<PluginDto>, ReasonDto> {
    apart(app, |app| {
        let (kept, panel) = (app.state::<KeptPlugins>(), app.state::<Mutex<AppPanel>>());
        Ok(plugins_now(&kept, &app.state(), &panel, language_now(app)))
    })
    .await
}

/// The plugins that stopped and the panel has not said yet, once ([`take_untold`]). Its page asks
/// as it loads, with [`PLUGIN_STOPPED_EVENT`], and as the panel is back on this computer.
#[tauri::command]
pub async fn take_plugin_stops(app: AppHandle) -> Result<Vec<PluginStoppedDto>, ReasonDto> {
    apart(app, |app| {
        let (kept, panel) = (app.state::<KeptPlugins>(), app.state::<Mutex<AppPanel>>());
        Ok(take_untold(&kept, &panel, language_now(app)))
    })
    .await
}

/// Turns a plugin on or off ([`set_on`]), and answers with all of them.
#[tauri::command]
pub async fn set_plugin_on(
    id: String,
    on: bool,
    app: AppHandle,
) -> Result<Vec<PluginDto>, ReasonDto> {
    change_and_list(app, move |kept, screen, panels| {
        set_on(kept, &id, on, screen, panels)
    })
    .await
}

/// Changes a setting of a plugin ([`set_setting`]), and answers with all of them.
#[tauri::command]
pub async fn set_plugin_setting(
    id: String,
    setting: String,
    value: Option<ParamDto>,
    keep: bool,
    app: AppHandle,
) -> Result<Vec<PluginDto>, ReasonDto> {
    change_and_list(app, move |kept, screen, panels| {
        set_setting(kept, (&id, &setting), value, keep, screen, panels)
    })
    .await
}

/// Does `change`, and answers with the plugins there are then, or why it was not done.
async fn change_and_list(
    app: AppHandle,
    change: impl FnOnce(&KeptPlugins, Screen<'_>, &Panels) -> Result<(), PluginError> + Send + 'static,
) -> Result<Vec<PluginDto>, ReasonDto> {
    in_turn(app, move |app, kept, screen, panels| {
        let language = language_now(app);
        change(kept, screen, panels).map_err(|error| match error {
            PluginError::Store(why) => language.reason(&Failure::Store(&why)),
            PluginError::NotThere => language.reason(&Failure::Technical(
                "there is no such plugin or setting, or it cannot have that value",
            )),
        })?;
        Ok(plugins_after(kept, &app.state(), screen.0, language))
    })
    .await
}

/// Does `work` after the changes that were asked for before, and apart.
async fn in_turn<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle, &KeptPlugins, Screen<'_>, &Panels) -> Result<T, ReasonDto>
        + Send
        + 'static,
) -> Result<T, ReasonDto> {
    let kept = app.clone();
    let kept = kept.state::<KeptPlugins>();
    // Who waits here is called in the order they came, which a `Mutex` of `std` does not say.
    let _turn = kept.line.lock().await;
    apart(app, move |app| {
        let (kept, panel) = (app.state::<KeptPlugins>(), app.state::<Mutex<AppPanel>>());
        let tell = |what| tell_screen(app, what);
        work(app, &kept, (&panel, &tell), &app.state::<Panels>())
    })
    .await
}

/// Does `work` on a thread where files can be read and locks waited for: never on the main one,
/// nor on those that answer the other windows.
async fn apart<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppHandle) -> Result<T, ReasonDto> + Send + 'static,
) -> Result<T, ReasonDto> {
    let done = spawn_blocking(move || work(&app)).await;
    done.unwrap_or_else(|why| Err(ReasonDto::from(why.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, Sender};
    use std::sync::Condvar;
    use std::time::Instant;

    use plinth_application::testing::{
        FakeReadings, FakeWidgets, InMemoryConfigStore, InMemoryPlugins,
    };
    use plinth_application::{
        NoWidgets, OnePlugin, PanelId, Stopped, StoreProblem, SystemReadings, WidgetError,
    };
    use plinth_domain::testing::{choice, values, word};
    use plinth_domain::{MemoryUse, ParamValue, WidgetName};
    use plinth_infra::data_dir::DataDir;
    use plinth_infra::plugins::settings::FsPluginStore;
    use plinth_infra::plugins::WasmWidgets;
    use plinth_infra::template_dir::TemplateDir;
    use serde_json::{json, Value};

    use crate::device_desk::{self, has, Paired};
    use crate::panel::PANEL_SIZE;

    const METER: &str = "performance-meter";
    const ENGLISH: UiLanguage = UiLanguage::English;

    fn meter() -> WidgetName {
        WidgetName::new(METER).unwrap()
    }

    /// The widgets of Plinth, with their real cards and brains.
    fn plinths_own() -> Arc<dyn Widgets> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        Arc::new(WasmWidgets::builtin(&repo))
    }

    /// A template called `title` with `pages`: of each, its buttons.
    fn template(title: &str, pages: &[&[&str]]) -> String {
        let pages: String = (0..)
            .zip(pages)
            .map(|(n, buttons)| {
                let buttons: String = buttons
                    .iter()
                    .map(|button| format!("      - {{ {button} }}\n"))
                    .collect();
                format!("  - id: p{n}\n    components:\n{buttons}")
            })
            .collect();
        format!(
            r#"schema_version: "1.0"
metadata: {{ name: "{title}", game: "Windows", version: "1.0", author: "plinth" }}
pages:
{pages}sidebar: {{ default_side: right, components: [] }}
"#
        )
    }

    const CPU: &str = r#"id: cpu, position: { row: 0, col: 0 }, label: "CPU", widget: { name: performance-meter }"#;
    const RAM: &str = r#"id: ram, position: { row: 0, col: 1 }, label: "RAM", widget: { name: performance-meter, look: gauge, params: { measure: memory } }"#;
    const PLAIN: &str = r#"id: map, position: { row: 0, col: 2 }, keys: "m", label: "Map""#;

    /// Some templates, the panel of this computer and those of devices 1 and up over them, all
    /// with the same widgets, and what is chosen of them.
    struct Desk {
        root: PathBuf,
        folders: TemplateFolders,
        widgets: Arc<dyn Widgets>,
        readings: Arc<FakeReadings>,
        screen: Mutex<AppPanel>,
        paired: Paired,
        kept: KeptPlugins,
        start: Instant,
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// The limits the template «Night» has.
    const OF_NIGHT: &str = "{ cpu_warn: 60, cpu_alarm: 75 }";

    impl Desk {
        /// The user's templates are `plain.yaml`, «Plain», with no limits of its own, and
        /// `night/`, «Night», with [`OF_NIGHT`]; both have the meter of the processor. `on` is
        /// the one on this computer, and `devices`, those of each device.
        fn new(
            test: &str,
            widgets: Arc<dyn Widgets>,
            store: Arc<dyn PluginStore>,
            (on, devices): (&str, &[&str]),
        ) -> Self {
            let name = format!("plinth-plugins-desk-{test}-{}", std::process::id());
            let root = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&root);
            for folder in ["builtin", "user"] {
                std::fs::create_dir_all(root.join(folder)).unwrap();
            }
            let folders = TemplateFolders {
                builtin: TemplateDir::new(root.join("builtin")),
                user: TemplateDir::new(root.join("user")),
            };
            write(&root, "user/plain.yaml", &template("Plain", &[&[CPU]]));
            write(
                &root,
                "user/night/template.yaml",
                &template("Night", &[&[CPU]]),
            );
            write_limits(&root, OF_NIGHT);

            let all: Vec<_> = devices.iter().map(|key| has(key)).collect();
            let paired = Paired::new(&folders, &all);
            let config = Box::new(InMemoryConfigStore::default());
            let sender = paired.hub.sender(PanelId::Screen);
            let screen = Mutex::new(device_desk::app_panel(
                &folders, on, sender, config, PANEL_SIZE,
            ));
            let readings = Arc::new(FakeReadings::new());
            readings.set_cpu_load(Ok(Some(46)));
            readings.set_memory(Some(memory_at(46)));
            let kept = KeptPlugins::new(store, Arc::clone(&widgets));
            let desk = Self {
                root,
                folders,
                widgets,
                readings,
                screen,
                paired,
                kept,
                start: Instant::now(),
            };
            desk.each(|panel| {
                panel.set_readings(Arc::clone(&desk.readings) as Arc<dyn SystemReadings>);
                panel.set_widgets(Arc::clone(&desk.widgets));
                panel.set_plugin_prefs(&desk.kept.prefs());
            });
            desk
        }

        /// The panel of this computer with the template `on`, the widgets of Plinth, and what
        /// the user chose of the meter.
        fn alone(
            test: &str,
            on: &str,
            mine: &[(&str, ParamValue)],
        ) -> (Self, Arc<InMemoryPlugins>) {
            let store = Arc::new(InMemoryPlugins::new(of_the_meter(with_settings(mine))));
            let desk = Self::new(test, plinths_own(), Arc::clone(&store) as _, (on, &[]));
            (desk, store)
        }

        /// Every panel, that of this computer first, one at a time.
        fn each(&self, mut change: impl FnMut(&mut AppPanel)) {
            change(&mut self.screen.lock().unwrap());
            for device in self.paired.panels.all() {
                change(&mut device.panel.lock().unwrap());
            }
        }

        /// A round of readings, `ms` after the first.
        fn read_at(&self, ms: u64) {
            self.each(|panel| {
                panel.read_due(self.start + Duration::from_millis(ms));
            });
        }

        /// The first button of each panel, as its page gets it.
        fn buttons(&self) -> Vec<Value> {
            let mut all = Vec::new();
            self.each(|panel| {
                let view = serde_json::to_value(panel.render()).unwrap();
                all.push(view["view"]["page"]["components"][0].clone());
            });
            all
        }

        /// The level of the meter in each panel.
        fn levels(&self) -> Vec<String> {
            let buttons = self.buttons().into_iter();
            let level = |one: Value| one["widget"]["level"].as_str().unwrap().to_string();
            buttons.map(level).collect()
        }

        /// The number of the meter in each panel, `-` for the dash.
        fn numbers(&self) -> Vec<String> {
            let buttons = self.buttons().into_iter();
            let text = |one: Value| one["widget"]["value"]["text"].as_str().map(str::to_string);
            buttons
                .map(|one| text(one).unwrap_or_else(|| "-".into()))
                .collect()
        }

        /// Calls `f` with the panel of this computer, told as number 0. Nobody is told with a
        /// panel taken.
        fn with_screen<R>(&self, f: impl FnOnce(Screen<'_>) -> R) -> R {
            let tell = |what| {
                assert!(self.screen.try_lock().is_ok(), "it is told with it taken");
                self.paired.told.lock().unwrap().push((0, what));
            };
            f((&self.screen, &tell))
        }

        fn set(&self, setting: &str, value: Option<i32>, keep: bool) -> Result<(), PluginError> {
            self.give(METER, setting, value.map(ParamDto::Number), keep)
        }

        fn give(
            &self,
            id: &str,
            setting: &str,
            value: Option<ParamDto>,
            keep: bool,
        ) -> Result<(), PluginError> {
            let panels = &self.paired.panels;
            self.with_screen(|screen| {
                set_setting(&self.kept, (id, setting), value, keep, screen, panels)
            })
        }

        fn turn(&self, on: bool) -> Result<(), PluginError> {
            self.with_screen(|screen| set_on(&self.kept, METER, on, screen, &self.paired.panels))
        }

        fn stop_failed(&self) -> Vec<PluginStoppedDto> {
            let panels = &self.paired.panels;
            self.with_screen(|screen| stop_failed(&self.kept, screen, panels, ENGLISH))
        }

        /// Puts the template `key` on the panel of this computer.
        fn switch(&self, key: &str) {
            let package = self.folders.read(key).unwrap();
            let mut screen = self.screen.lock().unwrap();
            screen.switch_template(key, &package).unwrap();
        }

        /// What the settings say of the meter.
        fn meter(&self) -> PluginDto {
            self.meter_in(ENGLISH)
        }

        fn meter_in(&self, language: UiLanguage) -> PluginDto {
            let all = plugins_now(&self.kept, &self.folders, &self.screen, language);
            let ids: Vec<&str> = all.iter().map(|one| one.id.as_str()).collect();
            assert_eq!(ids, [METER]);
            all.into_iter().next().unwrap()
        }

        /// A setting of the meter in one line: `60, of Night`, `70, built-in`, `50, mine, or 60`,
        /// and `86, of Night, was 75` if it was moved.
        fn said(&self, setting: &str) -> String {
            let all = self.meter().settings;
            let one = all.iter().find(|one| one.id == setting).expect(setting);
            let number = |value: &ParamDto| match value {
                ParamDto::Number(n) => *n,
                other => panic!("{setting}: {other:?}"),
            };
            let who = match (one.from, &one.from_title) {
                ("builtIn", None) => "built-in".to_string(),
                ("template", Some(title)) => format!("of {title}"),
                ("user", None) => format!("mine, or {}", number(&one.back)),
                other => panic!("{setting}: {other:?}"),
            };
            let was = match one.moved {
                true => format!(", was {}", number(&one.back)),
                false => String::new(),
            };
            if one.from != "user" && !one.moved {
                assert_eq!(one.back, one.value, "{setting}");
            }
            format!("{}, {who}{was}", number(&one.value))
        }
    }

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// Gives «Night» the limits `says`, for the next time it is read.
    fn write_limits(root: &Path, says: &str) {
        let file = "user/night/widgets/performance-meter/widget.yaml";
        write(root, file, &format!("version: 1\nsettings: {says}\n"));
    }

    fn memory_at(percent: u64) -> MemoryUse {
        const GIB: u64 = 1024 * 1024 * 1024;
        MemoryUse {
            total_bytes: 100 * GIB,
            available_bytes: (100 - percent) * GIB,
        }
    }

    fn number(n: i32) -> ParamValue {
        ParamValue::Number(n)
    }

    fn with_settings(mine: &[(&str, ParamValue)]) -> OnePlugin {
        OnePlugin {
            settings: values(mine),
            ..OnePlugin::default()
        }
    }

    fn of_the_meter(one: OnePlugin) -> PluginPrefs {
        PluginPrefs {
            plugins: [(meter(), one)].into(),
        }
    }

    /// What `store` has of the meter.
    fn kept_in(store: &InMemoryPlugins) -> OnePlugin {
        let kept = store.kept().plugins;
        kept.get(&meter()).cloned().unwrap_or_default()
    }

    fn in_memory() -> Arc<InMemoryPlugins> {
        Arc::default()
    }

    // --- C24: every panel has it at once ---

    /// The one of this computer and that of a device, with the brain of Plinth: the warning at
    /// 30 and then the alarm at 40, with the processor at 46, are seen without the next reading,
    /// and no page loads its panel again.
    #[test]
    fn a_change_is_seen_at_once_in_every_panel() {
        let store = in_memory();
        let on = ("plain.yaml", ["night/", "plain.yaml"]);
        let desk = Desk::new(
            "at-once",
            plinths_own(),
            Arc::clone(&store) as _,
            (on.0, &on.1),
        );
        desk.read_at(0);
        assert_eq!(desk.levels(), ["ok"; 3]);
        let calm = desk.buttons();
        desk.paired.told();
        let all_told = [0, 1, 2].map(|n| (n, Changed::Readings));

        desk.set("cpu_warn", Some(30), true).unwrap();
        assert_eq!(desk.paired.told(), all_told);
        desk.read_at(100);
        assert_eq!(desk.levels(), ["warn"; 3]);

        desk.set("cpu_alarm", Some(40), true).unwrap();
        assert_eq!(desk.paired.told(), all_told);
        desk.read_at(200);
        assert_eq!(desk.levels(), ["alarm"; 3]);
        assert_eq!(desk.numbers(), ["46"; 3]);
        for (now, before) in desk.buttons().iter().zip(&calm) {
            let background = "--plinth-color-button-background-rest";
            assert_eq!(now["style"][background], "#491d20", "the key is red");
            assert_ne!(now["style"], before["style"]);
        }
        let mine = values(&[("cpu_warn", number(30)), ("cpu_alarm", number(40))]);
        assert_eq!(kept_in(&store).settings, mine);
        assert_eq!(desk.paired.eyes.most_taken_as_one_was_told(), Some(0));
    }

    /// C27, with every panel.
    #[test]
    fn on_and_off_are_seen_in_every_panel() {
        let store = in_memory();
        let on = ("plain.yaml", ["night/"]);
        let desk = Desk::new(
            "on-off",
            plinths_own(),
            Arc::clone(&store) as _,
            (on.0, &on.1),
        );
        desk.read_at(0);
        assert_eq!(desk.numbers(), ["46"; 2]);
        desk.paired.told();
        let who_was_told = || -> Vec<u8> {
            let told = desk.paired.told().into_iter();
            told.map(|(n, _)| n).collect()
        };

        desk.turn(false).unwrap();
        assert_eq!(who_was_told(), [0, 1]);
        assert!(!desk.meter().on);
        assert_eq!(desk.meter().stopped, None, "it was the user");
        for ms in [100, 2100, 4100] {
            desk.read_at(ms);
            assert_eq!(desk.numbers(), ["-"; 2]);
        }
        assert!(kept_in(&store).off);

        desk.turn(true).unwrap();
        assert_eq!(who_was_told(), [0, 1]);
        assert!(desk.meter().on);
        desk.read_at(4200);
        assert_eq!(desk.numbers(), ["46"; 2]);
        assert_eq!(kept_in(&store), OnePlugin::default());
    }

    /// What it has is not lost while it is off, and can be changed.
    #[test]
    fn off_it_keeps_its_settings() {
        let (desk, store) = Desk::alone("off-keeps", "plain.yaml", &[("cpu_warn", number(40))]);
        desk.turn(false).unwrap();
        assert_eq!(desk.said("cpu_warn"), "40, mine, or 70");
        desk.set("memory_warn", Some(50), true).unwrap();
        assert!(!desk.meter().on);
        desk.turn(true).unwrap();
        desk.read_at(0);
        assert_eq!(desk.levels(), ["warn"]);
        let mine = values(&[("cpu_warn", number(40)), ("memory_warn", number(50))]);
        assert_eq!(kept_in(&store), with_settings_of(mine));
    }

    fn with_settings_of(settings: plinth_domain::Values) -> OnePlugin {
        OnePlugin {
            settings,
            ..OnePlugin::default()
        }
    }

    // --- C25: who says each number ---

    /// With a template that has limits and with one that has none, going from one to the other
    /// and back.
    #[test]
    fn mine_wins_over_the_template() {
        let (desk, _) = Desk::alone("wins", "night/", &[("cpu_warn", number(50))]);
        desk.readings.set_cpu_load(Ok(Some(55)));
        for (turn, (key, warn, alarm)) in (0..).zip([
            ("night/", "50, mine, or 60", "75, of Night"),
            ("plain.yaml", "50, mine, or 70", "80, built-in"),
            ("night/", "50, mine, or 60", "75, of Night"),
        ]) {
            desk.switch(key);
            assert_eq!(desk.said("cpu_warn"), warn, "{key}");
            assert_eq!(desk.said("cpu_alarm"), alarm, "{key}");
            assert_eq!(desk.said("memory_warn"), "85, built-in", "{key}");
            // 55 is over mine, and under any other.
            desk.read_at(turn * 2000);
            assert_eq!(desk.levels(), ["warn"], "{key}");
        }
    }

    #[test]
    fn taking_mine_away_goes_back_to_the_template() {
        let (desk, store) = Desk::alone("away", "night/", &[("cpu_warn", number(50))]);
        desk.readings.set_cpu_load(Ok(Some(65)));
        desk.set("cpu_warn", None, true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "60, of Night");
        desk.read_at(0);
        assert_eq!(desk.levels(), ["warn"]);
        assert_eq!(kept_in(&store), OnePlugin::default());

        // Without one of the template, what it comes with.
        desk.switch("plain.yaml");
        desk.set("cpu_warn", Some(50), true).unwrap();
        desk.read_at(100);
        assert_eq!(desk.levels(), ["warn"]);
        desk.set("cpu_warn", None, true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "70, built-in");
        desk.read_at(200);
        assert_eq!(desk.levels(), ["ok"]);
        // Once more, there is nothing to take away.
        desk.set("cpu_warn", None, true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "70, built-in");
    }

    /// The same number as the one there was is the user's all the same: it stays when the
    /// template changes.
    #[test]
    fn mine_that_is_as_it_comes_is_mine() {
        let (desk, _) = Desk::alone("same", "plain.yaml", &[]);
        desk.set("cpu_warn", Some(70), true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "70, mine, or 70");
        desk.switch("night/");
        assert_eq!(desk.said("cpu_warn"), "70, mine, or 60");
    }

    /// A device may have another template, and it says nothing here.
    #[test]
    fn where_a_number_comes_from_is_of_the_template_on_this_computer() {
        let on = ("plain.yaml", ["night/"]);
        let desk = Desk::new("whose", plinths_own(), in_memory(), (on.0, &on.1));
        assert_eq!(desk.said("cpu_warn"), "70, built-in");
        desk.readings.set_cpu_load(Ok(Some(65)));
        desk.read_at(0);
        assert_eq!(desk.levels(), ["ok", "warn"]);
    }

    /// In the language of Plinth, as the rest of the window calls it.
    #[test]
    fn the_template_is_called_as_in_the_rest_of_the_window() {
        let (desk, _) = Desk::alone("title", "night/", &[]);
        let titled = template("{}", &[&[CPU]]).replace("\"{}\"", r#"{ en: "Night", es: "Noche" }"#);
        write(&desk.root, "user/night/template.yaml", &titled);
        for (language, title) in [(ENGLISH, "Night"), (UiLanguage::Spanish, "Noche")] {
            let meter = desk.meter_in(language);
            assert_eq!(meter.settings[0].from_title.as_deref(), Some(title));
            let title = title.to_string();
            assert_eq!(meter.used_by[0], UsedByDto { title, buttons: 1 });
        }
    }

    // --- C26: two numbers that cross ---

    /// Mine stays, and the one of the template or the one it comes with is moved next to it,
    /// with what it was. The brain has them so too.
    #[test]
    fn mine_stays_and_the_one_of_the_template_moves() {
        type Mine<'a> = &'a [(&'a str, i32)];
        let cases: [(Mine<'_>, &str, [&str; 2]); 12] = [
            // Over that of the template, and at it.
            (
                &[("cpu_warn", 90)],
                OF_NIGHT,
                ["90, mine, or 60", "91, of Night, was 75"],
            ),
            (
                &[("cpu_warn", 75)],
                OF_NIGHT,
                ["75, mine, or 60", "76, of Night, was 75"],
            ),
            (
                &[("cpu_warn", 74)],
                OF_NIGHT,
                ["74, mine, or 60", "75, of Night"],
            ),
            // And under it.
            (
                &[("cpu_alarm", 40)],
                OF_NIGHT,
                ["39, of Night, was 60", "40, mine, or 75"],
            ),
            (
                &[("cpu_alarm", 60)],
                OF_NIGHT,
                ["59, of Night, was 60", "60, mine, or 75"],
            ),
            // The same with those it comes with, also if the template has the other.
            (
                &[("cpu_warn", 85)],
                "{}",
                ["85, mine, or 70", "86, built-in, was 80"],
            ),
            (
                &[("cpu_alarm", 50)],
                "{}",
                ["49, built-in, was 70", "50, mine, or 80"],
            ),
            (
                &[("cpu_warn", 85)],
                "{ cpu_warn: 60 }",
                ["85, mine, or 60", "86, built-in, was 80"],
            ),
            // At the ends.
            (
                &[("cpu_warn", 99)],
                OF_NIGHT,
                ["99, mine, or 60", "100, of Night, was 75"],
            ),
            (
                &[("cpu_alarm", 11)],
                OF_NIGHT,
                ["10, of Night, was 60", "11, mine, or 75"],
            ),
            (
                &[("cpu_warn", 10)],
                OF_NIGHT,
                ["10, mine, or 60", "75, of Night"],
            ),
            // With both of the user none is of the template.
            (
                &[("cpu_warn", 90), ("cpu_alarm", 91)],
                OF_NIGHT,
                ["90, mine, or 60", "91, mine, or 75"],
            ),
        ];
        for (mine, of_night, expected) in cases {
            let what = format!("{mine:?} over {of_night}");
            let mine: Vec<_> = mine.iter().map(|(id, n)| (*id, number(*n))).collect();
            let (desk, store) = Desk::alone("cross", "plain.yaml", &mine);
            write_limits(&desk.root, of_night);
            desk.switch("night/");
            assert_eq!(
                ["cpu_warn", "cpu_alarm"].map(|id| desk.said(id)),
                expected,
                "{what}"
            );
            assert_eq!(desk.said("memory_warn"), "85, built-in", "{what}");

            // As the page says it is, the key has it.
            let value = |place: usize| match desk.meter().settings[place].value {
                ParamDto::Number(n) => u8::try_from(n).unwrap(),
                ref other => panic!("{other:?}"),
            };
            let (warn, alarm) = (value(0), value(1));
            for (turn, (load, level)) in (0..).zip([
                (warn - 1, "ok"),
                (warn, "warn"),
                (alarm - 1, "warn"),
                (alarm, "alarm"),
            ]) {
                desk.readings.set_cpu_load(Ok(Some(load)));
                desk.read_at(turn * 2000);
                assert_eq!(desk.levels(), [level], "{what}, at {load}");
            }
            // What was moved is not the user's: nothing of it is kept.
            assert_eq!(store.saves(), 0, "{what}");
        }
    }

    /// A file somebody wrote by hand can have both of the user crossed, and a page that was late
    /// can ask for it. Whatever is done with it, the warning is under the alarm, here and in the
    /// brain.
    #[test]
    fn both_of_mine_never_cross() {
        let by_hand = [("cpu_warn", number(90)), ("cpu_alarm", number(80))];
        let (by_hand, _) = Desk::alone("by-hand", "night/", &by_hand);
        let (late, _) = Desk::alone("late", "night/", &[("cpu_alarm", number(50))]);
        let _ = late.set("cpu_warn", Some(60), true);
        let (later, _) = Desk::alone("later", "night/", &[("cpu_warn", number(50))]);
        let _ = later.set("cpu_alarm", Some(40), true);
        for desk in [by_hand, late, later] {
            let settings = desk.meter().settings;
            let [ParamDto::Number(warn), ParamDto::Number(alarm)] =
                [&settings[0].value, &settings[1].value]
            else {
                panic!("{settings:?}");
            };
            assert!(warn < alarm, "{warn} and {alarm}");
            desk.readings
                .set_cpu_load(Ok(Some(u8::try_from(*warn).unwrap())));
            desk.read_at(0);
            assert_eq!(desk.levels(), ["warn"], "{warn} and {alarm}");
        }
    }

    // --- C28: what is kept ---

    /// With the files of Plinth, and everything of it made again.
    #[test]
    fn what_was_chosen_is_there_after_a_restart() {
        let data =
            std::env::temp_dir().join(format!("plinth-plugins-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let again = || {
            let store = FsPluginStore::in_dir(&DataDir::test(&data).unwrap());
            Desk::new("again", plinths_own(), Arc::new(store), ("night/", &[]))
        };
        let desk = again();
        desk.set("cpu_warn", Some(40), true).unwrap();
        desk.turn(false).unwrap();
        drop(desk);

        let desk = again();
        assert!(!desk.meter().on);
        assert_eq!(desk.said("cpu_warn"), "40, mine, or 60");
        desk.read_at(0);
        assert_eq!(desk.numbers(), ["-"]);
        desk.turn(true).unwrap();
        drop(desk);

        let desk = again();
        assert!(desk.meter().on);
        desk.read_at(0);
        assert_eq!(
            (desk.numbers(), desk.levels()),
            (vec!["46".into()], vec!["warn".into()])
        );
        drop(desk);

        // A broken one is no reason not to start.
        std::fs::write(data.join("plugins.json"), "{").unwrap();
        let desk = again();
        assert!(desk.meter().on);
        assert_eq!(desk.said("cpu_warn"), "60, of Night");
        desk.set("cpu_warn", Some(45), true).unwrap();
        drop(desk);
        assert_eq!(again().said("cpu_warn"), "45, mine, or 60");
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_save_that_fails_changes_nothing() {
        let (desk, store) = Desk::alone("fails", "night/", &[("cpu_warn", number(40))]);
        desk.read_at(0);
        let (before, kept) = (desk.meter(), store.kept());
        store.set_unwritable(true);
        desk.paired.told();
        let all: [&dyn Fn() -> Result<(), PluginError>; 4] = [
            &|| desk.set("cpu_warn", Some(50), true),
            &|| desk.set("cpu_warn", None, true),
            &|| desk.set("memory_warn", Some(50), true),
            &|| desk.turn(false),
        ];
        for (n, change) in (1..).zip(all) {
            let why = change().expect_err("it cannot be kept");
            let PluginError::Store(why) = why else {
                panic!("{why:?}");
            };
            assert_eq!(why.file, "plugins.json");
            assert!(matches!(why.problem, StoreProblem::NotWritten(_)), "{why}");
            assert_eq!(desk.meter(), before, "{n}");
            assert_eq!(store.kept(), kept, "{n}");
            desk.read_at(n * 2000);
            assert_eq!(
                (desk.numbers(), desk.levels()),
                (vec!["46".into()], vec!["warn".into()])
            );
        }
        // And later it can be.
        store.set_unwritable(false);
        desk.set("cpu_warn", Some(50), true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "50, mine, or 60");
    }

    /// While `+` or `−` is held the panels follow, and the file is written once, at the end.
    #[test]
    fn while_it_is_held_only_the_panels_change() {
        let store = in_memory();
        let on = ("plain.yaml", ["plain.yaml"]);
        let desk = Desk::new(
            "held",
            plinths_own(),
            Arc::clone(&store) as _,
            (on.0, &on.1),
        );
        desk.read_at(0);
        for (ms, warn, level) in [(100, 47, "ok"), (200, 46, "warn"), (300, 45, "warn")] {
            desk.set("cpu_warn", Some(warn), false).unwrap();
            desk.read_at(ms);
            assert_eq!(desk.levels(), [level; 2], "{warn}");
            assert_eq!(desk.said("cpu_warn"), format!("{warn}, mine, or 70"));
        }
        assert_eq!((store.saves(), store.kept()), (0, PluginPrefs::default()));
        desk.set("cpu_warn", Some(45), true).unwrap();
        assert_eq!(store.saves(), 1);
        assert_eq!(kept_in(&store), with_settings(&[("cpu_warn", number(45))]));
        desk.read_at(400);
        assert_eq!(desk.levels(), ["warn"; 2]);
    }

    /// What is held and cannot be kept goes back to what there was, in the panels too.
    #[test]
    fn what_was_held_and_cannot_be_kept_goes_back() {
        let (desk, store) = Desk::alone("held-fails", "plain.yaml", &[("cpu_warn", number(60))]);
        desk.read_at(0);
        store.set_unwritable(true);
        desk.set("cpu_warn", Some(40), false).unwrap();
        desk.read_at(100);
        assert_eq!(desk.levels(), ["warn"]);
        desk.paired.told();
        assert!(desk.set("cpu_warn", Some(40), true).is_err());
        assert_eq!(desk.said("cpu_warn"), "60, mine, or 70");
        assert_eq!(desk.paired.told(), [(0, Changed::Readings)]);
        desk.read_at(200);
        assert_eq!(desk.levels(), ["ok"]);
    }

    /// The window can go with the button still down: what was only seen is of nobody.
    #[test]
    fn what_was_only_held_is_not_kept_with_another_change() {
        let (desk, store) = Desk::alone("held-only", "plain.yaml", &[]);
        desk.set("cpu_warn", Some(40), false).unwrap();
        desk.set("memory_warn", Some(50), true).unwrap();
        assert_eq!(
            kept_in(&store),
            with_settings(&[("memory_warn", number(50))])
        );
        assert_eq!(desk.said("cpu_warn"), "70, built-in");
    }

    /// A store in which the first to write waits for somebody else to come in, and sees whether
    /// it did: with the turn taken nobody can.
    #[derive(Default)]
    struct Crowded {
        inside: InMemoryPlugins,
        now: AtomicUsize,
        crossed: AtomicBool,
        waited: AtomicBool,
        came: (Mutex<bool>, Condvar),
    }

    impl Crowded {
        fn visit<R>(&self, is_write: bool, visit: impl FnOnce() -> R) -> R {
            if self.now.fetch_add(1, Ordering::SeqCst) > 0 {
                self.crossed.store(true, Ordering::SeqCst);
                *self.came.0.lock().unwrap() = true;
                self.came.1.notify_all();
            }
            if is_write && !self.waited.swap(true, Ordering::SeqCst) {
                let came = self.came.0.lock().unwrap();
                let long = Duration::from_millis(300);
                let _ = self.came.1.wait_timeout_while(came, long, |came| !*came);
            }
            let answer = visit();
            self.now.fetch_sub(1, Ordering::SeqCst);
            answer
        }
    }

    impl PluginStore for Crowded {
        fn load(&self) -> Result<PluginPrefs, StoreError> {
            self.visit(false, || self.inside.load())
        }

        fn save(&self, prefs: &PluginPrefs) -> Result<(), StoreError> {
            self.visit(true, || self.inside.save(prefs))
        }
    }

    #[test]
    fn two_changes_at_once_are_both_kept() {
        let store = Arc::new(Crowded::default());
        let on = ("plain.yaml", ["plain.yaml"]);
        let desk = Desk::new(
            "crowd",
            plinths_own(),
            Arc::clone(&store) as _,
            (on.0, &on.1),
        );
        let all = [
            ("cpu_warn", 20),
            ("cpu_alarm", 30),
            ("memory_warn", 40),
            ("memory_alarm", 50),
        ];
        let (kept, panels, screen) = (&desk.kept, &desk.paired.panels, &desk.screen);
        std::thread::scope(|scope| {
            for (setting, n) in all {
                scope.spawn(move || {
                    let value = Some(ParamDto::Number(n));
                    set_setting(
                        kept,
                        (METER, setting),
                        value,
                        true,
                        (screen, &|_| {}),
                        panels,
                    )
                    .unwrap();
                });
            }
        });
        assert!(
            !store.crossed.load(Ordering::SeqCst),
            "two were in it at once"
        );
        let mine: Vec<_> = all.iter().map(|(id, n)| (*id, number(*n))).collect();
        assert_eq!(kept_in(&store.inside), with_settings(&mine));
        // The last one to get to a panel is the last one of all.
        desk.read_at(0);
        assert_eq!(desk.levels(), ["alarm"; 2]);
        for (setting, n) in all {
            assert!(
                desk.said(setting).starts_with(&format!("{n}, mine")),
                "{setting}"
            );
        }
    }

    #[test]
    fn a_value_it_cannot_have_is_not_used() {
        for wrong in [
            number(9),
            number(100),
            number(i32::MAX),
            ParamValue::Flag(true),
            choice("high"),
        ] {
            let (desk, _) = Desk::alone("out-of-range", "night/", &[("cpu_warn", wrong.clone())]);
            assert_eq!(desk.said("cpu_warn"), "60, of Night", "{wrong:?}");
            desk.readings.set_cpu_load(Ok(Some(65)));
            desk.read_at(0);
            assert_eq!(desk.levels(), ["warn"], "{wrong:?}");
        }

        let (desk, store) = Desk::alone("refused", "night/", &[]);
        let before = desk.meter();
        for (id, setting, value) in [
            (METER, "cpu_warn", ParamDto::Number(9)),
            (METER, "cpu_warn", ParamDto::Number(100)),
            (METER, "cpu_warn", ParamDto::Flag(true)),
            (METER, "cpu_warn", ParamDto::Choice("high".into())),
            (METER, "gpu_warn", ParamDto::Number(50)),
            (METER, "", ParamDto::Number(50)),
            ("my-clock", "cpu_warn", ParamDto::Number(50)),
            ("../..", "cpu_warn", ParamDto::Number(50)),
        ] {
            for keep in [false, true] {
                let done = desk.give(id, setting, Some(value.clone()), keep);
                assert_eq!(done, Err(PluginError::NotThere), "{id} {setting} {value:?}");
            }
        }
        let gone = desk.with_screen(|screen| {
            set_on(&desk.kept, "my-clock", false, screen, &desk.paired.panels)
        });
        assert_eq!(gone, Err(PluginError::NotThere));
        assert_eq!(desk.meter(), before);
        assert_eq!(store.saves(), 0);
    }

    /// What this Plinth does not know goes on in what is kept.
    #[test]
    fn what_was_chosen_of_another_plugin_stays() {
        let clock = WidgetName::new("my-clock").unwrap();
        let of_the_clock = OnePlugin {
            off: true,
            ..with_settings(&[("seconds", ParamValue::Flag(true))])
        };
        let mut prefs = of_the_meter(with_settings(&[("gpu_warn", number(50))]));
        prefs.plugins.insert(clock.clone(), of_the_clock.clone());
        let store = Arc::new(InMemoryPlugins::new(prefs));
        let on = ("plain.yaml", &[][..]);
        let desk = Desk::new("another", plinths_own(), Arc::clone(&store) as _, on);
        desk.set("cpu_warn", Some(50), true).unwrap();
        desk.turn(false).unwrap();
        desk.turn(true).unwrap();
        assert_eq!(store.kept().plugins[&clock], of_the_clock);
        let mine = [("cpu_warn", number(50)), ("gpu_warn", number(50))];
        assert_eq!(kept_in(&store), with_settings(&mine));
    }

    // --- C16: one that fails ---

    /// With a brain of the test, which fails while `fails` says so.
    fn failing(
        test: &str,
        store: &Arc<InMemoryPlugins>,
        on: (&str, &[&str]),
    ) -> (Desk, Arc<FakeWidgets>, Arc<AtomicBool>) {
        let widgets = Arc::new(FakeWidgets::new());
        let fails = Arc::new(AtomicBool::new(true));
        let is_bad = Arc::clone(&fails);
        widgets.set_brain(move |ask| {
            if is_bad.load(Ordering::SeqCst) {
                return Err(WidgetError::Crashed(TRAP.into()));
            }
            Ok(FakeWidgets::measured(ask))
        });
        let desk = Desk::new(test, Arc::clone(&widgets) as _, Arc::clone(store) as _, on);
        (desk, widgets, fails)
    }

    /// What the interpreter says, which is for the log alone.
    const TRAP: &str = "wasm trap: unreachable at 0x1f";

    #[test]
    fn three_failures_turn_it_off_and_say_why() {
        let store = in_memory();
        let (desk, widgets, fails) = failing("three", &store, ("plain.yaml", &["night/"]));
        // Only this computer, to count them one by one.
        let round = |turn: u64| {
            let now = desk.start + Duration::from_millis(turn * 2000);
            desk.screen.lock().unwrap().read_due(now);
            desk.stop_failed()
        };
        desk.paired.told();
        assert_eq!(round(0), []);
        assert_eq!(round(1), []);
        assert!(desk.meter().on);
        assert_eq!(desk.meter().stopped, None);

        let said = round(2);
        assert_eq!(said.len(), 1, "{said:?}");
        let meter = desk.meter();
        assert_eq!(said[0].name, meter.name);
        assert!(!meter.on);
        assert_eq!(meter.stopped.as_ref(), Some(&said[0].reason));
        assert!(kept_in(&store).stopped.is_some());
        let told: BTreeSet<u8> = desk.paired.told().into_iter().map(|(n, _)| n).collect();
        assert_eq!(told, [0, 1].into(), "both panels have it");

        // It is not asked any more, nor said again, in neither.
        let asked = widgets.asks().len();
        for turn in 3..7 {
            desk.read_at(turn * 2000);
            assert_eq!(desk.stop_failed(), [], "{turn}");
            assert_eq!(desk.numbers(), ["-"; 2]);
        }
        assert_eq!(widgets.asks().len(), asked);

        // On again, it is tried again: if it fails as before, it stops at the third.
        desk.turn(true).unwrap();
        assert_eq!((desk.meter().on, desk.meter().stopped), (true, None));
        assert_eq!(kept_in(&store), OnePlugin::default());
        assert_eq!(round(7), []);
        assert_eq!(round(8), []);
        assert_eq!(round(9), said);
        assert!(!desk.meter().on);

        // And if it does not, it goes on.
        fails.store(false, Ordering::SeqCst);
        desk.turn(true).unwrap();
        for turn in 10..16 {
            assert_eq!(round(turn), []);
        }
        assert!(desk.meter().on);
        assert_eq!(desk.numbers()[0], "46");
    }

    /// In a row, and not in all: a good one in the middle and it starts over.
    #[test]
    fn three_that_are_not_in_a_row_stop_nothing() {
        let store = in_memory();
        let (desk, _, fails) = failing("not-in-a-row", &store, ("plain.yaml", &[]));
        for (turn, is_bad) in (0..).zip([true, true, false, true, true, false, true]) {
            fails.store(is_bad, Ordering::SeqCst);
            // Another number, so that it is asked.
            desk.readings.set_cpu_load(Ok(Some(40 + turn)));
            desk.read_at(u64::from(turn) * 2000);
            assert_eq!(desk.stop_failed(), [], "{turn}");
        }
        assert!(desk.meter().on);
        assert_eq!(store.saves(), 0);
    }

    /// Two in one panel and one in another are three, and it is said once.
    #[test]
    fn the_failures_of_every_panel_count_together() {
        let store = in_memory();
        let on = ["night/", "plain.yaml"];
        let (desk, widgets, _) = failing("together", &store, ("plain.yaml", &on));
        desk.read_at(0);
        assert_eq!(widgets.asks().len(), 3);
        assert_eq!(desk.stop_failed().len(), 1);
        assert_eq!(desk.stop_failed(), []);
        assert_eq!(store.saves(), 1);
        for turn in 1..4 {
            desk.read_at(turn * 2000);
            assert_eq!(desk.stop_failed(), []);
        }
        assert_eq!(widgets.asks().len(), 3);
    }

    #[test]
    fn one_that_stopped_is_stopped_after_a_restart() {
        let store = in_memory();
        let (desk, _, _) = failing("stopped-again", &store, ("plain.yaml", &["plain.yaml"]));
        desk.read_at(0);
        desk.read_at(2000);
        let said = desk.stop_failed();
        assert_eq!(said.len(), 1);
        drop(desk);

        let (desk, widgets, fails) = failing("stopped-again", &store, ("plain.yaml", &[]));
        let meter = desk.meter();
        assert_eq!(
            (meter.on, meter.stopped.as_ref()),
            (false, Some(&said[0].reason))
        );
        for turn in 0..4 {
            desk.read_at(turn * 2000);
            assert_eq!(desk.stop_failed(), [], "it was said already");
        }
        assert_eq!(widgets.asks(), vec![]);
        fails.store(false, Ordering::SeqCst);
        desk.turn(true).unwrap();
        desk.read_at(8000);
        assert_eq!(desk.numbers(), ["46"]);
    }

    /// It is off all the same, until Plinth closes.
    #[test]
    fn one_that_stops_and_cannot_be_kept_is_off_all_the_same() {
        let store = in_memory();
        store.set_unwritable(true);
        let (desk, widgets, _) = failing("unkept", &store, ("plain.yaml", &[]));
        let said: Vec<_> = (0..6)
            .flat_map(|turn| {
                desk.read_at(turn * 2000);
                desk.stop_failed()
            })
            .collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(!desk.meter().on);
        assert_eq!(widgets.asks().len(), 3);
    }

    /// One the user turned off is off, and it did not fail.
    #[test]
    fn turning_off_one_that_stopped_forgets_why() {
        let stopped = of_the_meter(OnePlugin {
            stopped: Some(Stopped {
                why: WidgetError::OutOfTime,
            }),
            ..OnePlugin::default()
        });
        let store = Arc::new(InMemoryPlugins::new(stopped));
        let on = ("plain.yaml", &[][..]);
        let desk = Desk::new("off-stopped", plinths_own(), Arc::clone(&store) as _, on);
        assert!(!desk.meter().on);
        desk.turn(true).unwrap();
        desk.turn(false).unwrap();
        assert_eq!((desk.meter().on, desk.meter().stopped), (false, None));
    }

    /// In words of anybody, in every language, and with nothing of what the interpreter says.
    #[test]
    fn why_it_stopped_is_said_for_anybody() {
        for why in [
            WidgetError::OutOfTime,
            WidgetError::OutOfMemory,
            WidgetError::BadAnswer(TRAP.into()),
            WidgetError::Crashed(TRAP.into()),
        ] {
            let stopped = of_the_meter(OnePlugin {
                stopped: Some(Stopped { why: why.clone() }),
                ..OnePlugin::default()
            });
            let store = Arc::new(InMemoryPlugins::new(stopped));
            let desk = Desk::new("why", plinths_own(), store, ("plain.yaml", &[]));
            let all = UiLanguage::ALL.map(|language| desk.meter_in(language).stopped.unwrap());
            let different: BTreeSet<&String> = all.iter().collect();
            assert_eq!(different.len(), all.len(), "{why:?}: {all:?}");
            for said in &all {
                let lower = said.to_lowercase();
                for word in [
                    "wasm",
                    "trap",
                    "0x",
                    "crashed",
                    "outof",
                    "badanswer",
                    "json",
                    "fuel",
                ] {
                    assert!(!lower.contains(word), "{said}");
                }
                assert!(said.chars().count() > 8, "{said}");
            }
        }
    }

    // --- C29: who uses it ---

    /// Every template Plinth knows, on a panel or not: its own first, each with all its keys,
    /// also those in a folder. One that does not load is not there, and takes none away.
    #[test]
    fn used_by_counts_the_keys_of_each_template() {
        let (desk, _) = Desk::alone("used-by", "plain.yaml", &[]);
        let root = &desk.root;
        write(
            root,
            "builtin/own.yaml",
            &template("Of Plinth", &[&[CPU, RAM, PLAIN], &[CPU2]]),
        );
        write(
            root,
            "builtin/none.yaml",
            &template("Without it", &[&[PLAIN]]),
        );
        let in_folder = template("In a folder", &[&[CPU, OPENS]]).replace(
            "sidebar:",
            &format!(
                "folders:\n  - id: more\n    pages:\n      - id: first\n        components:\n          - {{ {RAM} }}\n          - {{ {BACK} }}\nsidebar:"
            ),
        );
        write(root, "user/folder.yaml", &in_folder);
        let another = CPU.replace(METER, "my-clock");
        write(
            root,
            "user/another.yaml",
            &template("Of another", &[&[&another]]),
        );
        write(
            root,
            "user/broken.yaml",
            &format!("{}\nnothing: of this", template("Broken", &[&[CPU]])),
        );
        write(root, "user/no-yaml.yaml", "{");

        let used_by = |desk: &Desk| -> Vec<(String, usize)> {
            let all = desk.meter().used_by.into_iter();
            all.map(|one| (one.title, one.buttons)).collect()
        };
        let mut all = used_by(&desk);
        assert_eq!(all.first(), Some(&("Of Plinth".to_string(), 3)));
        all.sort();
        let expected = [
            ("In a folder", 2),
            ("Night", 1),
            ("Of Plinth", 3),
            ("Plain", 1),
        ];
        assert_eq!(all, expected.map(|(title, n)| (title.to_string(), n)));

        // Also while it is off.
        desk.turn(false).unwrap();
        assert_eq!(used_by(&desk).len(), 4);
        // As they are now, and not as they were.
        std::fs::remove_file(root.join("builtin/own.yaml")).unwrap();
        assert_eq!(used_by(&desk).len(), 3);
    }

    const CPU2: &str = r#"id: cpu_again, position: { row: 1, col: 0 }, label: "CPU", widget: { name: performance-meter, look: bar }"#;
    const OPENS: &str = r#"id: more_of_it, position: { row: 0, col: 2 }, action: "app.open_folder:more", label: "More""#;
    const BACK: &str =
        r#"id: back, position: { row: 0, col: 2 }, action: "app.back", label: "Back""#;

    // --- C23: what there is to know of each ---

    /// Without any, the section has nothing to list.
    #[test]
    fn with_no_plugins_there_are_none() {
        let on = ("plain.yaml", &[][..]);
        let desk = Desk::new("none", Arc::new(NoWidgets), in_memory(), on);
        let all = plugins_now(&desk.kept, &desk.folders, &desk.screen, ENGLISH);
        assert_eq!(all, []);
    }

    /// The file of what the pages are tried with, relative to this crate.
    const FIXTURE: &str = "../../ui/src/testing/fixtures/plugins.json";

    /// What the page is sent, as the fake backend of the UI answers it: the meter as it comes, in
    /// each language, why it stopped, and what its numbers say with each choice of the user.
    #[test]
    fn what_the_page_gets_is_what_its_tests_have() {
        let (desk, _) = Desk::alone("fixture", "plain.yaml", &[]);
        for file in ["plain.yaml", "night/template.yaml"] {
            std::fs::remove_file(desk.root.join("user").join(file)).unwrap();
        }
        let in_each = |desk: &Desk| -> Value {
            let all = UiLanguage::ALL.map(|language| {
                let meter = serde_json::to_value(desk.meter_in(language)).unwrap();
                (language.tag().to_string(), meter)
            });
            Value::Object(all.into_iter().collect())
        };
        let as_it_comes = in_each(&desk);

        let mut stopped = serde_json::Map::new();
        for (name, why) in [
            ("outOfTime", WidgetError::OutOfTime),
            ("outOfMemory", WidgetError::OutOfMemory),
            ("failed", WidgetError::Crashed(TRAP.into())),
        ] {
            let prefs = of_the_meter(OnePlugin {
                stopped: Some(Stopped { why }),
                ..OnePlugin::default()
            });
            let store = Arc::new(InMemoryPlugins::new(prefs));
            let desk = Desk::new("fixture-stop", plinths_own(), store, ("plain.yaml", &[]));
            let Value::Object(all) = in_each(&desk) else {
                unreachable!()
            };
            for (tag, mut meter) in all {
                assert_eq!(meter["on"], false);
                let said = meter["stopped"].take();
                let of_tag = stopped.entry(tag).or_insert_with(|| json!({}));
                of_tag[name] = said;
            }
        }

        let choices = [
            (
                "mine over the template",
                json!({ "cpu_warn": 50 }),
                json!({ "cpu_warn": 60, "cpu_alarm": 75 }),
            ),
            (
                "mine over that of the template",
                json!({ "cpu_warn": 90 }),
                json!({ "cpu_warn": 60, "cpu_alarm": 75 }),
            ),
            (
                "mine under that of the template",
                json!({ "cpu_alarm": 40 }),
                json!({ "cpu_warn": 60, "cpu_alarm": 75 }),
            ),
            (
                "mine over the one it comes with",
                json!({ "memory_warn": 97 }),
                json!({}),
            ),
            (
                "those of the template cross",
                json!({}),
                json!({ "cpu_warn": 90 }),
            ),
            (
                "both of mine cross",
                json!({ "cpu_warn": 90, "cpu_alarm": 80 }),
                json!({}),
            ),
            (
                "out of range",
                json!({ "cpu_warn": 5, "cpu_alarm": 101 }),
                json!({ "memory_warn": 9 }),
            ),
        ];
        let choices: Vec<Value> = choices
            .into_iter()
            .map(|(name, mine, of_template)| {
                let of_mine = mine.as_object().unwrap().iter();
                let of_mine = of_mine.map(|(id, n)| {
                    let n = i32::try_from(n.as_i64().unwrap()).unwrap();
                    (word(id), number(n))
                });
                let store = Arc::new(InMemoryPlugins::new(of_the_meter(with_settings_of(
                    of_mine.collect(),
                ))));
                let on = ("plain.yaml", &[][..]);
                let desk = Desk::new("fixture-choice", plinths_own(), store, on);
                write_limits(&desk.root, &of_template.to_string());
                desk.switch("night/");
                let settings = serde_json::to_value(desk.meter().settings).unwrap();
                json!({ "name": name, "mine": mine, "template": of_template, "settings": settings })
            })
            .collect();

        let now = json!({ "asItComes": as_it_comes, "stopped": stopped, "choices": choices });
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
        if std::env::var_os("PLINTH_UPDATE_FIXTURES").is_some() {
            let text = serde_json::to_string_pretty(&now).unwrap() + "\n";
            std::fs::write(&path, text).unwrap();
            return;
        }
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            now, kept,
            "run PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --lib plugins::tests::what_the_page"
        );
    }

    // --- Closed with a button held down ---

    /// What was seen on the panel is what is kept, and once: with nothing held there is nothing
    /// to write.
    #[test]
    fn closing_the_settings_keeps_what_was_held() {
        let (desk, store) = Desk::alone("closed", "plain.yaml", &[("memory_warn", number(50))]);
        let close = || {
            let panels = &desk.paired.panels;
            desk.with_screen(|screen| keep_held(&desk.kept, screen, panels))
        };
        close().unwrap();
        assert_eq!(store.saves(), 0, "nothing was held");

        desk.set("cpu_warn", Some(71), false).unwrap();
        desk.set("cpu_warn", Some(72), false).unwrap();
        assert_eq!(store.saves(), 0);
        close().unwrap();
        let both = [("cpu_warn", number(72)), ("memory_warn", number(50))];
        assert_eq!(kept_in(&store), with_settings(&both));
        assert_eq!(desk.said("cpu_warn"), "72, mine, or 70");
        assert_eq!(store.saves(), 1);
        close().unwrap();
        assert_eq!(store.saves(), 1, "it was kept already");

        // And the next change goes over it.
        desk.set("cpu_alarm", Some(90), true).unwrap();
        assert_eq!(kept_in(&store).settings.len(), 3);

        // One that was let go in time is kept by that, and once.
        let before = store.saves();
        desk.set("cpu_warn", Some(73), false).unwrap();
        desk.set("cpu_warn", Some(73), true).unwrap();
        close().unwrap();
        assert_eq!(store.saves(), before + 1);
    }

    /// The panels never show what is not in the file: it would be lost with the next restart.
    #[test]
    fn what_was_held_as_the_settings_closed_and_cannot_be_kept_goes_back() {
        let (desk, store) = Desk::alone("closed-full", "plain.yaml", &[("cpu_warn", number(40))]);
        desk.read_at(0);
        desk.set("cpu_warn", Some(50), false).unwrap();
        desk.read_at(2000);
        assert_eq!(desk.levels(), ["ok"]);
        store.set_unwritable(true);
        let panels = &desk.paired.panels;
        let why = desk.with_screen(|screen| keep_held(&desk.kept, screen, panels));
        assert!(matches!(why, Err(PluginError::Store(_))), "{why:?}");
        assert_eq!(desk.said("cpu_warn"), "40, mine, or 70");
        desk.read_at(4000);
        assert_eq!(desk.levels(), ["warn"]);
    }

    /// The window is closed in many ways, and the last thing it says is that it is gone. The main
    /// thread, which hears it, writes nothing itself.
    #[test]
    fn the_settings_say_so_as_they_close() {
        let lib = include_str!("lib.rs").replace("\r\n", "\n");
        let (_, settings) = lib
            .split_once("if window.label() == window::SETTINGS_WINDOW_LABEL {")
            .expect("lib.rs hears the settings");
        let (_, gone) = settings
            .split_once("tauri::WindowEvent::Destroyed => {")
            .expect("and that they are gone");
        let (gone, _) = gone.split_once("_ => {}").unwrap();
        assert!(
            gone.contains("plugins::"),
            "what is held is not kept: {gone}"
        );
        assert!(
            !gone.contains("keep_held("),
            "on the main thread it waits for every panel: {gone}"
        );
        // By a function of this file, which does it on a thread of its own and in its turn.
        let here = include_str!("plugins.rs").replace("\r\n", "\n");
        let (here, _) = here.split_once("#[cfg(test)]").unwrap();
        let used: Vec<&str> = here.split("keep_held(").skip(1).collect();
        assert!(used.len() >= 2, "nobody keeps what is held");
    }

    // --- Closed, all of it, with a button held down ---

    /// Plinth ends once it is kept, and not before.
    #[test]
    fn plinth_waits_for_what_was_held_as_it_closes() {
        let is_kept = Arc::new(AtomicBool::new(false));
        let kept = Arc::clone(&is_kept);
        let work = async move {
            let slow = spawn_blocking(move || {
                std::thread::sleep(Duration::from_millis(200));
                kept.store(true, Ordering::SeqCst);
            });
            slow.await.unwrap();
        };
        assert!(is_done_in(Duration::from_secs(60), work));
        assert!(is_kept.load(Ordering::SeqCst));
    }

    /// And it ends all the same if it never is: a disk that does not answer closes nothing.
    #[test]
    fn plinth_does_not_wait_for_ever_as_it_closes() {
        assert!(!is_done_in(
            Duration::from_millis(50),
            std::future::pending()
        ));
    }

    #[test]
    fn plinth_keeps_what_was_held_as_it_ends() {
        let lib = include_str!("lib.rs").replace("\r\n", "\n");
        let (_, end) = lib
            .split_once("if let tauri::RunEvent::Exit = event {")
            .expect("lib.rs hears the end");
        let (end, _) = end.split_once("#[cfg(test)]").unwrap();
        let keys = end.find("leave_all(").expect("the keys are let go");
        let held = end
            .find("plugins::leaving(")
            .expect("and what was held is kept");
        assert!(keys < held, "a key stays down meanwhile: {end}");
    }

    // --- Nobody waits for the others ---

    /// A store in which each write waits until the test says so.
    struct Held {
        entered: Mutex<Sender<()>>,
        go: Mutex<Receiver<()>>,
    }

    impl PluginStore for Held {
        fn load(&self) -> Result<PluginPrefs, StoreError> {
            Ok(PluginPrefs::default())
        }

        fn save(&self, _prefs: &PluginPrefs) -> Result<(), StoreError> {
            self.entered.lock().unwrap().send(()).unwrap();
            let _ = self.go.lock().unwrap().recv();
            Ok(())
        }
    }

    /// The disk may take its time, and the main thread asks for the view of the panel meanwhile.
    #[test]
    fn while_the_file_is_written_every_panel_is_free() {
        let (entered, is_in) = channel();
        let (let_go, go) = channel();
        let store = Arc::new(Held {
            entered: Mutex::new(entered),
            go: Mutex::new(go),
        });
        let on = ("plain.yaml", ["night/", "plain.yaml"]);
        let desk = Desk::new("free", plinths_own(), store, (on.0, &on.1));
        let (kept, panels, screen) = (&desk.kept, &desk.paired.panels, &desk.screen);
        std::thread::scope(|scope| {
            // Gone if this fails, so that the other ends too.
            let let_go = let_go;
            for turn in [true, false] {
                scope.spawn(move || match turn {
                    true => set_on(kept, METER, false, (screen, &|_| {}), panels),
                    false => {
                        let value = Some(ParamDto::Number(40));
                        set_setting(
                            kept,
                            (METER, "cpu_warn"),
                            value,
                            true,
                            (screen, &|_| {}),
                            panels,
                        )
                    }
                });
            }
            for _ in 0..2 {
                // Only if it is never written, which would be for ever.
                is_in.recv_timeout(Duration::from_secs(30)).unwrap();
                assert!(screen.try_lock().is_ok());
                for device in panels.all() {
                    assert!(device.panel.try_lock().is_ok());
                }
                assert!(kept.shown.try_lock().is_ok());
                // Nor does the thread that reads, with nothing that stopped.
                desk.read_at(0);
                assert_eq!(desk.stop_failed(), []);
                let_go.send(()).unwrap();
            }
        });
        assert!(!desk.meter().on);
        assert_eq!(desk.said("cpu_warn"), "40, mine, or 70");
    }

    /// A store that cannot be read until the test says so, as with another program on its file.
    struct Late {
        inside: InMemoryPlugins,
        is_there: AtomicBool,
    }

    impl PluginStore for Late {
        fn load(&self) -> Result<PluginPrefs, StoreError> {
            match self.is_there.load(Ordering::SeqCst) {
                true => self.inside.load(),
                false => Err(StoreError {
                    file: "plugins.json",
                    problem: StoreProblem::Unreadable("it is in use".into()),
                }),
            }
        }

        fn save(&self, prefs: &PluginPrefs) -> Result<(), StoreError> {
            self.inside.save(prefs)
        }
    }

    /// What was chosen is there, though nobody could read it as Plinth started: the next change
    /// goes over it, and not in its place.
    #[test]
    fn what_could_not_be_read_is_not_written_over() {
        let mine = of_the_meter(with_settings(&[("cpu_warn", number(40))]));
        let store = Arc::new(Late {
            inside: InMemoryPlugins::new(mine.clone()),
            is_there: AtomicBool::new(false),
        });
        let on = ("plain.yaml", &[][..]);
        let desk = Desk::new("late", plinths_own(), Arc::clone(&store) as _, on);
        assert_eq!(desk.said("cpu_warn"), "70, built-in");
        let why = desk.set("memory_warn", Some(50), true);
        assert!(matches!(why, Err(PluginError::Store(_))), "{why:?}");
        assert_eq!(store.inside.kept(), mine);

        store.is_there.store(true, Ordering::SeqCst);
        desk.set("memory_warn", Some(50), true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "40, mine, or 70");
        let both = [("cpu_warn", number(40)), ("memory_warn", number(50))];
        assert_eq!(kept_in(&store.inside), with_settings(&both));
    }

    /// And the page says it, in the words of anybody, while what it shows is not what was chosen:
    /// until it is read, which the next change does.
    #[test]
    fn what_could_not_be_read_is_said_on_the_page() {
        let mine = of_the_meter(with_settings(&[("cpu_warn", number(40))]));
        let store = Arc::new(Late {
            inside: InMemoryPlugins::new(mine),
            is_there: AtomicBool::new(false),
        });
        let on = ("plain.yaml", &[][..]);
        let desk = Desk::new("late-said", plinths_own(), Arc::clone(&store) as _, on);
        let unread = |language| serde_json::to_value(desk.meter_in(language)).unwrap();
        for language in UiLanguage::ALL {
            let why = StoreError {
                file: "plugins.json",
                problem: StoreProblem::Unreadable("it is in use".into()),
            };
            let said = language.explain(&Failure::Store(&why));
            assert!(said.contains("plugins.json"), "{said}");
            assert_eq!(unread(language)["unread"], said, "{}", language.tag());
        }
        // Nor does one that is refused take it away.
        desk.set("memory_warn", Some(50), true).unwrap_err();
        assert!(unread(ENGLISH)["unread"].is_string());

        store.is_there.store(true, Ordering::SeqCst);
        desk.set("memory_warn", Some(50), true).unwrap();
        assert_eq!(desk.said("cpu_warn"), "40, mine, or 70");
        assert_eq!(unread(ENGLISH).get("unread"), None);
        // One that could be read has nothing to say, as the fixture of the page has it.
        let (desk, _) = Desk::alone("read", "plain.yaml", &[]);
        let meter = serde_json::to_value(desk.meter()).unwrap();
        assert_eq!(meter.get("unread"), None);
    }

    // --- C16: whoever did not hear it is told ---

    impl Desk {
        /// A round of readings after which the windows are told; gives the events that went out.
        fn round(&self, turn: u64) -> Vec<String> {
            let told = Mutex::new(Vec::new());
            let emit = |event: &str| told.lock().unwrap().push(event.to_string());
            self.read_at(turn * 2000);
            let panels = &self.paired.panels;
            self.with_screen(|screen| tell_stopped(&self.kept, screen, panels, ENGLISH, &emit));
            told.into_inner().unwrap()
        }

        /// What the page of the panel gets when it asks.
        fn heard(&self) -> Vec<PluginStoppedDto> {
            take_untold(&self.kept, &self.screen, ENGLISH)
        }
    }

    fn told_events() -> [String; 2] {
        [PLUGIN_STOPPED_EVENT, SETTINGS_CHANGED_EVENT].map(str::to_string)
    }

    fn of_the_stop() -> [PluginStoppedDto; 1] {
        [PluginStoppedDto {
            name: "Performance Meter".into(),
            reason: "It failed three times in a row.".into(),
        }]
    }

    /// Three keys whose brain always fails stop it in the first round, before the page of the
    /// panel is there to listen.
    #[test]
    fn one_that_stopped_before_the_page_listens_is_told_when_it_asks() {
        let on = ("plain.yaml", ["plain.yaml", "night/"]);
        let (desk, _, _) = failing("unheard", &in_memory(), (on.0, &on.1));
        assert_eq!(desk.round(0), told_events(), "and nobody was listening");
        assert_eq!(desk.heard(), of_the_stop());
        assert_eq!(desk.heard(), []);
    }

    /// The event only says that there is something to ask for, once, also with two panels.
    #[test]
    fn one_that_stops_with_the_page_listening_is_told_once() {
        assert_eq!(PLUGIN_STOPPED_EVENT, "plugin-stopped");
        let on = ("plain.yaml", ["plain.yaml"]);
        let (desk, _, _) = failing("heard", &in_memory(), (on.0, &on.1));
        assert_eq!(desk.heard(), [], "the page asks as it loads");
        let events: Vec<String> = (0..5).flat_map(|turn| desk.round(turn)).collect();
        assert_eq!(events, told_events());
        assert_eq!(desk.heard(), of_the_stop());
        assert_eq!(desk.heard(), []);
    }

    /// The page asks as it loads and as the event comes, which may be at once.
    #[test]
    fn two_that_ask_at_once_are_not_both_told() {
        for turn in 0..20 {
            let on = ("plain.yaml", ["plain.yaml", "night/"]);
            let (desk, _, _) = failing("at-the-same-time", &in_memory(), (on.0, &on.1));
            let (kept, screen) = (&desk.kept, &desk.screen);
            let start = std::sync::Barrier::new(3);
            let told: usize = std::thread::scope(|scope| {
                let ask = || {
                    start.wait();
                    take_untold(kept, screen, ENGLISH).len()
                };
                let asking = [scope.spawn(ask), scope.spawn(ask)];
                start.wait();
                desk.round(0);
                asking.map(|one| one.join().unwrap()).iter().sum()
            });
            // Who asked too soon asks again with the event.
            assert_eq!(told + desk.heard().len(), 1, "{turn}");
        }
    }

    /// A page that is loaded again, and a Plinth that starts again, were told already.
    #[test]
    fn one_that_was_told_is_not_told_again() {
        let store = in_memory();
        let on = ("plain.yaml", ["plain.yaml", "night/"]);
        let (desk, _, _) = failing("told-already", &store, (on.0, &on.1));
        desk.round(0);
        assert_eq!(desk.heard(), of_the_stop());
        assert_eq!(desk.heard(), [], "the page is loaded again");
        assert!(!kept_in(&store).untold);
        assert!(!desk.meter().on, "it is still off");
        drop(desk);
        let (desk, _, _) = failing("told-already", &store, ("plain.yaml", &[]));
        assert_eq!(desk.heard(), []);
        assert!(desk.meter().stopped.is_some());
    }

    /// With the files of Plinth.
    #[test]
    fn one_nobody_heard_of_is_told_after_a_restart() {
        let data =
            std::env::temp_dir().join(format!("plinth-plugins-untold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let again = |on: &[&str]| {
            let store = FsPluginStore::in_dir(&DataDir::test(&data).unwrap());
            let widgets = Arc::new(FakeWidgets::new());
            widgets.set_brain(|_| Err(WidgetError::Crashed(TRAP.into())));
            Desk::new("untold", widgets, Arc::new(store), ("plain.yaml", on))
        };
        let desk = again(&["plain.yaml", "night/"]);
        desk.round(0);
        drop(desk);

        let desk = again(&[]);
        assert_eq!(desk.round(0), Vec::<String>::new());
        assert_eq!(desk.heard(), of_the_stop());
        drop(desk);
        assert_eq!(again(&[]).heard(), []);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// It was seen in Plinth settings, or nobody asks any more.
    #[test]
    fn one_turned_on_before_it_was_told_has_nothing_to_tell() {
        let on = ("plain.yaml", ["plain.yaml", "night/"]);
        let store = in_memory();
        let (desk, _, fails) = failing("on-before", &store, (on.0, &on.1));
        desk.round(0);
        fails.store(false, Ordering::SeqCst);
        desk.turn(true).unwrap();
        assert_eq!(desk.heard(), []);
        // Nor after a restart: nothing is left to tell, and it did not stop.
        assert_eq!(kept_in(&store), OnePlugin::default());
    }

    /// Nobody sees the page of a panel that is off this computer: it is told when it is back.
    #[test]
    fn a_panel_off_this_computer_is_told_when_it_is_back() {
        let on = ("plain.yaml", ["plain.yaml", "night/"]);
        let (desk, _, _) = failing("off-screen", &in_memory(), (on.0, &on.1));
        desk.round(0);
        desk.screen.lock().unwrap().set_on_screen(false);
        assert_eq!(desk.heard(), []);
        desk.screen.lock().unwrap().set_on_screen(true);
        assert_eq!(desk.heard(), of_the_stop());
    }

    /// Told and not kept so, it is not told twice while Plinth is open.
    #[test]
    fn one_that_is_told_and_cannot_be_kept_is_told_once() {
        let store = in_memory();
        let on = ("plain.yaml", ["plain.yaml", "night/"]);
        let (desk, _, _) = failing("told-unkept", &store, (on.0, &on.1));
        store.set_unwritable(true);
        desk.round(0);
        assert_eq!(desk.heard(), of_the_stop());
        assert_eq!(desk.heard(), []);
    }

    /// The other changes are answered with the templates there were: to hold a button down does
    /// not read fifty of them each time.
    #[test]
    fn a_change_reads_no_template_again() {
        let (desk, _) = Desk::alone("once-read", "plain.yaml", &[]);
        assert_eq!(desk.meter().used_by.len(), 2);
        std::fs::remove_file(desk.root.join("user/plain.yaml")).unwrap();
        desk.set("cpu_warn", Some(50), false).unwrap();
        let after = plugins_after(&desk.kept, &desk.folders, &desk.screen, ENGLISH);
        assert_eq!(after[0].used_by.len(), 2);
        assert_eq!(after[0].settings[0].value, ParamDto::Number(50));
        assert_eq!(desk.meter().used_by.len(), 1, "opened again, they are read");
    }

    /// Two that say the same are told apart as in the list of the templates.
    #[test]
    fn two_templates_called_the_same_are_told_apart() {
        let (desk, _) = Desk::alone("the-same", "night/", &[]);
        write(
            &desk.root,
            "user/other.yaml",
            &template("Night", &[&[CPU, RAM]]),
        );
        let meter = desk.meter();
        let named = |title: &str, buttons| UsedByDto {
            title: title.to_string(),
            buttons,
        };
        let expected = [
            named("Night (night/)", 1),
            named("Night (other)", 2),
            named("Plain", 1),
        ];
        assert_eq!(meter.used_by, expected);
        let whose = meter.settings[0].from_title.as_deref();
        assert_eq!(whose, Some("Night (night/)"));
    }
}
