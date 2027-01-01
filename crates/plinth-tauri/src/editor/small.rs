//! The widgets of a draft in the small panel: what the panel would show of each with a
//! reading that is always the same, so that how it is set is seen and nothing moves.

use std::collections::BTreeMap;
use std::sync::Arc;

use plinth_application::usecases::image_id;
use plinth_application::{
    ask_widgets, query_render_state_with, EditButton, EditTemplate, Stopped, WidgetCard,
    WidgetError, Widgets,
};
use plinth_domain::{
    Action, AppAction, Component, ComponentId, ComponentPosition, ImageAsset, ImageOrigin,
    ImageRef, LanguageTag, MemoryUse, Page, PageId, Readings, RuntimeState, SchemaVersion,
    SidebarSide, Template, TemplateBuilder, TemplateMetadata, Theme, Values, VisualProps,
    WidgetAnswer, WidgetAsk, WidgetName, WidgetUse, Word,
};
use plinth_infra::template_fs::{style_of, WidgetChanges};
use serde::Serialize;

use super::{quits, tone_of, SAMPLE};
use crate::panel::WidgetDto;

/// What the key of a button with a widget has in the place of what is the button's.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WidgetKeyDto {
    /// The picture behind it, by its path from the folder of the template; without one
    /// that of the button is not seen either: it would hide the colours.
    pub image: Option<String>,
    /// The colours it changes of the button.
    pub vars: BTreeMap<String, String>,
}

/// A button with a widget, in small.
#[derive(Debug)]
pub(super) struct InSmall {
    pub button: String,
    pub widget: WidgetDto,
    /// `None` while the key is as the button says.
    pub key: Option<WidgetKeyDto>,
}

/// `widgets`, asked without counting how it goes: what fails or not here says nothing of
/// those on the panel.
struct Uncounted<'a>(&'a dyn Widgets);

impl Widgets for Uncounted<'_> {
    fn cards(&self) -> Vec<Arc<WidgetCard>> {
        self.0.cards()
    }

    fn card(&self, name: &WidgetName) -> Option<Arc<WidgetCard>> {
        self.0.card(name)
    }

    fn ask(&self, ask: &WidgetAsk) -> Result<WidgetAnswer, WidgetError> {
        self.0.ask(ask)
    }

    fn look(&self, name: &WidgetName, look: &Word) -> Option<Arc<str>> {
        self.0.look(name, look)
    }

    fn settle(&self, _name: &WidgetName, _result: Result<(), &WidgetError>) -> Option<Stopped> {
        None
    }
}

/// What the buttons of `draft` with a widget show, in their order, in `theme`, with what its
/// template changes of them, its numbers written as in `language`, and the settings of the
/// user, `mine`, over those of the template. Only what is seen of
/// each is looked at: whatever else the draft still lacks, they are seen.
pub(super) fn in_small(
    draft: &EditTemplate,
    theme: Theme,
    changes: WidgetChanges,
    language: Option<&LanguageTag>,
    (widgets, mine): (&dyn Widgets, &BTreeMap<WidgetName, Values>),
) -> Result<Vec<InSmall>, String> {
    let with = draft.buttons.iter().filter(|one| one.widget.is_some());
    let components = with
        .enumerate()
        .map(|(at, button)| component(at, button))
        .collect::<Result<Vec<_>, _>>()?;
    if components.is_empty() {
        return Ok(Vec::new());
    }
    let images = changes.images.clone();
    let template = page_of(components, theme, changes)?;
    let template = match language {
        Some(language) => template.writing_numbers_in(language),
        None => template,
    };
    let widgets = Uncounted(widgets);
    let mut state = RuntimeState::new(SidebarSide::Right, template.home().clone());
    let all: Vec<ComponentId> = template.components().map(|one| one.id.clone()).collect();
    ask_widgets(
        &all,
        &template,
        &mut state,
        &sample(),
        &widgets,
        mine,
        &mut || true,
    );
    let seen = query_render_state_with(&template, &state, 0, false, &widgets);
    let seen = seen.view.page.components.into_iter();
    Ok(seen
        .filter_map(|view| {
            let widget = view.widget?;
            let used = template.find_component(&ComponentId::new(view.id.as_str()))?;
            let used = used.widget.as_ref()?;
            let card = widgets.card(&used.name);
            let look = card.as_ref().and_then(|card| card.look(used.look.as_ref()));
            let is_changed = look.is_some_and(|look| look.changes_key(widget.level));
            let image = view.image_id.and_then(|id| path_of(&images, &id));
            let key = (is_changed || image.is_some()).then(|| WidgetKeyDto {
                image,
                vars: match is_changed {
                    true => super::by_name(view.style),
                    false => BTreeMap::new(),
                },
            });
            Some(InSmall {
                button: view.id,
                widget: widget.into(),
                key,
            })
        })
        .collect())
}

/// What everything measures here: [`SAMPLE`], of 32 GB.
fn sample() -> Readings {
    let (cpu, memory) = SAMPLE;
    let total_bytes = 32 * 1024 * 1024 * 1024;
    Readings {
        cpu: Some(cpu),
        memory: Some(MemoryUse {
            total_bytes,
            available_bytes: total_bytes / 100 * u64::from(100 - memory),
        }),
    }
}

/// `button` with its widget and its colours, in the row `at` of a page of its own.
fn component(at: usize, button: &EditButton) -> Result<Component, String> {
    let widget = button.widget.as_ref().map(|widget| WidgetUse {
        name: widget.name.clone(),
        look: widget.look.clone(),
        params: widget.params.clone(),
        hide_value: widget.hide_value,
    });
    let tone = button.look.tone.as_deref().map(tone_of).transpose()?;
    Ok(Component {
        id: ComponentId::new(button.id.as_str()),
        position: ComponentPosition {
            row: u16::try_from(at).map_err(|error| error.to_string())?,
            col: 0,
            row_span: 1,
            col_span: 1,
        },
        visual: VisualProps::default(),
        style: style_of(&button.look.style).map_err(|error| error.to_string())?,
        tone,
        // Of what it does, only this changes how it is seen.
        action: quits(button).then_some(Action::App(AppAction::Quit)),
        long_press: None,
        show: None,
        widget,
        double_tap: None,
        disabled_when_locked: None,
        block_other_presses: None,
        stop_on_key: None,
        languages: BTreeMap::new(),
    })
}

/// A template that is only `components`, in `theme`, with what it changes of its widgets.
fn page_of(
    components: Vec<Component>,
    theme: Theme,
    changes: WidgetChanges,
) -> Result<Template, String> {
    let metadata = TemplateMetadata {
        game: String::new(),
        version: String::new(),
        author: String::new(),
        imported_from: None,
        title: None,
        titles: BTreeMap::new(),
    };
    let id = PageId::declared("small").map_err(|error| error.to_string())?;
    let page = Page::new(id, components).map_err(|error| error.to_string())?;
    TemplateBuilder::new(SchemaVersion::V1_0, metadata)
        .pages(vec![page])
        .theme(theme)
        .images(changes.images)
        .widgets(changes.looks)
        .widget_pictures(changes.pictures)
        .build()
        .map_err(|error| error.to_string())
}

/// The file of the one of `images` the view calls `id`.
fn path_of(images: &[ImageAsset], id: &str) -> Option<String> {
    let at = (0..images.len()).find(|at| image_id(0, ImageRef(*at)) == id)?;
    match &images[at].origin {
        ImageOrigin::File(path) => Some(path.as_str().to_string()),
        ImageOrigin::Library(_) => None,
    }
}
