//! Fixture builders for tests: a component or a template in one line, so a
//! new field of `Component` or a new part of `Template` is written here once
//! and not in every test. Only for tests: behind `cfg(test)` or the `testing`
//! feature, never in a production build.

use std::collections::BTreeMap;

use crate::action::{Action, AppAction, LauncherName};
use crate::error::TemplateInvalid;
use crate::image::ImageRef;
use crate::key::{ComponentPosition, SchemaVersion, SidebarSide, VisualProps};
use crate::language::{LanguageEntry, LanguageTag};
use crate::nav::NavIntent;
use crate::show::Show;
use crate::template::{
    AfterPress, Component, ComponentId, Folder, Page, Sidebar, Template, TemplateBuilder,
    TemplateMetadata,
};
use crate::theme::ThemeOverrides;
use crate::view::{FolderId, PageId};
use crate::widget::{ParamValue, Values, WidgetName, WidgetUse, Word};

/// The action `app.launch:<name>`, which opens the launcher `name`; panics
/// if `name` is not a launcher name.
pub fn launch(name: &str) -> Action {
    Action::App(AppAction::Launch(
        LauncherName::new(name).expect("a fixture launcher needs a valid name"),
    ))
}

/// The word `raw` of a widget; panics if it is not one.
pub fn word(raw: &str) -> Word {
    Word::new(raw).unwrap_or_else(|| panic!("`{raw}` is not a word of a widget"))
}

/// The option `raw` as the value of a setting.
pub fn choice(raw: &str) -> ParamValue {
    ParamValue::Choice(word(raw))
}

/// The values `all`, by the names of their settings.
pub fn values(all: &[(&str, ParamValue)]) -> Values {
    all.iter()
        .map(|(id, value)| (word(id), value.clone()))
        .collect()
}

/// The widget `performance-meter` with `params`, with the look it has when none
/// is written.
pub fn performance_meter(params: &[(&str, ParamValue)]) -> WidgetUse {
    WidgetUse {
        name: WidgetName::new("performance-meter").expect("it is a name of a widget"),
        look: None,
        params: values(params),
        hide_value: false,
    }
}

/// A component built step by step. `button(id)` starts at row 0, column 0,
/// one cell, with no label, icon or image, no style of its own, no
/// `disabled_when_locked`, `block_other_presses` nor `stop_on_key`,
/// `app.next_page` as its tap action, no long press, nothing to show, no widget
/// and no languages.
#[derive(Debug, Clone)]
pub struct ComponentBuilder {
    component: Component,
}

impl ComponentBuilder {
    pub fn button(id: &str) -> Self {
        Self {
            component: Component {
                id: ComponentId::new(id),
                position: ComponentPosition {
                    row: 0,
                    col: 0,
                    row_span: 1,
                    col_span: 1,
                },
                visual: VisualProps::default(),
                style: ThemeOverrides::default(),
                tone: None,
                action: Some(Action::App(AppAction::Navigate(NavIntent::NextPage))),
                long_press: None,
                show: None,
                widget: None,
                double_tap: None,
                disabled_when_locked: None,
                block_other_presses: None,
                stop_on_key: None,
                languages: BTreeMap::new(),
            },
        }
    }

    /// Its first cell.
    pub fn at(mut self, row: u16, col: u16) -> Self {
        self.component.position.row = row;
        self.component.position.col = col;
        self
    }

    /// How many rows and columns it covers from its first cell.
    pub fn span(mut self, row_span: u16, col_span: u16) -> Self {
        self.component.position.row_span = row_span;
        self.component.position.col_span = col_span;
        self
    }

    /// The action a tap fires.
    pub fn tap(mut self, action: Action) -> Self {
        self.component.action = Some(action);
        self
    }

    /// No tap: a button that fires nothing when tapped.
    pub fn no_tap(mut self) -> Self {
        self.component.action = None;
        self
    }

    /// The source it shows.
    pub fn show(mut self, show: Show) -> Self {
        self.component.show = Some(show);
        self
    }

    /// The widget it shows.
    pub fn widget(mut self, widget: WidgetUse) -> Self {
        self.component.widget = Some(widget);
        self
    }

    /// The action a long press fires.
    pub fn long_press(mut self, action: Action) -> Self {
        self.component.long_press = Some(action);
        self
    }

    /// The action a double tap fires.
    pub fn double_tap(mut self, action: Action) -> Self {
        self.component.double_tap = Some(action);
        self
    }

    /// The text it shows.
    pub fn label(mut self, label: &str) -> Self {
        self.component.visual.label = Some(label.to_string());
        self
    }

    /// A small image next to its label.
    pub fn icon(mut self, icon: ImageRef) -> Self {
        self.component.visual.icon = Some(icon);
        self
    }

    /// An image that fills its face.
    pub fn image(mut self, image: ImageRef) -> Self {
        self.component.visual.image = Some(image);
        self
    }

    /// What it writes for `disabled_when_locked`.
    pub fn disabled_when_locked(mut self, disabled: bool) -> Self {
        self.component.disabled_when_locked = Some(disabled);
        self
    }

    /// What it writes for `stop_on_key`.
    pub fn stop_on_key(mut self, stops: bool) -> Self {
        self.component.stop_on_key = Some(stops);
        self
    }

    /// What it does and says in `language`, which must be written like
    /// `es` or `es-ES`: the action of its tap and its label, each `None` to
    /// keep its own.
    pub fn language(mut self, language: &str, action: Option<Action>, label: Option<&str>) -> Self {
        let language = LanguageTag::parse(language).expect("a fixture language needs a valid tag");
        self.component.languages.insert(
            language,
            LanguageEntry {
                action,
                label: label.map(str::to_string),
                ..LanguageEntry::default()
            },
        );
        self
    }

    /// What a long press does in `language`, over what it already has there.
    pub fn language_long_press(mut self, language: &str, action: Action) -> Self {
        self.entry(language).long_press = Some(action);
        self
    }

    /// What a double tap does in `language`, over what it already has there.
    pub fn language_double_tap(mut self, language: &str, action: Action) -> Self {
        self.entry(language).double_tap = Some(action);
        self
    }

    /// What it has in `language`, empty if it had nothing.
    fn entry(&mut self, language: &str) -> &mut LanguageEntry {
        let language = LanguageTag::parse(language).expect("a fixture language needs a valid tag");
        self.component.languages.entry(language).or_default()
    }

    pub fn build(self) -> Component {
        self.component
    }
}

/// A template built step by step: its pages in order, its folders and its
/// sidebar, on the right. Its metadata is always the same test game.
#[derive(Debug, Default)]
pub struct TemplateFixture {
    pages: Vec<Page>,
    folders: Vec<Folder>,
    sidebar: Vec<Component>,
}

impl TemplateFixture {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a page with `components`, which cannot be empty. Its id is
    /// `p` and its position: `p0`, `p1`…
    pub fn page(self, components: Vec<Component>) -> Self {
        let id = self.next_id();
        self.page_with_id(&id, components)
    }

    /// Adds a page with `components` and the id `id`, which must be a valid
    /// page id.
    pub fn page_with_id(mut self, id: &str, components: Vec<Component>) -> Self {
        let id = PageId::declared(id).expect("a fixture page needs a valid id");
        self.pages
            .push(Page::new(id, components).expect("a fixture page needs a component"));
        self
    }

    /// Adds a page with `components` and its own background. Its id is `p`
    /// and its position, as with `page`.
    pub fn page_with_background(
        mut self,
        components: Vec<Component>,
        background: ImageRef,
    ) -> Self {
        let id = PageId::declared(&self.next_id()).expect("`p<n>` is a valid page id");
        self.pages.push(
            Page::new(id, components)
                .expect("a fixture page needs a component")
                .with_background(Some(background)),
        );
        self
    }

    /// The id `page` gives the next page: `p` and its position.
    fn next_id(&self) -> String {
        format!("p{}", self.pages.len())
    }

    /// Adds a folder `id`, which must be a valid folder id, with one page
    /// for each list of `pages`, none of them empty. Its pages are `p0`,
    /// `p1`…, counted within the folder and not with the root's.
    pub fn folder(mut self, id: &str, after_press: AfterPress, pages: Vec<Vec<Component>>) -> Self {
        let id = FolderId::new(id).expect("a fixture folder needs a valid id");
        let pages = pages
            .into_iter()
            .enumerate()
            .map(|(n, components)| {
                let page = PageId::declared(&format!("p{n}")).expect("`p<n>` is a valid page id");
                Page::new(page, components).expect("a fixture page needs a component")
            })
            .collect();
        self.folders
            .push(Folder::new(id, after_press, pages).expect("a fixture folder needs a page"));
        self
    }

    /// The components of its sidebar, in the order given.
    pub fn sidebar(mut self, components: Vec<Component>) -> Self {
        self.sidebar = components;
        self
    }

    /// The fixed metadata of the test game.
    pub fn metadata() -> TemplateMetadata {
        TemplateMetadata {
            game: "TestGame".into(),
            version: "4.0".into(),
            author: "dev".into(),
            imported_from: None,
            title: None,
            titles: std::collections::BTreeMap::new(),
        }
    }

    /// A builder with its pages, folders and sidebar, declared for 1.0, to
    /// give it a theme, images, a background or effects before building.
    pub fn builder(self) -> TemplateBuilder {
        TemplateBuilder::new(SchemaVersion::V1_0, Self::metadata())
            .pages(self.pages)
            .folders(self.folders)
            .sidebar(Sidebar {
                default_side: SidebarSide::Right,
                components: self.sidebar,
            })
    }

    /// The template, or the invariant it breaks.
    pub fn try_build(self) -> Result<Template, TemplateInvalid> {
        self.builder().build()
    }

    /// The template; panics if it breaks an invariant.
    pub fn build(self) -> Template {
        self.try_build()
            .unwrap_or_else(|err| panic!("the fixture template is invalid: {err}"))
    }
}
