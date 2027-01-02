//! `TemplateSource` on the filesystem: YAML → shape validation (JSON Schema) →
//! mapping to the domain aggregate by consulting the catalog.
//!
//! The **three checks in their three places**:
//! 1. *Shape* → here, against the versioned JSON Schema (clear errors).
//! 2. *Catalog membership* → here, but the **authority is the domain**: every
//!    action string goes through `ActionCatalog::resolve`.
//! 3. *Business invariants* → in `TemplateBuilder::build`.
//!
//! The optional `theme` follows the same path: the schema checks its shape,
//! each value is parsed to the kind its token has in the `ThemeCatalog`, and
//! the catalog decides what a template may change. A button's `style` takes
//! the same path, and the catalog keeps it to the eight colours of a button.
//!
//! A button's optional `show` names a source from Plinth's closed catalogue;
//! the schema lists every source and the shape of each param, the mapping
//! keeps each param to its source, and the domain parses the clock's
//! `format`. A button without a tap maps to one with no action: the domain
//! decides whether it may be.
//!
//! The optional `effects` pick the change of page, the press feedback and
//! the long-press feedback from a closed catalogue; the schema lists every
//! name it allows. The optional `gestures` change the long press and double
//! tap times, within the ranges the domain sets.
//!
//! An `image`, an `icon` or a page `background` is read from the template's
//! folder with the safe read of `TemplateAssets`, described by its header
//! (`image_check::describe`), judged by the domain's `ImagePolicy` against
//! its extension and the limits of its use, and kept once per file. A
//! template brings at most 64 distinct image files and 16 MiB between them.
//! An `icon` that names one of the icons Plinth brings (`lucide:swords`) is
//! taken from `icon_library` instead, in any template, and counts for none
//! of those limits.
//!
//! What a template changes of a widget is in `widgets/<name>/` of its folder
//! (`widget_yaml`): its `widget.yaml`, and its pictures, which are images of the
//! template as the others, after them and within the same limits. Nothing that is
//! wrong there stops the template from loading: it is noted, in
//! [`Loaded::widget_notes`].

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use jsonschema::error::{TypeKind, ValidationErrorKind};
use jsonschema::{JsonType, ValidationError};
use plinth_application::{
    IconProblem, ImageProblem, ReadProblem, ShapeProblem, ShapeType, TemplateError, TemplateSource,
    ThemeProblem, VersionProblem, WidgetNote,
};
use plinth_domain::action::{LoopAction, RepeatAction};
use plinth_domain::show::{Condition, Face};
use plinth_domain::template::LoopEffect;
use plinth_domain::template::{ImportApp, ImportedFrom};
use plinth_domain::theme::{ThemeName, Tone};
use plinth_domain::{
    Action, ActionCatalog, AfterPress, ByLanguage, ClockFormat, Component, ComponentId,
    ComponentPosition, DisplayName, Effects, FaceEntry, Folder, FolderId, GestureTimes, GridSize,
    HoldEffect, IconNameError, ImageAsset, ImageFacts, ImageKind, ImageOrigin, ImagePath,
    ImagePolicy, ImageRef, ImageUse, InvalidCode, KeyMacro, LanguageEntry, LanguageTag, Location,
    LongPressEffect, MemoryUnit, NamedIcon, NamedPart, Page, PageId, PageTransition, ParamValue,
    PartValue, PressEffect, SchemaVersion, Sequence, Show, Sidebar, SidebarSide, Source, Step,
    Template, TemplateBuilder, TemplateInvalid, TemplateMetadata, TemplateTitle, Theme,
    ThemeCatalog, ThemeOverrides, TokenKind, TokenValue, VisualProps, WidgetLooks, WidgetName,
    WidgetUse, Word,
};
use serde_json::Value;

use crate::design_tokens::embedded_catalog;
use crate::icon_library;
use crate::image_check::{describe, ImageError};
use crate::key_names::parse_chord;
use crate::strict_yaml;
use crate::template_dir::{FileProblem, TemplateAssets, TemplatePackage};
use crate::theme_scalars::{
    parse_font_weight, parse_hex_color, parse_hundredths, parse_ms, parse_px,
};
use crate::widget_yaml::{read_widget, MAX_WIDGET_FILE};

/// The JSON Schema is embedded in the binary so the adapter is self-contained.
const SCHEMA_SRC: &str = include_str!("../../../schema/plinth.template.schema.json");

/// What is wrong with a theme's name the schema does not list, naming every
/// theme it does: jsonschema names only the first two of more than three.
/// `None` for any other error, which keeps jsonschema's words.
fn unknown_theme(error: &ValidationError<'_>) -> Option<String> {
    if !matches!(error.instance_path().as_str(), "/theme" | "/theme/base") {
        return None;
    }
    let ValidationErrorKind::Enum { options } = error.kind() else {
        return None;
    };
    let names: Vec<String> = options.as_array()?.iter().map(Value::to_string).collect();
    let (last, others) = names.split_last()?;
    Some(format!(
        "{} is not one of {} or {last}",
        error.instance(),
        others.join(", ")
    ))
}

/// What `error` says of the shape, as a type of Plinth.
fn shape_problem(error: &ValidationError<'_>) -> ShapeProblem {
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    match error.kind() {
        ValidationErrorKind::Required { property } => ShapeProblem::Missing {
            field: text(property),
        },
        ValidationErrorKind::AdditionalProperties { unexpected } => ShapeProblem::NotAllowed {
            fields: unexpected.clone(),
        },
        ValidationErrorKind::Type { kind } => ShapeProblem::WrongType {
            expected: match kind {
                TypeKind::Single(one) => vec![shape_type(*one)],
                TypeKind::Multiple(several) => several.iter().map(shape_type).collect(),
            },
        },
        ValidationErrorKind::Enum { options } => ShapeProblem::NotOneOf {
            value: error.instance().to_string(),
            options: options
                .as_array()
                .map(|options| options.iter().map(Value::to_string).collect())
                .unwrap_or_default(),
        },
        ValidationErrorKind::Minimum { .. }
        | ValidationErrorKind::Maximum { .. }
        | ValidationErrorKind::ExclusiveMinimum { .. }
        | ValidationErrorKind::ExclusiveMaximum { .. } => ShapeProblem::OutOfRange,
        ValidationErrorKind::Pattern { .. } => ShapeProblem::BadPattern {
            value: error.instance().to_string(),
        },
        // What is wrong with a key of a map is what is wrong with its text.
        ValidationErrorKind::PropertyNames { error } => shape_problem(error),
        _ => ShapeProblem::Other(error.to_string()),
    }
}

fn shape_type(of: JsonType) -> ShapeType {
    match of {
        JsonType::Null => ShapeType::Null,
        JsonType::Boolean => ShapeType::Boolean,
        JsonType::Integer => ShapeType::Integer,
        JsonType::Number => ShapeType::Number,
        JsonType::String => ShapeType::Text,
        JsonType::Array => ShapeType::List,
        JsonType::Object => ShapeType::Map,
    }
}

/// A template as it is loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub template: Template,
    /// What was not read of what it changes of its widgets, and of which one.
    pub widget_notes: Vec<(WidgetName, WidgetNote)>,
    /// Why each picture of its widgets that is left out is, by its path from the folder of the template.
    pub unread_pictures: BTreeMap<ImagePath, TemplateError>,
}

/// What a template changes of some widgets, and the images it does it with.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WidgetChanges {
    pub looks: BTreeMap<WidgetName, WidgetLooks>,
    /// Which of `images` each picture is, by its path from the folder of the template.
    pub pictures: BTreeMap<ImagePath, ImageRef>,
    pub images: Vec<ImageAsset>,
}

/// What the template of `assets` changes of `widgets`, whether any of its buttons has them
/// or not: what is wrong is left out, as when it is loaded.
pub fn widget_changes(assets: &TemplateAssets, widgets: &[WidgetName]) -> WidgetChanges {
    let mut images = ImageLoader::new(assets);
    let changed = ChangedWidgets::read(widgets.iter(), &mut images);
    WidgetChanges {
        looks: changed.looks,
        pictures: changed.pictures,
        images: images.finish(),
    }
}

pub struct FsTemplateSource {
    validator: jsonschema::Validator,
    catalog: ActionCatalog,
    theme_catalog: ThemeCatalog,
}

/// `style` as the loader reads the one of a button: each token with its colour,
/// and the icon following the text.
pub fn style_of(style: &BTreeMap<String, String>) -> Result<ThemeOverrides, TemplateInvalid> {
    let entries = style.iter();
    let entries = entries.map(|(token, colour)| (token.clone(), Value::from(colour.as_str())));
    read_style(themes(), &entries.collect())
}

/// The themes of Plinth, read once: they are asked for with each change of a draft,
/// and for each of its buttons.
pub fn themes() -> &'static ThemeCatalog {
    static CATALOG: OnceLock<ThemeCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| embedded_catalog().expect("the tokens of Plinth load"))
}

/// The values the `theme` of `yaml` has over its base, as the loader reads them.
pub fn own_values(yaml: &str) -> Result<Vec<(String, TokenValue)>, TemplateError> {
    let doc = strict_yaml::from_str(yaml)?;
    let (_, entries) = base_and_entries(doc.get("theme"))?;
    parse_overrides(themes(), &entries).map_err(theme_err)
}

/// The theme of Plinth that `node`, a `theme`, writes, and what it has over it.
fn base_and_entries(
    node: Option<&Value>,
) -> Result<(Option<String>, serde_json::Map<String, Value>), TemplateError> {
    let mut entries = serde_json::Map::new();
    let base = match node {
        None => None,
        Some(Value::String(name)) => Some(name.clone()),
        Some(Value::Object(map)) => {
            entries.clone_from(map);
            match entries.remove("base") {
                None => None,
                Some(Value::String(name)) => Some(name),
                Some(_) => return Err(TemplateError::Theme(ThemeProblem::BaseNotAName)),
            }
        }
        Some(_) => return Err(TemplateError::Theme(ThemeProblem::NotANameOrAMap)),
    };
    Ok((base, entries))
}

/// The entries of a `style`, checked like those of a `theme` and then against the
/// eight colours a button may change, with the icon following the text.
fn read_style(
    catalog: &ThemeCatalog,
    entries: &serde_json::Map<String, Value>,
) -> Result<ThemeOverrides, TemplateInvalid> {
    parse_overrides(catalog, entries).and_then(|overrides| catalog.resolve_partial(overrides))
}

/// The entries of a `theme` or a `style` as typed values. Per entry, in
/// this order: the token exists, a template may change it, the value
/// parses to its kind; the catalog then checks the range.
fn parse_overrides(
    catalog: &ThemeCatalog,
    entries: &serde_json::Map<String, Value>,
) -> Result<Vec<(String, TokenValue)>, TemplateInvalid> {
    let mut overrides = Vec::with_capacity(entries.len());
    for (name, raw) in entries {
        let spec = catalog.template_spec(name)?;
        let expected = spec.default.kind();
        let value = parse_scalar(expected, raw).ok_or_else(|| {
            TemplateInvalid::from(InvalidCode::TokenKindMismatch {
                token: name.clone(),
                expected,
            })
        })?;
        overrides.push((name.clone(), value));
    }
    Ok(overrides)
}

impl FsTemplateSource {
    pub fn new(catalog: ActionCatalog) -> Result<Self, TemplateError> {
        let schema: Value = serde_json::from_str(SCHEMA_SRC)
            .map_err(|e| TemplateError::Unexpected(format!("invalid schema: {e}")))?;
        let validator = jsonschema::validator_for(&schema)
            .map_err(|e| TemplateError::Unexpected(format!("could not compile the schema: {e}")))?;
        let theme_catalog = embedded_catalog()?;
        Ok(Self {
            validator,
            catalog,
            theme_catalog,
        })
    }

    /// Parses + validates + maps a YAML string (useful for tests and in-memory
    /// sources). It is a single-file template, so it cannot reference image
    /// files; it can name the icons Plinth brings.
    pub fn load_str(&self, yaml: &str) -> Result<Template, TemplateError> {
        self.load_package(&TemplatePackage::single_file(yaml))
    }

    /// Parses + validates + maps a template and reads the images it
    /// references from its folder.
    pub fn load_package(&self, package: &TemplatePackage) -> Result<Template, TemplateError> {
        Ok(self.load_noting(package)?.template)
    }

    /// [`FsTemplateSource::load_package`], with what is not read of what the template
    /// changes of its widgets, which never stops it from loading.
    pub fn load_noting(&self, package: &TemplatePackage) -> Result<Loaded, TemplateError> {
        // A key written twice is refused, wherever it is.
        let doc = strict_yaml::from_str(&package.yaml)?;

        // Before the shape: a template of a later format fails on the
        // version, not on a field this Plinth does not know yet.
        let version = schema_version(&doc)?;

        // Before the shape too: an unquoted `#` makes the value a comment, so the
        // author gets a hint instead of a schema error about `null`.
        reject_empty_theme_values(&doc)?;

        // Check 1: shape.
        if let Err(error) = self.validator.validate(&doc) {
            return Err(TemplateError::Shape {
                at: error.instance_path().to_string(),
                problem: shape_problem(&error),
                said: unknown_theme(&error).unwrap_or_else(|| error.to_string()),
            });
        }

        // Checks 2 and 3: catalog + invariants, via the mapping.
        let version = version.ok_or_else(|| missing("schema_version"))?;
        let mut images = ImageLoader::new(&package.assets);
        self.map_template(&doc, version, &mut images)
    }

    fn map_template(
        &self,
        doc: &Value,
        schema_version: SchemaVersion,
        images: &mut ImageLoader<'_>,
    ) -> Result<Loaded, TemplateError> {
        let meta_node = doc.get("metadata").ok_or_else(|| missing("metadata"))?;
        let (title, titles) = map_titles(meta_node)?;
        let metadata = TemplateMetadata {
            game: str_field(meta_node, "game")?,
            version: str_field(meta_node, "version")?,
            author: str_field(meta_node, "author")?,
            imported_from: meta_node
                .get("imported_from")
                .map(map_imported_from)
                .transpose()?,
            title,
            titles,
        };

        // The default background first, then the panel's, then each page's
        // own, the root's and then each folder's, then the sidebar: the
        // images are numbered in the order they are read.
        let background = map_background(doc, "background", images)?;
        let panel_background = map_background(doc, "panel_background", images)?;
        let pages_node = doc
            .get("pages")
            .and_then(Value::as_array)
            .ok_or_else(|| missing("pages"))?;
        // The least grid of every page that does not declare its own.
        let grid = map_grid(doc)?;
        let pages = self.map_pages(pages_node, None, grid, images)?;
        let folders = doc
            .get("folders")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(|node| self.map_folder(node, grid, images))
            .collect::<Result<Vec<_>, _>>()?;

        let sidebar_node = doc.get("sidebar").ok_or_else(|| missing("sidebar"))?;
        let default_side = match str_field(sidebar_node, "default_side")?.as_str() {
            "left" => SidebarSide::Left,
            "right" => SidebarSide::Right,
            other => {
                return Err(TemplateError::Unexpected(format!(
                    "invalid sidebar side: {other}"
                )))
            }
        };
        let sidebar_nodes = sidebar_node
            .get("components")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        reject_sidebar_spans(sidebar_nodes)?;
        let sidebar_comps = self.map_components(sidebar_nodes, images)?;
        let sidebar = Sidebar {
            default_side,
            components: sidebar_comps,
        };

        let (theme_base, theme) = self.map_theme(doc.get("theme"))?;
        let effects = map_effects(doc.get("effects"))?;
        let gestures = map_gestures(doc.get("gestures"))?;
        // After all the images of the template: what is left of their limits is for
        // those of its widgets.
        let in_folders = folders.iter().flat_map(Folder::pages);
        let buttons = pages.iter().chain(in_folders).flat_map(Page::components);
        let widgets = buttons.filter_map(|button| Some(&button.widget.as_ref()?.name));
        let changed = ChangedWidgets::read(widgets, images);
        let template = TemplateBuilder::new(schema_version, metadata)
            .pages(pages)
            .folders(folders)
            .sidebar(sidebar)
            .theme(theme)
            .theme_base(theme_base)
            .effects(effects)
            .gestures(gestures)
            .background(background)
            .panel_background(panel_background)
            .swipe_disabled_when_locked(
                doc.get("swipe_disabled_when_locked")
                    .and_then(Value::as_bool),
            )
            .images(images.finish())
            .widgets(changed.looks)
            .widget_pictures(changed.pictures)
            .english_base(
                ["pages", "folders", "sidebar"]
                    .iter()
                    .filter_map(|part| doc.get(part))
                    .any(has_a_map_by_language),
            )
            .build()
            .map_err(domain_err)?;
        Ok(Loaded {
            template,
            widget_notes: changed.notes,
            unread_pictures: changed.unread,
        })
    }

    /// The base the template's `theme` writes, and the theme resolved
    /// against the catalog: a name is that theme of the catalog, a map its
    /// `base` (or `default`) with the other entries over it, and no `theme`
    /// is `default`. Each value is parsed to its token's kind, and the
    /// catalog has the last word on what may change.
    pub fn map_theme(
        &self,
        node: Option<&Value>,
    ) -> Result<(Option<ThemeName>, Theme), TemplateError> {
        let (base, entries) = base_and_entries(node)?;
        self.resolve_theme(base.as_deref(), &entries)
    }

    /// `entries` over the theme `base` of the catalog, or `default`.
    fn resolve_theme(
        &self,
        base: Option<&str>,
        entries: &serde_json::Map<String, Value>,
    ) -> Result<(Option<ThemeName>, Theme), TemplateError> {
        let base = base.map(ThemeName::new).transpose().map_err(theme_err)?;
        let theme = parse_overrides(&self.theme_catalog, entries)
            .and_then(|overrides| {
                let name = base.clone().unwrap_or_else(ThemeName::default_name);
                self.theme_catalog.resolve_with(&name, overrides)
            })
            .map_err(theme_err)?;
        Ok((base, theme))
    }

    /// A button's `style`, checked like the `theme` and then against the
    /// eight colours a button may change, with the icon following the text;
    /// only what it gives, so the rest keeps the template's theme. No
    /// `style` is an empty one.
    fn map_style(&self, node: &Value, id: &ComponentId) -> Result<ThemeOverrides, TemplateError> {
        let Some(entries) = node.get("style").and_then(Value::as_object) else {
            return Ok(ThemeOverrides::default());
        };
        read_style(&self.theme_catalog, entries).map_err(|e| TemplateError::InStyle {
            id: id.as_str().to_string(),
            error: Box::new(e.into()),
        })
    }

    /// The pages of a deck, the root's or `folder`'s, in order. `grid` is
    /// the template's, the least grid of a page without its own.
    fn map_pages(
        &self,
        nodes: &[Value],
        folder: Option<&FolderId>,
        grid: Option<GridSize>,
        images: &mut ImageLoader<'_>,
    ) -> Result<Vec<Page>, TemplateError> {
        let mut pages = Vec::with_capacity(nodes.len());
        for page_node in nodes {
            let id = map_page_id(page_node)?;
            let at = Location::Named(Box::new(NamedPart::Page {
                id: id.clone(),
                folder: folder.cloned(),
            }));
            let (name, names) = map_names(page_node, &at)?;
            let own = map_background(page_node, "background", images)?;
            let page_grid = map_grid(page_node)?.or(grid);
            let comps = page_node
                .get("components")
                .and_then(Value::as_array)
                .ok_or_else(|| TemplateError::Unexpected("a page has no `components`".into()))?;
            let components = self.map_components(comps, images)?;
            pages.push(
                Page::new(id, components)
                    .map_err(domain_err)?
                    .with_background(own)
                    .with_min_grid(page_grid)
                    .with_name(name)
                    .with_names(names),
            );
        }
        Ok(pages)
    }

    /// A folder: its id, its name, what it does after a key is sent
    /// (`close` when it does not say) and its pages, over the template's
    /// `grid`.
    fn map_folder(
        &self,
        node: &Value,
        grid: Option<GridSize>,
        images: &mut ImageLoader<'_>,
    ) -> Result<Folder, TemplateError> {
        let id = map_folder_id(node)?;
        let at = Location::Named(Box::new(NamedPart::Folder(id.clone())));
        let (name, names) = map_names(node, &at)?;
        let after_press = match opt_str(node, "after_press").as_deref() {
            None | Some("close") => AfterPress::Close,
            Some("home") => AfterPress::Home,
            Some("stay") => AfterPress::Stay,
            Some(other) => {
                return Err(TemplateError::Unexpected(format!(
                    "unknown after_press `{other}`"
                )))
            }
        };
        let pages_node = node
            .get("pages")
            .and_then(Value::as_array)
            .ok_or_else(|| TemplateError::Unexpected("a folder has no `pages`".into()))?;
        let pages = self.map_pages(pages_node, Some(&id), grid, images)?;
        Ok(Folder::new(id, after_press, pages)
            .map_err(domain_err)?
            .with_name(name)
            .with_names(names))
    }

    fn map_components(
        &self,
        nodes: &[Value],
        images: &mut ImageLoader<'_>,
    ) -> Result<Vec<Component>, TemplateError> {
        nodes
            .iter()
            .map(|n| self.map_component(n, images))
            .collect()
    }

    fn map_component(
        &self,
        node: &Value,
        images: &mut ImageLoader<'_>,
    ) -> Result<Component, TemplateError> {
        let id = ComponentId::new(str_field(node, "id")?);
        let pos = node.get("position").ok_or_else(|| missing("position"))?;
        let position = ComponentPosition {
            row: u16_field(pos, "row")?,
            col: u16_field(pos, "col")?,
            row_span: opt_u16_field(pos, "row_span")?.unwrap_or(1),
            col_span: opt_u16_field(pos, "col_span")?.unwrap_or(1),
        };
        // A button with none of the fields of a tap has none.
        let (action, taps) = if TAP_FIELDS.iter().any(|field| node.get(field).is_some()) {
            self.map_gesture(node, &id)?
        } else {
            (None, BTreeMap::new())
        };
        let show = map_show(node, &id)?
            .map(|show| {
                Ok::<_, TemplateError>(Show {
                    faces: self.map_faces(node, &id, images)?,
                    ..show
                })
            })
            .transpose()?;
        let gesture = |field: &str| match node.get(field) {
            Some(gesture) => self.map_gesture(gesture, &id),
            None => Ok((None, BTreeMap::new())),
        };
        let (long_press, long_presses) = gesture("long_press")?;
        let (double_tap, double_taps) = gesture("double_tap")?;
        let widget = map_widget(node, &id)?;
        let image = opt_str(node, "image")
            .map(|raw| images.load(&raw, ImageUse::ButtonImage))
            .transpose()?;
        let icon = opt_str(node, "icon")
            .map(|raw| images.load(&raw, ImageUse::Icon))
            .transpose()?;
        let style = self.map_style(node, &id)?;
        check_one_way(node, &id)?;
        let texts = map_texts(node, &id)?;
        let mut languages = self.map_languages(node, &id)?;
        for (language, FaceEntry { label, sublabel }) in texts.languages {
            let entry = languages.entry(language).or_default();
            (entry.label, entry.sublabel) = (label, sublabel);
        }
        for (language, action) in taps {
            languages.entry(language).or_default().action = Some(action);
        }
        for (language, action) in long_presses {
            languages.entry(language).or_default().long_press = Some(action);
        }
        for (language, action) in double_taps {
            languages.entry(language).or_default().double_tap = Some(action);
        }
        let visual = VisualProps {
            label: texts.label,
            sublabel: texts.sublabel,
            icon,
            image,
            hide_label: node
                .get("hide_label")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };

        Ok(Component {
            id,
            position,
            visual,
            style,
            tone: map_tone(node)?,
            action,
            long_press,
            show,
            widget,
            double_tap,
            disabled_when_locked: node.get("disabled_when_locked").and_then(Value::as_bool),
            block_other_presses: node.get("block_other_presses").and_then(Value::as_bool),
            stop_on_key: node.get("stop_on_key").and_then(Value::as_bool),
            languages,
        })
    }

    /// The `languages` of the button `id`, by language: each language
    /// checked by the domain, its `keys`, `action` or `steps` (the schema
    /// lets through at most one) mapped as the button's, its `label` and its
    /// `sublabel`. What that mapping refuses names the language, as
    /// `InLanguage` does: its message followed by `` (language `es`)``. None
    /// when it has none.
    fn map_languages(
        &self,
        node: &Value,
        id: &ComponentId,
    ) -> Result<BTreeMap<LanguageTag, LanguageEntry>, TemplateError> {
        let Some(entries) = node.get("languages").and_then(Value::as_object) else {
            return Ok(BTreeMap::new());
        };
        entries
            .iter()
            .map(|(raw, entry)| {
                let language = LanguageTag::parse(raw).map_err(|code| {
                    domain_err(TemplateInvalid {
                        at: Location::Component(id.clone()),
                        code,
                    })
                })?;
                let action = ["keys", "action", "steps"]
                    .iter()
                    .any(|field| entry.get(field).is_some())
                    .then(|| self.map_action(entry, id))
                    .transpose()
                    .map_err(|error| error.in_language(&language))?;
                Ok((
                    language,
                    LanguageEntry {
                        action,
                        label: opt_str(entry, "label"),
                        sublabel: opt_str(entry, "sublabel"),
                        ..LanguageEntry::default()
                    },
                ))
            })
            .collect()
    }

    /// The faces of the button `id`, its `show.states` in order: each with
    /// its condition, and its `label`, `sublabel`, `icon`, `image`, `style`,
    /// the tap of its `keys`, `action` or `steps` (the schema lets through
    /// at most one) and its texts in other languages, each mapped as the
    /// button's. None when it has none.
    fn map_faces(
        &self,
        node: &Value,
        id: &ComponentId,
        images: &mut ImageLoader<'_>,
    ) -> Result<Vec<Face>, TemplateError> {
        let Some(states) = node
            .get("show")
            .and_then(|show| show.get("states"))
            .and_then(Value::as_array)
        else {
            return Ok(Vec::new());
        };
        states
            .iter()
            .enumerate()
            .map(|(index, state)| {
                // Which step it is says nothing without the state it is of.
                let in_state = |error| match error {
                    TemplateError::InStep { .. } => TemplateError::InState {
                        state: index + 1,
                        error: Box::new(error),
                    },
                    error => error,
                };
                let tap = ["keys", "action", "steps"]
                    .iter()
                    .any(|field| state.get(field).is_some())
                    .then(|| self.map_action(state, id).map_err(in_state))
                    .transpose()?;
                let mut texts = map_texts(state, id)?;
                texts.languages.extend(map_face_languages(state, id)?);
                Ok(Face {
                    condition: map_condition(state)?,
                    label: texts.label,
                    sublabel: texts.sublabel,
                    icon: opt_str(state, "icon")
                        .map(|raw| images.load(&raw, ImageUse::Icon))
                        .transpose()?,
                    image: opt_str(state, "image")
                        .map(|raw| images.load(&raw, ImageUse::ButtonImage))
                        .transpose()?,
                    style: self.map_style(state, id)?,
                    tone: map_tone(state)?,
                    tap,
                    languages: texts.languages,
                })
            })
            .collect()
    }

    /// What the gesture in `node` of the button `id` fires, and what it fires
    /// in other languages when its keys have them beside them. What is wrong
    /// in one of those ends with it, as `InLanguage` does.
    #[allow(clippy::type_complexity)]
    fn map_gesture(
        &self,
        node: &Value,
        id: &ComponentId,
    ) -> Result<(Option<Action>, BTreeMap<LanguageTag, Action>), TemplateError> {
        let Some((at, entries)) = keys_by_language(node) else {
            return Ok((Some(self.map_action(node, id)?), BTreeMap::new()));
        };
        // The same gesture with only the keys of one language in it.
        let with = |keys: &Value| {
            let mut one = node.clone();
            if let Some(place) = one.pointer_mut(at) {
                *place = keys.clone();
            }
            self.map_action(&one, id)
        };
        let (own, others) =
            by_language(entries, ByLanguage::Keys).map_err(|code| button_err(id, code))?;
        let others = others
            .into_iter()
            .map(|(language, keys)| match with(keys) {
                Ok(action) => Ok((language, action)),
                Err(error) => Err(error.in_language(language)),
            })
            .collect::<Result<_, _>>();
        // Its own first, as in every other check.
        Ok((Some(with(own)?), others?))
    }

    /// What `node` fires, the button `id` itself for its tap or one of its
    /// gestures: its `keys`, its `steps`, its `hold`, its `loop`, its
    /// `repeat` or its `action`, the one it has (the schema has already
    /// checked there is exactly one). A `hold` maps as `keys` do; the domain
    /// keeps it to a single chord.
    fn map_action(&self, node: &Value, id: &ComponentId) -> Result<Action, TemplateError> {
        if let Some(looped) = node.get("loop") {
            return self.map_loop(looped, id).map(Action::Loop);
        }
        if let Some(repeat) = node.get("repeat") {
            return map_repeat(repeat).map(Action::Repeat);
        }
        Ok(
            match (node.get("keys"), node.get("steps"), node.get("hold")) {
                (Some(keys), _, _) => Action::Keys(map_keys(keys)?),
                (None, Some(steps), _) => {
                    Action::Sequence(map_steps(id.as_str(), steps, &self.catalog)?)
                }
                (None, None, Some(hold)) => Action::Hold(map_keys(hold)?),
                (None, None, None) => {
                    // Check 2: the legality authority is the domain.
                    let action_raw = str_field(node, "action")?;
                    self.catalog.resolve(&action_raw).map_err(domain_err)?
                }
            },
        )
    }

    /// The `loop` of the button `id`: its `keys` as the one step of its
    /// body, a tap of them as a button's `keys`, or its `steps` as a
    /// button's, and its `every_ms`. The domain keeps panel steps out of it
    /// and `every_ms` at 10 or more.
    fn map_loop(&self, node: &Value, id: &ComponentId) -> Result<LoopAction, TemplateError> {
        let body = match node.get("keys") {
            Some(keys) => Sequence::new(vec![Step::Keys {
                keys: map_keys(keys)?,
                hold: Duration::ZERO,
            }])
            .map_err(|code| {
                domain_err(TemplateInvalid {
                    at: Location::Component(id.clone()),
                    code,
                })
            })?,
            None => {
                let steps = node.get("steps").ok_or_else(|| {
                    TemplateError::Unexpected(format!(
                        "`{}` has a loop with no keys or steps",
                        id.as_str()
                    ))
                })?;
                map_steps(id.as_str(), steps, &self.catalog)?
            }
        };
        let every = node
            .get("every_ms")
            .and_then(Value::as_u64)
            .map(Duration::from_millis)
            .ok_or_else(|| bad_number("every_ms"))?;
        Ok(LoopAction { body, every })
    }
}

/// The fields of a button that give it a tap; the schema lets through at
/// most one.
const TAP_FIELDS: [&str; 6] = ["action", "keys", "steps", "hold", "loop", "repeat"];

/// The sources of the catalogue, as a template writes them; the schema
/// lists the same.
const SOURCES: [&str; 4] = ["self.toggle", "clock", "system.cpu", "system.memory"];

/// The `params` a source may take: `format` only for `clock`, `unit` only
/// for `system.memory`.
const SOURCE_PARAMS: [(&str, &str); 2] = [("format", "clock"), ("unit", "system.memory")];

/// The `show` of the button `id`, if it has one: its `source`, with its
/// `params`, and its `every_ms`. The schema has already checked the
/// source is one of the catalogue and each param has its shape; a param
/// given to a source that does not take it, and a clock `format` the
/// domain does not read, are refused on the button.
fn map_show(node: &Value, id: &ComponentId) -> Result<Option<Show>, TemplateError> {
    let Some(show) = node.get("show") else {
        return Ok(None);
    };
    let on_button = |code: InvalidCode| {
        domain_err(TemplateInvalid {
            at: Location::Component(id.clone()),
            code,
        })
    };
    let params = show.get("params");
    let written = str_field(show, "source")?;
    let source_name = SOURCES
        .into_iter()
        .find(|source| *source == written)
        .ok_or_else(|| TemplateError::Unexpected(format!("unknown source `{written}`")))?;
    if let Some((param, _)) = SOURCE_PARAMS.into_iter().find(|(param, takes_it)| {
        params.is_some_and(|params| params.get(param).is_some()) && *takes_it != source_name
    }) {
        return Err(on_button(InvalidCode::ParamNotForSource {
            param,
            source_name,
        }));
    }
    let param = |name: &str| params.and_then(|params| opt_str(params, name));
    let source = match source_name {
        "self.toggle" => Source::SelfToggle,
        "clock" => Source::Clock(match param("format") {
            Some(raw) => ClockFormat::parse(&raw).map_err(on_button)?,
            None => ClockFormat::default(),
        }),
        "system.cpu" => Source::SystemCpu,
        "system.memory" => Source::SystemMemory(match param("unit").as_deref() {
            None | Some("percent") => MemoryUnit::Percent,
            Some("gb") => MemoryUnit::Gb,
            Some(other) => {
                return Err(TemplateError::Unexpected(format!("unknown unit `{other}`")))
            }
        }),
        other => {
            return Err(TemplateError::Unexpected(format!(
                "unknown source `{other}`"
            )))
        }
    };
    let every_ms = show
        .get("every_ms")
        .map(|raw| {
            raw.as_u64()
                .and_then(|ms| u32::try_from(ms).ok())
                .ok_or_else(|| bad_number("every_ms"))
        })
        .transpose()?;
    Ok(Some(Show {
        source,
        every_ms,
        faces: Vec::new(),
        decimal_mark: '.',
    }))
}

/// The `widget` of the button `id`, if it has one. Whether there is a widget of
/// that name, and whether it has that look and those settings, is not said here: a
/// template loads the same without it. A value of its `params` that is none of
/// those it can be is refused on the button.
fn map_widget(node: &Value, id: &ComponentId) -> Result<Option<WidgetUse>, TemplateError> {
    let Some(widget) = node.get("widget") else {
        return Ok(None);
    };
    // The schema asks for them to be so.
    let word = |raw: &str| {
        Word::new(raw).ok_or_else(|| TemplateError::Unexpected(format!("`{raw}` is not a word")))
    };
    let name = str_field(widget, "name")?;
    let params = widget.get("params").and_then(Value::as_object);
    let params = params.into_iter().flatten().map(|(param, value)| {
        let value = match value {
            Value::Number(number) => number
                .as_i64()
                .and_then(|number| i32::try_from(number).ok())
                .map(ParamValue::Number),
            Value::Bool(flag) => Some(ParamValue::Flag(*flag)),
            Value::String(option) => Word::new(option).map(ParamValue::Choice),
            _ => None,
        };
        let param_name = word(param)?;
        value.map(|value| (param_name, value)).ok_or_else(|| {
            let param = param.clone();
            button_err(id, InvalidCode::WidgetParamNotUnderstood { param })
        })
    });
    Ok(Some(WidgetUse {
        name: WidgetName::new(&name).ok_or_else(|| {
            TemplateError::Unexpected(format!("`{name}` is not a name of a widget"))
        })?,
        look: opt_str(widget, "look").as_deref().map(word).transpose()?,
        params: params.collect::<Result<_, _>>()?,
        hide_value: widget
            .get("hide_value")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }))
}

/// The condition of a face: its `value`, `on` or `off`, or its `when`,
/// with `above` or `below` (the schema has already checked there is
/// exactly one of each).
fn map_condition(state: &Value) -> Result<Condition, TemplateError> {
    if let Some(value) = state.get("value") {
        return match value.as_str() {
            Some("on") => Ok(Condition::Value(true)),
            Some("off") => Ok(Condition::Value(false)),
            _ => Err(TemplateError::Unexpected(
                "a state's `value` is `on` or `off`".into(),
            )),
        };
    }
    let when = state
        .get("when")
        .ok_or_else(|| TemplateError::Unexpected("a state has no `when`".into()))?;
    let number = |field: &str| {
        when.get(field)
            .map(|raw| {
                raw.as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| bad_number(field))
            })
            .transpose()
    };
    match (number("above")?, number("below")?) {
        (Some(above), None) => Ok(Condition::Above(above)),
        (None, Some(below)) => Ok(Condition::Below(below)),
        _ => Err(TemplateError::Unexpected(
            "a state's `when` takes one of `above` or `below`".into(),
        )),
    }
}

/// The fields that give a text, which can have its languages beside it: the
/// `label` and the `sublabel` of a button or of its face, and the `name` of a
/// page or a folder.
const TEXT_FIELDS: [&str; 3] = ["label", "sublabel", "name"];

/// Where the keys of a gesture are in it, as JSON pointers: the schema lets
/// through one of them.
const KEY_PLACES: [&str; 6] = [
    "/keys",
    "/action",
    "/steps",
    "/hold",
    "/loop/keys",
    "/repeat/keys",
];

/// The keys of the gesture in `node`, with where they are, if they have their
/// languages beside them.
fn keys_by_language(node: &Value) -> Option<(&'static str, &Entries)> {
    KEY_PLACES
        .into_iter()
        .find_map(|place| Some((place, node.pointer(place)?.as_object()?)))
}

/// Whether a text or the keys of `node`, or of anything in it, have their
/// languages beside them.
fn has_a_map_by_language(node: &Value) -> bool {
    match node {
        Value::Object(fields) => {
            says_by_language(node)
                || keys_by_language(node).is_some()
                || fields.values().any(has_a_map_by_language)
        }
        Value::Array(nodes) => nodes.iter().any(has_a_map_by_language),
        _ => false,
    }
}

/// Whether a text of `node` itself has its languages beside it.
fn says_by_language(node: &Value) -> bool {
    TEXT_FIELDS
        .iter()
        .any(|field| node.get(field).is_some_and(Value::is_object))
}

/// Refuses the button `id` if it says its languages both ways, it, its
/// gestures and its faces together: in a `languages` and beside a text or
/// keys.
fn check_one_way(node: &Value, id: &ComponentId) -> Result<(), TemplateError> {
    let states = node
        .get("show")
        .and_then(|show| show.get("states"))
        .and_then(Value::as_array);
    let parts = || std::iter::once(node).chain(states.into_iter().flatten());
    if !parts().any(|part| part.get("languages").is_some()) {
        return Ok(());
    }
    let mut gestures = [Some(node), node.get("long_press"), node.get("double_tap")]
        .into_iter()
        .flatten();
    let what = if parts().any(says_by_language) {
        ByLanguage::Text
    } else if gestures.any(|gesture| keys_by_language(gesture).is_some()) {
        ByLanguage::Keys
    } else {
        return Ok(());
    };
    Err(button_err(id, InvalidCode::TwoWaysToTranslate { what }))
}

/// `code`, found on the button `id`.
fn button_err(id: &ComponentId, code: InvalidCode) -> TemplateError {
    domain_err(TemplateInvalid {
        at: Location::Component(id.clone()),
        code,
    })
}

/// A text of a template: what it says, and what it says in other languages.
type Text = (Option<String>, BTreeMap<LanguageTag, String>);

/// The text `field` of `node`, written alone or with its languages beside
/// it.
fn map_text(node: &Value, field: &str) -> Result<Text, InvalidCode> {
    let Some(entries) = node.get(field).and_then(Value::as_object) else {
        return Ok((opt_str(node, field), BTreeMap::new()));
    };
    // The schema asks for a text in each.
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let (own, others) = by_language(entries, ByLanguage::Text)?;
    let others = others
        .into_iter()
        .map(|(language, value)| (language, text(value)))
        .collect();
    Ok((Some(text(own)), others))
}

/// What is written by language, as a template has it.
type Entries = serde_json::Map<String, Value>;

/// `entries`, the languages of `what`, apart: its own is the one in English,
/// `en` or else the first variant by its name; and the rest are its other
/// languages.
fn by_language(
    entries: &Entries,
    what: ByLanguage,
) -> Result<(&Value, BTreeMap<LanguageTag, &Value>), InvalidCode> {
    let mut languages = BTreeMap::new();
    for (raw, value) in entries {
        languages.insert(LanguageTag::parse(raw)?, value);
    }
    // In their order `en` goes before its variants.
    let english = languages
        .keys()
        .find(|language| language.is_english())
        .cloned();
    let own = english
        .and_then(|english| languages.remove(&english))
        .ok_or(InvalidCode::MissingEnglish { what })?;
    Ok((own, languages))
}

/// The label and the sublabel of a button or of a face, and what they say in
/// other languages when they have them beside them.
#[derive(Default)]
struct Texts {
    label: Option<String>,
    sublabel: Option<String>,
    languages: BTreeMap<LanguageTag, FaceEntry>,
}

/// The texts of `node`, the button `id` or one of its faces.
fn map_texts(node: &Value, id: &ComponentId) -> Result<Texts, TemplateError> {
    let text = |field| map_text(node, field).map_err(|code| button_err(id, code));
    let (label, labels) = text("label")?;
    let (sublabel, sublabels) = text("sublabel")?;
    let mut languages: BTreeMap<LanguageTag, FaceEntry> = BTreeMap::new();
    for (language, label) in labels {
        languages.entry(language).or_default().label = Some(label);
    }
    for (language, sublabel) in sublabels {
        languages.entry(language).or_default().sublabel = Some(sublabel);
    }
    Ok(Texts {
        label,
        sublabel,
        languages,
    })
}

/// The texts of a face's `languages`, by language, each language checked by
/// the domain as a button's. An entry without a text gives none.
fn map_face_languages(
    state: &Value,
    id: &ComponentId,
) -> Result<BTreeMap<LanguageTag, FaceEntry>, TemplateError> {
    let Some(entries) = state.get("languages").and_then(Value::as_object) else {
        return Ok(BTreeMap::new());
    };
    let mut languages = BTreeMap::new();
    for (raw, entry) in entries {
        let language = LanguageTag::parse(raw).map_err(|code| button_err(id, code))?;
        let entry = FaceEntry {
            label: opt_str(entry, "label"),
            sublabel: opt_str(entry, "sublabel"),
        };
        if entry != FaceEntry::default() {
            languages.insert(language, entry);
        }
    }
    Ok(languages)
}

/// A button's `repeat`: its `keys`, as a button's `keys`, and its
/// `every_ms`. The domain keeps `every_ms` at 10 or more, and the repeat to
/// a button with only a tap.
fn map_repeat(node: &Value) -> Result<RepeatAction, TemplateError> {
    let keys = node
        .get("keys")
        .ok_or_else(|| TemplateError::Unexpected("a repeat has no keys".into()))?;
    let every = node
        .get("every_ms")
        .and_then(Value::as_u64)
        .map(Duration::from_millis)
        .ok_or_else(|| bad_number("every_ms"))?;
    Ok(RepeatAction {
        keys: map_keys(keys)?,
        every,
    })
}

#[cfg(test)]
impl FsTemplateSource {
    /// The mapping `load_package` does after the shape check, without the
    /// schema: what the drift test needs to see a field the mapper ignores.
    fn map_unchecked(
        &self,
        doc: &Value,
        assets: &TemplateAssets,
    ) -> Result<Template, TemplateError> {
        let version = schema_version(doc)?.ok_or_else(|| missing("schema_version"))?;
        let mut images = ImageLoader::new(assets);
        Ok(self.map_template(doc, version, &mut images)?.template)
    }
}

impl TemplateSource for FsTemplateSource {
    fn load(&self, reference: &str) -> Result<Template, TemplateError> {
        let yaml = std::fs::read_to_string(Path::new(reference)).map_err(|e| {
            TemplateError::Read(ReadProblem::Unreadable {
                reference: reference.to_string(),
                detail: e.to_string(),
            })
        })?;
        self.load_str(&yaml)
    }
}

/// The most distinct image files a template may bring, and the most bytes
/// between them. `template.yaml` does not count.
const MAX_TEMPLATE_IMAGES: usize = 64;
const MAX_TEMPLATE_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

/// The most pictures of its widgets that are looked for, those that are wrong too:
/// twice as many as a template may bring.
const MOST_LOOKED_FOR: usize = 2 * MAX_TEMPLATE_IMAGES;

/// The most widgets a template can change something of.
const MAX_CHANGED_WIDGETS: usize = 16;

/// What a template changes of its widgets, from the `widget.yaml` of each.
#[derive(Default)]
struct ChangedWidgets {
    looks: BTreeMap<WidgetName, WidgetLooks>,
    /// The image of each of their pictures, by its path from the template's folder.
    pictures: BTreeMap<ImagePath, ImageRef>,
    notes: Vec<(WidgetName, WidgetNote)>,
    /// Why each picture that is left out is.
    unread: BTreeMap<ImagePath, TemplateError>,
}

impl ChangedWidgets {
    /// Of the widgets `names`, those the buttons of the template ask for, in their
    /// order: no other folder of `widgets/` is read, and of those with a file only the
    /// first [`MAX_CHANGED_WIDGETS`]. What is wrong is noted and left out, each thing by
    /// itself.
    fn read<'a>(names: impl Iterator<Item = &'a WidgetName>, images: &mut ImageLoader<'_>) -> Self {
        let mut all = Self::default();
        let mut seen = BTreeSet::new();
        let names = names.filter(|&name| seen.insert(name));
        let with_file: Vec<_> = names
            .filter(|name| images.assets.has_widget_file(name))
            .collect();
        for (place, name) in with_file.into_iter().enumerate() {
            if place < MAX_CHANGED_WIDGETS {
                all.read_one(name, images);
            } else {
                all.notes.push((name.clone(), WidgetNote::TooMany));
            }
        }
        all
    }

    fn read_one(&mut self, name: &WidgetName, images: &mut ImageLoader<'_>) {
        let text = match images.assets.read_widget_file(name, MAX_WIDGET_FILE) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| WidgetNote::NotYaml),
            Err(FileProblem::TooLarge { .. } | FileProblem::Grew) => Err(WidgetNote::TooLarge),
            Err(_) => Err(WidgetNote::NotRead),
        };
        let (mut changed, mut notes) = match text {
            Ok(text) => read_widget(&text),
            Err(note) => (WidgetLooks::default(), vec![note]),
        };
        for (look, parts) in &mut changed.looks {
            parts.retain(|part, value| {
                let PartValue::Image(path) = value else {
                    return true;
                };
                let path = path.in_widget(name);
                let image = images.load_for_widget(path.clone());
                let is_read = image.is_ok();
                match image {
                    Ok(image) => {
                        self.pictures.insert(path, image);
                    }
                    Err(why) => {
                        self.unread.insert(path, why);
                        notes.push(WidgetNote::ImageNotRead {
                            at: format!("{}.{}", look.as_str(), part.as_str()),
                        });
                    }
                }
                is_read
            });
        }
        self.looks.insert(name.clone(), changed);
        let notes = notes.into_iter().map(|note| (name.clone(), note));
        self.notes.extend(notes);
    }
}

/// The images of one template, read as its components reference them: each
/// file once, in order of first appearance, so its index is its `ImageRef`.
/// A file is known by its canonical path, so two spellings of it (another
/// case, on a disk that ignores it) are one image, and it counts once
/// towards the template's limits. An icon Plinth brings, named in an `icon`,
/// is taken from `icon_library` once per name and counts for no limit.
struct ImageLoader<'a> {
    assets: &'a TemplateAssets,
    images: Vec<ImageAsset>,
    /// How many of `images` are files, and their bytes.
    files: usize,
    bytes: u64,
    by_path: HashMap<ImagePath, usize>,
    by_file: HashMap<PathBuf, usize>,
    by_name: HashMap<NamedIcon, usize>,
    /// How many pictures of its widgets have been looked for.
    looked_for: usize,
}

impl<'a> ImageLoader<'a> {
    fn new(assets: &'a TemplateAssets) -> Self {
        Self {
            assets,
            images: Vec::new(),
            files: 0,
            bytes: 0,
            by_path: HashMap::new(),
            by_file: HashMap::new(),
            by_name: HashMap::new(),
            looked_for: 0,
        }
    }

    /// The image at `raw` for `use_`: an icon Plinth brings when `raw`
    /// starts with `lucide:` or `game:`; otherwise a file, read, described
    /// and judged by `ImagePolicy` for `use_`, or the one already read for
    /// that file, judged again for `use_`.
    fn load(&mut self, raw: &str, use_: ImageUse) -> Result<ImageRef, TemplateError> {
        if let Some(named) = NamedIcon::parse(raw) {
            return self.library(raw, named, use_);
        }
        let path = ImagePath::parse(raw).map_err(domain_err)?;
        self.load_file(path, use_)
    }

    /// The image file at `path` for `use_`.
    fn load_file(&mut self, path: ImagePath, use_: ImageUse) -> Result<ImageRef, TemplateError> {
        if let Some(&index) = self.by_path.get(&path) {
            return self.reuse(index, use_);
        }
        // The safe read goes first: a link is refused before its target can
        // be recognised as a file already read.
        let bytes = self.assets.read(&path, use_.limits().max_bytes)?;
        let file = self.canonical(&path)?;
        if let Some(&index) = self.by_file.get(&file) {
            self.by_path.insert(path, index);
            return self.reuse(index, use_);
        }
        let facts = describe(&bytes).map_err(|e| {
            let code = match e {
                // Bytes in no format Plinth reads are not what the extension says.
                ImageError::NotAnImage => InvalidCode::ImageFormatMismatch {
                    path: path.as_str().to_string(),
                    kind: path.kind(),
                },
                ImageError::Malformed(reason) => InvalidCode::ImageNotSupported {
                    path: path.as_str().to_string(),
                    reason,
                },
            };
            domain_err(code.into())
        })?;
        check(&path, &facts, use_)?;
        let asset = ImageAsset {
            origin: ImageOrigin::File(path.clone()),
            kind: facts.kind,
            width: facts.width,
            height: facts.height,
            animated: facts.animated,
            bytes: bytes.into(),
        };
        let files = self.files + 1;
        let total = self
            .bytes
            .saturating_add(u64::try_from(asset.bytes.len()).unwrap_or(u64::MAX));
        if files > MAX_TEMPLATE_IMAGES || total > MAX_TEMPLATE_IMAGE_BYTES {
            return Err(domain_err(
                InvalidCode::TemplateAssetsTooLarge {
                    files,
                    bytes: total,
                }
                .into(),
            ));
        }
        let index = self.images.len();
        self.images.push(asset);
        self.files = files;
        self.bytes = total;
        self.by_path.insert(path, index);
        self.by_file.insert(file, index);
        Ok(ImageRef(index))
    }

    /// The picture at `path` for the key of a widget, with the limits of the image of a
    /// button, or why it cannot be one. One that goes wrong does not stop the
    /// template, so nothing else ends a file with thousands of them: one there is no
    /// room for is not read, and past [`MOST_LOOKED_FOR`] none is looked for.
    fn load_for_widget(&mut self, path: ImagePath) -> Result<ImageRef, TemplateError> {
        const USE: ImageUse = ImageUse::ButtonImage;
        if !self.by_path.contains_key(&path) {
            self.looked_for += 1;
            let no_room = |bytes: u64| {
                let (files, bytes) = (self.files + 1, self.bytes.saturating_add(bytes));
                domain_err(InvalidCode::TemplateAssetsTooLarge { files, bytes }.into())
            };
            if self.looked_for > MOST_LOOKED_FOR {
                return Err(no_room(0));
            }
            let max = USE.limits().max_bytes;
            let (bytes, is_read) = match self.assets.unwritten(&path) {
                Some(new) => (u64::try_from(new.len()).unwrap_or(u64::MAX), false),
                None => {
                    let found = self.assets.find(&path, max)?;
                    (found.bytes, self.by_file.contains_key(&found.path))
                }
            };
            let has_room = self.files < MAX_TEMPLATE_IMAGES
                && self.bytes.saturating_add(bytes) <= MAX_TEMPLATE_IMAGE_BYTES;
            if !has_room && !is_read {
                return Err(no_room(bytes));
            }
        }
        self.load_file(path, USE)
    }

    /// The icon Plinth brings named `raw`, only in an `icon`: taken from
    /// `icon_library` as it is, or the one already taken for that name.
    fn library(
        &mut self,
        raw: &str,
        named: Result<NamedIcon, IconNameError>,
        use_: ImageUse,
    ) -> Result<ImageRef, TemplateError> {
        let name = raw.to_string();
        if use_ != ImageUse::Icon {
            return Err(TemplateError::Icon(IconProblem::OutOfPlace { name }));
        }
        let icon = named.map_err(|error| {
            let name = name.clone();
            TemplateError::Icon(match error {
                IconNameError::NoFolder => IconProblem::NoFolder { name },
                IconNameError::Malformed => IconProblem::Malformed { name },
            })
        })?;
        if let Some(&index) = self.by_name.get(&icon) {
            return Ok(ImageRef(index));
        }
        let bytes =
            icon_library::svg(&icon).ok_or(TemplateError::Icon(IconProblem::Unknown { name }))?;
        let facts = describe(bytes).map_err(|e| {
            let code = match e {
                ImageError::NotAnImage => InvalidCode::ImageFormatMismatch {
                    path: raw.to_string(),
                    kind: ImageKind::Svg,
                },
                ImageError::Malformed(reason) => InvalidCode::ImageNotSupported {
                    path: raw.to_string(),
                    reason,
                },
            };
            domain_err(code.into())
        })?;
        let index = self.images.len();
        self.images.push(ImageAsset {
            origin: ImageOrigin::Library(icon.clone()),
            kind: facts.kind,
            width: facts.width,
            height: facts.height,
            animated: facts.animated,
            bytes: bytes.into(),
        });
        self.by_name.insert(icon, index);
        Ok(ImageRef(index))
    }

    /// A file already read, used again: it has to fit `use_` as well.
    fn reuse(&self, index: usize, use_: ImageUse) -> Result<ImageRef, TemplateError> {
        let image = &self.images[index];
        if let ImageOrigin::File(path) = &image.origin {
            check(path, &image.facts(), use_)?;
        }
        Ok(ImageRef(index))
    }

    /// The canonical path of an image the safe read has just accepted. One that is
    /// not written yet has none, and its name is no other's.
    fn canonical(&self, path: &ImagePath) -> Result<PathBuf, TemplateError> {
        if self.assets.unwritten(path).is_some() {
            return Ok(PathBuf::from(path.as_str()));
        }
        let Some(root) = self.assets.folder() else {
            return Err(TemplateError::Unexpected(format!(
                "`{}` has no template folder",
                path.as_str()
            )));
        };
        let mut full = root.to_path_buf();
        full.extend(path.parts());
        full.canonicalize().map_err(|e| {
            TemplateError::Image(ImageProblem::Unreadable {
                path: path.as_str().to_string(),
                detail: e.to_string(),
            })
        })
    }

    fn finish(&mut self) -> Vec<ImageAsset> {
        std::mem::take(&mut self.images)
    }
}

/// The template's `effects`, each one the default when it is not given. The
/// schema already keeps every value inside the catalogue.
fn map_effects(node: Option<&Value>) -> Result<Effects, TemplateError> {
    let mut effects = Effects::default();
    let Some(node) = node else {
        return Ok(effects);
    };
    if let Some(name) = opt_str(node, "page_transition") {
        effects.page_transition = match name.as_str() {
            "slide" => PageTransition::Slide,
            "fade" => PageTransition::Fade,
            "none" => PageTransition::None,
            other => {
                return Err(TemplateError::Unexpected(format!(
                    "unknown page transition `{other}`"
                )))
            }
        };
    }
    if let Some(name) = opt_str(node, "press") {
        effects.press = match name.as_str() {
            "lighten" => PressEffect::Lighten,
            "sink" => PressEffect::Sink,
            "none" => PressEffect::None,
            other => {
                return Err(TemplateError::Unexpected(format!(
                    "unknown press effect `{other}`"
                )))
            }
        };
    }
    if let Some(name) = opt_str(node, "long_press") {
        effects.long_press = match name.as_str() {
            "fill" => LongPressEffect::Fill,
            "pulse" => LongPressEffect::Pulse,
            "none" => LongPressEffect::None,
            other => {
                return Err(TemplateError::Unexpected(format!(
                    "unknown long press effect `{other}`"
                )))
            }
        };
    }
    if let Some(name) = opt_str(node, "hold") {
        effects.hold = match name.as_str() {
            "glow" => HoldEffect::Glow,
            "none" => HoldEffect::None,
            other => {
                return Err(TemplateError::Unexpected(format!(
                    "unknown hold effect `{other}`"
                )))
            }
        };
    }
    if let Some(name) = opt_str(node, "loop") {
        effects.loop_effect = match name.as_str() {
            "pulse" => LoopEffect::Pulse,
            "glow" => LoopEffect::Glow,
            "none" => LoopEffect::None,
            other => {
                return Err(TemplateError::Unexpected(format!(
                    "unknown loop effect `{other}`"
                )))
            }
        };
    }
    Ok(effects)
}

/// The template's `gestures`, each time the default when it is not given.
/// The domain keeps them in their ranges, as the schema does.
fn map_gestures(node: Option<&Value>) -> Result<GestureTimes, TemplateError> {
    let defaults = GestureTimes::default();
    let Some(node) = node else {
        return Ok(defaults);
    };
    let ms = |field: &str, default: Duration| -> Result<u64, TemplateError> {
        match node.get(field) {
            None => Ok(u64::try_from(default.as_millis()).unwrap_or(u64::MAX)),
            Some(value) => value.as_u64().ok_or_else(|| bad_number(field)),
        }
    };
    let long_press = ms("long_press_ms", defaults.long_press())?;
    let double_tap = ms("double_tap_ms", defaults.double_tap())?;
    GestureTimes::new(long_press, double_tap).map_err(|code| domain_err(code.into()))
}

/// The background `field` of `node` (the root's `background` or
/// `panel_background`, or a page's `background`), read with the limits of a
/// background, or `None` if it has none.
fn map_background(
    node: &Value,
    field: &str,
    images: &mut ImageLoader<'_>,
) -> Result<Option<ImageRef>, TemplateError> {
    node.get(field)
        .and_then(|background| background.get("image"))
        .and_then(Value::as_str)
        .map(|raw| images.load(raw, ImageUse::Background))
        .transpose()
}

/// A sidebar button covers one cell, so a `row_span` or `col_span` written
/// on it is refused, even a 1 the domain could not tell from none.
fn reject_sidebar_spans(nodes: &[Value]) -> Result<(), TemplateError> {
    for node in nodes {
        let position = node.get("position");
        for field in ["row_span", "col_span"] {
            if position.and_then(|p| p.get(field)).is_some() {
                return Err(domain_err(TemplateInvalid {
                    at: Location::Component(ComponentId::new(str_field(node, "id")?)),
                    code: InvalidCode::NotAllowedInSidebar { field },
                }));
            }
        }
    }
    Ok(())
}

/// Whether `ImagePolicy` lets the image at `path` serve `use_`.
fn check(path: &ImagePath, facts: &ImageFacts, use_: ImageUse) -> Result<(), TemplateError> {
    ImagePolicy::check(path, facts, use_)
        .map_err(|problem| domain_err(problem.into_code(path, use_).into()))
}

/// `keys` is one step (a text) or a list of steps; the schema has already
/// checked its shape, the domain checks its length.
fn map_keys(node: &Value) -> Result<KeyMacro, TemplateError> {
    let steps = match node {
        Value::String(step) => vec![parse_chord(step)?],
        Value::Array(items) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .ok_or_else(|| TemplateError::Unexpected("a `keys` step must be text".into()))
                    .and_then(parse_chord)
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => {
            return Err(TemplateError::Unexpected(
                "`keys` must be text or a list".into(),
            ))
        }
    };
    KeyMacro::new(steps).map_err(domain_err)
}

/// The `steps` of the button `id`, of its tap or of one of its gestures,
/// each a `keys` (with an optional `hold_ms`), a `wait_ms` or an `action`
/// the catalog resolves; the schema has already checked their shape, the
/// domain checks the rules of a sequence. Every error names the button, and
/// an error in a step's keys or action names the step too, counted from 1.
fn map_steps(id: &str, steps: &Value, catalog: &ActionCatalog) -> Result<Sequence, TemplateError> {
    let items = steps.as_array().ok_or_else(|| {
        TemplateError::Unexpected(format!("`{id}` has `steps` that are not a list"))
    })?;
    let steps = items
        .iter()
        .enumerate()
        .map(|(index, step)| map_step(id, index + 1, step, catalog))
        .collect::<Result<Vec<_>, _>>()?;
    Sequence::new(steps).map_err(|code| {
        domain_err(TemplateInvalid {
            at: Location::Component(ComponentId::new(id)),
            code,
        })
    })
}

/// Step `n` of the button `id`: its `keys` with its `hold_ms` (none is a
/// tap), its `wait_ms`, or its `action`, a game or a panel action.
fn map_step(
    id: &str,
    n: usize,
    step: &Value,
    catalog: &ActionCatalog,
) -> Result<Step, TemplateError> {
    let ms = |field: &str| -> Result<Option<Duration>, TemplateError> {
        step.get(field)
            .map(|value| {
                value
                    .as_u64()
                    .map(Duration::from_millis)
                    .ok_or_else(|| bad_number(field))
            })
            .transpose()
    };
    let in_step = |error: TemplateError| TemplateError::InStep {
        id: id.to_string(),
        step: n,
        error: Box::new(error),
    };
    if let Some(keys) = step.get("keys") {
        let keys = map_keys(keys).map_err(in_step)?;
        let hold = ms("hold_ms")?.unwrap_or(Duration::ZERO);
        return Ok(Step::Keys { keys, hold });
    }
    if let Some(wait) = ms("wait_ms")? {
        return Ok(Step::Wait(wait));
    }
    if let Some(raw) = opt_str(step, "action") {
        return match catalog.resolve(&raw) {
            Ok(Action::App(app)) => Ok(Step::App(app)),
            Ok(Action::Game(game)) => Ok(Step::Game(game)),
            // The catalog only resolves app and game actions.
            Ok(
                Action::Keys(_)
                | Action::Sequence(_)
                | Action::Hold(_)
                | Action::Loop(_)
                | Action::Repeat(_),
            ) => Err(in_step(TemplateError::Unexpected(format!(
                "`{raw}` cannot be a step"
            )))),
            Err(e) => Err(in_step(e.into())),
        };
    }
    Err(TemplateError::Unexpected(format!(
        "`{id}` has a step without `keys`, `wait_ms` or `action`"
    )))
}

/// The template's `schema_version`, parsed; `None` when it has none, which
/// the schema then reports. It has to be YAML text: `1.0` unquoted is a
/// number, and `1.10` would read as `1.1`.
fn schema_version(doc: &Value) -> Result<Option<SchemaVersion>, TemplateError> {
    let Some(node) = doc.get("schema_version") else {
        return Ok(None);
    };
    let raw = node
        .as_str()
        .ok_or(TemplateError::Version(VersionProblem::NotQuoted))?;
    SchemaVersion::parse(raw).map(Some).map_err(|_| {
        TemplateError::Version(VersionProblem::NotSupported {
            version: raw.to_string(),
        })
    })
}

/// The page's `id`, which the schema requires: a declared page id, or the
/// domain's reason why it is not one.
fn map_page_id(page: &Value) -> Result<PageId, TemplateError> {
    let raw = str_field(page, "id")?;
    PageId::declared(&raw).map_err(|e| {
        domain_err(
            InvalidCode::InvalidPageId {
                id: e.raw,
                reason: e.reason,
            }
            .into(),
        )
    })
}

/// The folder's `id`, which the schema requires: a folder id, or the
/// domain's reason why it is not one.
fn map_folder_id(folder: &Value) -> Result<FolderId, TemplateError> {
    let raw = str_field(folder, "id")?;
    FolderId::new(&raw).map_err(|e| {
        domain_err(
            InvalidCode::InvalidFolderId {
                id: e.raw,
                reason: e.reason,
            }
            .into(),
        )
    })
}

/// The optional title of the template, the `name` of its `metadata`, and those
/// in other languages, each checked by the domain. One that fails in another
/// language ends with it, as `InLanguage` does.
fn map_titles(
    metadata: &Value,
) -> Result<(Option<TemplateTitle>, BTreeMap<LanguageTag, TemplateTitle>), TemplateError> {
    let refused = |code: InvalidCode| {
        domain_err(TemplateInvalid {
            at: Location::Template,
            code,
        })
    };
    let title = |raw: &str| {
        TemplateTitle::new(raw).map_err(|reason| refused(InvalidCode::InvalidTitle { reason }))
    };
    let (own, others) = map_text(metadata, "name").map_err(refused)?;
    let own = own.as_deref().map(title).transpose()?;
    let others = others
        .into_iter()
        .map(|(language, raw)| match title(&raw) {
            Ok(title) => Ok((language, title)),
            Err(error) => Err(error.in_language(language)),
        })
        .collect::<Result<_, _>>()?;
    Ok((own, others))
}

/// `raw` as a display name, or the domain's reason why it is not one, of the
/// page or the folder `at`.
fn display_name(raw: &str, at: &Location) -> Result<DisplayName, TemplateError> {
    DisplayName::new(raw).map_err(|e| {
        domain_err(TemplateInvalid {
            at: at.clone(),
            code: InvalidCode::InvalidName { reason: e.reason },
        })
    })
}

/// The optional `name` of `node`, the page or the folder `at`, and its name in
/// other languages, beside it or in its `languages`: each language checked by
/// the domain, and each name as `display_name` does. A name in another
/// language that fails ends with it, as `InLanguage` does.
fn map_names(
    node: &Value,
    at: &Location,
) -> Result<(Option<DisplayName>, BTreeMap<LanguageTag, DisplayName>), TemplateError> {
    let refused = |code: InvalidCode| {
        domain_err(TemplateInvalid {
            at: at.clone(),
            code,
        })
    };
    let apart = node.get("languages").and_then(Value::as_object);
    if apart.is_some() && says_by_language(node) {
        return Err(refused(InvalidCode::TwoWaysToTranslate {
            what: ByLanguage::Text,
        }));
    }
    let (own, mut others) = map_text(node, "name").map_err(refused)?;
    for (raw, entry) in apart.into_iter().flatten() {
        let language = LanguageTag::parse(raw).map_err(refused)?;
        // The schema asks every entry for its `name`.
        if let Some(name) = opt_str(entry, "name") {
            others.insert(language, name);
        }
    }
    let own = own.map(|raw| display_name(&raw, at)).transpose()?;
    let others = others
        .into_iter()
        .map(|(language, raw)| match display_name(&raw, at) {
            Ok(name) => Ok((language, name)),
            Err(error) => Err(error.in_language(language)),
        })
        .collect::<Result<_, _>>()?;
    Ok((own, others))
}

/// The `tone` of a button or a face, one of the twelve the schema lists.
fn map_tone(node: &Value) -> Result<Option<Tone>, TemplateError> {
    opt_str(node, "tone")
        .map(|raw| {
            raw.parse::<Tone>()
                .map_err(|()| TemplateError::Unexpected(format!("unknown tone `{raw}`")))
        })
        .transpose()
}

fn domain_err(e: TemplateInvalid) -> TemplateError {
    e.into()
}

fn theme_err(e: TemplateInvalid) -> TemplateError {
    TemplateError::Theme(ThemeProblem::Invalid(Box::new(e)))
}

/// `field` is not there.
fn missing(field: &str) -> TemplateError {
    TemplateError::Missing {
        field: field.to_string(),
    }
}

/// `field` is not a number Plinth takes.
fn bad_number(field: &str) -> TemplateError {
    TemplateError::Number {
        field: field.to_string(),
    }
}

/// A theme value written the one way its kind allows. A font family is never
/// written in a template: its only token is fixed.
fn parse_scalar(kind: TokenKind, raw: &Value) -> Option<TokenValue> {
    match kind {
        TokenKind::Color => raw
            .as_str()
            .and_then(parse_hex_color)
            .map(TokenValue::Color),
        TokenKind::Dimension => raw.as_str().and_then(parse_px).map(TokenValue::Px),
        TokenKind::Duration => raw.as_str().and_then(parse_ms).map(TokenValue::Ms),
        TokenKind::FontWeight => parse_font_weight(raw).map(TokenValue::FontWeight),
        TokenKind::Number => parse_hundredths(raw).map(TokenValue::Number),
        TokenKind::FontFamily => None,
    }
}

/// YAML reads `key: #1e1e2e` as `key:` and a comment, so the value is `null`.
fn reject_empty_theme_values(doc: &Value) -> Result<(), TemplateError> {
    let Some(entries) = doc.get("theme").and_then(Value::as_object) else {
        return Ok(());
    };
    match entries.iter().find(|(_, value)| value.is_null()) {
        Some((name, _)) => Err(TemplateError::Theme(ThemeProblem::NoValue {
            token: name.clone(),
        })),
        None => Ok(()),
    }
}

fn str_field(node: &Value, key: &str) -> Result<String, TemplateError> {
    node.get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| missing(key))
}

/// `metadata.imported_from`: the app, the profile's format and its name.
fn map_imported_from(node: &Value) -> Result<ImportedFrom, TemplateError> {
    let app = match str_field(node, "app")?.as_str() {
        "streamdeck" => ImportApp::StreamDeck,
        other => {
            return Err(TemplateError::Unexpected(format!(
                "unknown import app `{other}`"
            )))
        }
    };
    Ok(ImportedFrom {
        app,
        format: str_field(node, "format")?,
        profile: str_field(node, "profile")?,
    })
}

fn opt_str(node: &Value, key: &str) -> Option<String> {
    node.get(key).and_then(Value::as_str).map(str::to_string)
}

/// The `grid` of a template or a page, if it declares one.
fn map_grid(node: &Value) -> Result<Option<GridSize>, TemplateError> {
    node.get("grid")
        .map(|grid| {
            Ok(GridSize {
                rows: u32::from(u16_field(grid, "rows")?),
                cols: u32::from(u16_field(grid, "cols")?),
            })
        })
        .transpose()
}

/// `u16_field` for a field that may be absent.
fn opt_u16_field(node: &Value, key: &str) -> Result<Option<u16>, TemplateError> {
    node.get(key).map(|_| u16_field(node, key)).transpose()
}

fn u16_field(node: &Value, key: &str) -> Result<u16, TemplateError> {
    node.get(key)
        .and_then(Value::as_u64)
        .and_then(|n| u16::try_from(n).ok())
        .ok_or_else(|| bad_number(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_domain::testing::{choice, performance_meter, values, word};
    use plinth_domain::theme::Tone;
    use plinth_domain::{
        ActionId, AppAction, Component, GameAction, LockRule, ParamValue, ScanCode, TitleProblem,
        TokenValue, ViewKey, WidgetName, WidgetUse,
    };

    fn catalog() -> ActionCatalog {
        ActionCatalog::from_actions([ActionId::new("v_eject")])
    }

    const VALID: &str = r#"
schema_version: "1"
metadata:
  game: "Star Citizen"
  version: "4.0"
  author: "dev"
pages:
  - id: main
    components:
      - id: eject
        position: { row: 0, col: 0 }
        action: "v_eject"
        label: "Eject"
sidebar:
  default_side: right
  components:
    - id: lock
      position: { row: 0, col: 0 }
      action: "app.toggle_lock"
"#;

    #[test]
    fn loads_valid_template() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_str(VALID).unwrap();
        assert_eq!(template.page_count(), 1);
        assert_eq!(template.metadata().game, "Star Citizen");
    }

    /// `VALID` with `extra` added to its `metadata`.
    fn with_metadata(extra: &str) -> String {
        VALID.replace(
            "  author: \"dev\"\n",
            &format!("  author: \"dev\"\n{extra}"),
        )
    }

    #[test]
    fn the_import_mark_is_read_into_the_metadata() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let marked = src
            .load_str(&with_metadata(
                "  imported_from: { app: streamdeck, format: \"3.0\", profile: \"MESH\" }\n",
            ))
            .unwrap();
        assert_eq!(
            marked.metadata().imported_from,
            Some(ImportedFrom {
                app: ImportApp::StreamDeck,
                format: "3.0".into(),
                profile: "MESH".into(),
            })
        );
        // Without it, a template was not imported.
        assert_eq!(src.load_str(VALID).unwrap().metadata().imported_from, None);
    }

    #[test]
    fn the_schema_refuses_a_wrong_import_mark() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for mark in [
            "{ app: opendeck, format: \"3.0\", profile: \"MESH\" }",
            "{ app: streamdeck, format: \"3.0\" }",
            "{ app: streamdeck, format: \"3.0\", profile: \"MESH\", device: \"XL\" }",
        ] {
            let error = src
                .load_str(&with_metadata(&format!("  imported_from: {mark}\n")))
                .unwrap_err();
            assert!(
                error.to_string().starts_with(
                    "the template does not satisfy the schema at `/metadata/imported_from"
                ),
                "{mark}: {}",
                error
            );
        }
    }

    #[test]
    fn a_page_needs_a_declared_id() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let page = |id_line: &str, button: &str| {
            format!(
                "  - {id_line}components:\n      - {{ id: {button}, position: {{ row: 0, col: 0 }}, action: \"v_eject\" }}\n"
            )
        };
        let template = |pages: &str| {
            format!(
                "schema_version: \"1\"\nmetadata: {{ game: SC, version: \"4.0\", author: dev }}\npages:\n{pages}sidebar: {{ default_side: right, components: [] }}\n"
            )
        };

        let missing = src.load_str(&template(&page("", "a"))).unwrap_err();
        assert!(
            missing
                .to_string()
                .starts_with("the template does not satisfy the schema at `/pages/0`: "),
            "{}",
            missing.to_string()
        );

        let invalid = src
            .load_str(&template(&page("id: Main\n    ", "a")))
            .unwrap_err();
        assert_eq!(
            invalid.to_string(),
            "`Main` is not a valid page id: it must start with a lower-case letter"
        );

        let two = format!(
            "{}{}",
            page("id: main\n    ", "a"),
            page("id: other\n    ", "b")
        );
        let loaded = src.load_str(&template(&two)).unwrap();
        let ids: Vec<&str> = loaded.pages().iter().map(|p| p.id().as_str()).collect();
        assert_eq!(ids, vec!["main", "other"]);
    }

    /// `main` opens `raid` (no `after_press`, two pages), whose first page
    /// opens `marks` (`home`, one page). Every folder page has a way back.
    const WITH_FOLDERS: &str = r#"
schema_version: "1"
metadata: { game: "WoW", version: "1", author: "dev" }
pages:
  - id: main
    components:
      - { id: open_raid, position: { row: 0, col: 0 }, action: "app.open_folder:raid" }
folders:
  - id: raid
    pages:
      - id: ground
        components:
          - { id: raid_back, position: { row: 0, col: 0 }, action: "app.back" }
          - { id: open_marks, position: { row: 0, col: 1 }, action: "app.open_folder:marks" }
      - id: boss
        components:
          - { id: raid_home, position: { row: 0, col: 0 }, action: "app.home" }
          - { id: eject, position: { row: 0, col: 1 }, action: "v_eject" }
  - id: marks
    after_press: home
    pages:
      - id: skull
        components:
          - { id: marks_back, position: { row: 0, col: 0 }, action: "app.back" }
sidebar: { default_side: right, components: [] }
"#;

    #[test]
    fn a_template_maps_its_folders() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_str(WITH_FOLDERS).unwrap();
        let folder = |id: &str| {
            template
                .folder(&FolderId::new(id).unwrap())
                .unwrap_or_else(|| panic!("no folder `{id}`"))
        };
        let pages = |id: &str| -> Vec<&str> {
            folder(id).pages().iter().map(|p| p.id().as_str()).collect()
        };

        let ids: Vec<&str> = template.folders().iter().map(|f| f.id().as_str()).collect();
        assert_eq!(ids, ["raid", "marks"]);
        assert_eq!(pages("raid"), ["ground", "boss"]);
        assert_eq!(pages("marks"), ["skull"]);
        assert_eq!(folder("raid").after_press(), AfterPress::Close);
        assert_eq!(folder("marks").after_press(), AfterPress::Home);
        let buttons: Vec<&str> = folder("raid").pages()[1]
            .components()
            .iter()
            .map(|c| c.id.as_str())
            .collect();
        assert_eq!(buttons, ["raid_home", "eject"]);
        // The root keeps only its own pages.
        assert_eq!(template.page_count(), 1);
    }

    #[test]
    fn a_page_and_a_folder_map_their_names() {
        let named = WITH_FOLDERS
            .replace("  - id: main\n", "  - id: main\n    name: \"Main\"\n")
            .replace("  - id: raid\n", "  - id: raid\n    name: \" Raid \"\n")
            .replace(
                "      - id: boss\n",
                "      - id: boss\n        name: \"Boss fight\"\n",
            );
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_str(&named).unwrap();
        let folder = |id: &str| template.folder(&FolderId::new(id).unwrap()).unwrap();
        let name = |name: Option<&DisplayName>| name.map(|n| n.as_str().to_string());

        assert_eq!(name(template.pages()[0].name()), Some("Main".into()));
        assert_eq!(name(folder("raid").name()), Some(" Raid ".into()));
        assert_eq!(name(folder("raid").pages()[0].name()), None);
        assert_eq!(
            name(folder("raid").pages()[1].name()),
            Some("Boss fight".into())
        );
        assert_eq!(name(folder("marks").name()), None);
        assert_eq!(name(folder("marks").pages()[0].name()), None);
    }

    #[test]
    fn maps_page_and_folder_languages() {
        let with = |main: &str, raid: &str, boss: &str| {
            WITH_FOLDERS
                .replace("  - id: main\n", &format!("  - id: main\n{main}"))
                .replace("  - id: raid\n", &format!("  - id: raid\n{raid}"))
                .replace("      - id: boss\n", &format!("      - id: boss\n{boss}"))
        };
        let src = FsTemplateSource::new(catalog()).unwrap();
        let load = |yaml: String| src.load_str(&yaml).map_err(|e| e.to_string());
        let tag = |raw: &str| LanguageTag::parse(raw).unwrap();
        let names = |entries: &[(&str, &str)]| -> BTreeMap<LanguageTag, DisplayName> {
            entries
                .iter()
                .map(|(language, name)| (tag(language), DisplayName::new(name).unwrap()))
                .collect()
        };

        let template = load(with(
            "    name: \"Main\"\n    languages: { es: { name: \"Principal\" }, fr-FR: { name: \"Accueil\" } }\n",
            "    languages: { es: { name: \"Banda\" } }\n",
            "        languages: { es: { name: \" Jefe \" } }\n",
        ))
        .unwrap();
        let folder = |id: &str| template.folder(&FolderId::new(id).unwrap()).unwrap();
        assert_eq!(
            template.pages()[0].names(),
            &names(&[("es", "Principal"), ("fr-FR", "Accueil")])
        );
        assert_eq!(
            template.pages()[0].name().map(DisplayName::as_str),
            Some("Main")
        );
        // A folder and a page without a `name` of their own take one by
        // language, kept as written.
        assert_eq!(folder("raid").names(), &names(&[("es", "Banda")]));
        assert_eq!(folder("raid").name(), None);
        assert_eq!(
            folder("raid").pages()[1].names(),
            &names(&[("es", " Jefe ")])
        );
        // Without `languages`, none.
        assert!(folder("raid").pages()[0].names().is_empty());
        assert!(folder("marks").names().is_empty());

        // A bad language names the page or the folder it is on.
        let bad = "languages: { Es: { name: \"x\" } }\n";
        assert_eq!(
            load(with(&format!("    {bad}"), "", "")).unwrap_err(),
            "page `main` has the language `Es`; a language is written like `es`, `es-ES` or `zh-Hans`"
        );
        assert_eq!(
            load(with("", &format!("    {bad}"), "")).unwrap_err(),
            "folder `raid` has the language `Es`; a language is written like `es`, `es-ES` or `zh-Hans`"
        );
        assert_eq!(
            load(with("", "", &format!("        {bad}"))).unwrap_err(),
            "page `boss` of folder `raid` has the language `Es`; a language is written like `es`, `es-ES` or `zh-Hans`"
        );
        // A name by language follows the rules of a name, and what fails
        // names the language.
        assert_eq!(
            load(with("    languages: { es: { name: \" \" } }\n", "", "")).unwrap_err(),
            "page `main` has an invalid name: it is empty (language `es`)"
        );
        assert_eq!(
            load(with(
                "",
                "    languages: { es: { name: \"Una banda de veinticinco jugadores\" } }\n",
                ""
            ))
            .unwrap_err(),
            "folder `raid` has an invalid name: it is longer than 24 characters (language `es`)"
        );
        // An entry takes only a `name`, and needs it; the schema says where.
        for entry in ["{ label: \"x\" }", "{ name: \"x\", keys: \"m\" }", "{}"] {
            let refused =
                load(with(&format!("    languages: {{ es: {entry} }}\n"), "", "")).unwrap_err();
            assert!(
                refused.starts_with(
                    "the template does not satisfy the schema at `/pages/0/languages/es"
                ),
                "{entry}: {refused}"
            );
        }
    }

    #[test]
    fn rejects_unknown_action_via_catalog() {
        let bad = VALID.replace("v_eject", "rm_rf_slash");
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src.load_str(&bad).unwrap_err();
        assert!(
            err.to_string().contains("unknown action"),
            "expected UnknownAction: {}",
            err
        );
    }

    #[test]
    fn rejects_schema_violation() {
        // Missing `position` in a component.
        let bad = r#"
schema_version: "1"
metadata: { game: SC, version: "4.0", author: dev }
pages:
  - id: main
    components:
      - id: eject
        action: "v_eject"
sidebar: { default_side: right, components: [] }
"#;
        let src = FsTemplateSource::new(catalog()).unwrap();
        assert!(src.load_str(bad).is_err());
    }
    /// A one-page template whose only component carries `component_body`
    /// (everything but `id` and `position`).
    fn with_component(component_body: &str) -> String {
        format!(
            r#"
schema_version: "1"
metadata: {{ game: WoW, version: "1", author: dev }}
pages:
  - id: main
    components:
      - id: btn
        position: {{ row: 0, col: 0 }}
        {component_body}
sidebar: {{ default_side: right, components: [] }}
"#
        )
    }

    fn keys_of(template: &Template) -> KeyMacro {
        match &template.pages()[0].components()[0].action {
            Some(Action::Keys(keys)) => keys.clone(),
            other => panic!("expected Action::Keys, got {other:?}"),
        }
    }

    #[test]
    fn loads_keys_text_and_list() {
        let src = FsTemplateSource::new(catalog()).unwrap();

        let text = src.load_str(&with_component(r#"keys: "shift+1""#)).unwrap();
        let keys = keys_of(&text);
        let chord = &keys.steps()[0];
        assert_eq!(chord.modifiers(), &[ScanCode::new(42)]);
        assert_eq!(chord.key(), ScanCode::new(2));

        let list = src
            .load_str(&with_component(r#"keys: ["c", "b"]"#))
            .unwrap();
        let steps: Vec<_> = keys_of(&list).steps().iter().map(|c| c.key()).collect();
        assert_eq!(steps, vec![ScanCode::new(46), ScanCode::new(48)]);
    }

    #[test]
    fn rejects_action_and_keys_together() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let body = "action: \"v_eject\"\n        keys: \"m\"";
        let err = src.load_str(&with_component(body)).unwrap_err();
        assert!(
            err.to_string().contains("does not satisfy the schema"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn rejects_component_without_action_or_keys() {
        // The schema lets a button without a tap through, for one that only
        // shows; the domain refuses one that neither fires nor shows.
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_component(r#"label: "Nothing""#))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "`btn` neither fires anything nor shows a source"
        );
    }

    // --- Show ---

    #[test]
    fn loads_a_button_that_only_shows() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let button = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].clone())
                .map_err(|e| e.to_string())
        };

        let clock = button("label: \"{value}\"\n        show: { source: clock }").unwrap();
        assert_eq!(clock.action, None);
        assert_eq!(clock.visual.label.as_deref(), Some("{value}"));
        assert_eq!(
            clock.show,
            Some(Show {
                source: Source::Clock(ClockFormat::default()),
                every_ms: None,
                faces: Vec::new(),
                decimal_mark: '.',
            })
        );

        let date =
            button("show: { source: clock, params: { format: \"dd/MM/yyyy\" }, every_ms: 60000 }")
                .unwrap();
        assert_eq!(
            date.show,
            Some(Show {
                source: Source::Clock(ClockFormat::parse("dd/MM/yyyy").unwrap()),
                every_ms: Some(60000),
                faces: Vec::new(),
                decimal_mark: '.',
            })
        );

        // With a tap that sends keys, it shows and presses.
        let both = button("keys: \"m\"\n        show: { source: clock }").unwrap();
        assert!(both.action.is_some());
        assert!(both.show.is_some());
    }

    #[test]
    fn loads_the_cpu_and_the_memory() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let shown = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].show.clone())
                .map_err(|e| e.to_string())
                .unwrap()
                .unwrap()
        };
        let show = |source: Source, every_ms: Option<u32>| Show {
            source,
            every_ms,
            faces: Vec::new(),
            decimal_mark: '.',
        };

        assert_eq!(
            shown("show: { source: system.cpu }"),
            show(Source::SystemCpu, None)
        );
        assert_eq!(
            shown("show: { source: system.cpu, every_ms: 5000 }"),
            show(Source::SystemCpu, Some(5000))
        );
        assert_eq!(
            shown("show: { source: system.memory }"),
            show(Source::SystemMemory(MemoryUnit::Percent), None)
        );
        assert_eq!(
            shown("show: { source: system.memory, params: { unit: percent } }"),
            show(Source::SystemMemory(MemoryUnit::Percent), None)
        );
        assert_eq!(
            shown("show: { source: system.memory, params: { unit: gb } }"),
            show(Source::SystemMemory(MemoryUnit::Gb), None)
        );
        // No params at all is no params.
        assert_eq!(
            shown("show: { source: system.cpu, params: {} }"),
            show(Source::SystemCpu, None)
        );
    }

    #[test]
    fn a_param_is_only_given_to_its_source() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let refused = |body: &str| src.load_str(&with_component(body)).unwrap_err().to_string();
        for (body, message) in [
            (
                "show: { source: system.cpu, params: { format: \"HH\" } }",
                "`btn` gives `format` to `system.cpu`, which does not take it",
            ),
            (
                "show: { source: clock, params: { unit: gb } }",
                "`btn` gives `unit` to `clock`, which does not take it",
            ),
            (
                "show: { source: system.cpu, params: { unit: percent } }",
                "`btn` gives `unit` to `system.cpu`, which does not take it",
            ),
            (
                "show: { source: system.memory, params: { format: \"HH:mm\" } }",
                "`btn` gives `format` to `system.memory`, which does not take it",
            ),
        ] {
            assert_eq!(refused(body), message, "{body}");
        }
    }

    #[test]
    fn a_button_that_shows_keeps_the_rules_of_a_button() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let refused = |body: &str| src.load_str(&with_component(body)).unwrap_err().to_string();
        for (body, message) in [
            (
                "hold: \"w\"\n        show: { source: clock }",
                "`btn` cannot `show` a source and `hold`, `loop` or `repeat`",
            ),
            (
                "action: \"app.toggle_lock\"\n        show: { source: clock }",
                "`btn` cannot `show` a source: its tap is a panel action",
            ),
            (
                "show: { source: clock }\n        long_press: { keys: \"m\" }",
                "`btn` has a `long_press` or a `double_tap` and no tap",
            ),
            (
                "show: { source: clock }\n        languages: { es: { keys: \"a\" } }",
                "`btn` has no tap and its language `es` gives one",
            ),
            (
                "show: { source: clock, params: { format: \"hh:mm\" } }",
                "`btn` has the clock format `hh:mm`; it is written with HH, mm, ss, dd, MM, yyyy and `:`, `/`, `-`, `.` or a space",
            ),
        ] {
            assert_eq!(refused(body), message, "{body}");
        }
    }

    #[test]
    fn the_schema_closes_show() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for body in [
            "show: { source: clock, every_ms: 400 }",
            "show: { source: clock, every_ms: 60001 }",
            "show: { source: weather }",
            "show: { source: clock, params: { zone: x } }",
            "show: { source: clock, params: { format: \"\" } }",
            "show: { every_ms: 1000 }",
            "show: { source: clock, label: \"x\" }",
            "show: { source: system.memory, params: { unit: tb } }",
            "show: { source: system.memory, params: { unit: GB } }",
            "show: { source: system.gpu }",
        ] {
            let err = src.load_str(&with_component(body)).unwrap_err();
            assert!(
                err.to_string().contains("does not satisfy the schema"),
                "{body}: {}",
                err
            );
        }
        // At the edges, it loads.
        for body in [
            "show: { source: clock, every_ms: 500 }",
            "show: { source: clock, every_ms: 60000 }",
        ] {
            assert!(src.load_str(&with_component(body)).is_ok(), "{body}");
        }
    }

    // --- Widgets ---

    /// The widget of a button of `body`.
    fn widget_of(body: &str) -> Result<WidgetUse, String> {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_component(body))
            .map_err(|error| error.to_string())?;
        let button = &template.pages()[0].components()[0];
        Ok(button.widget.clone().expect("the button has its widget"))
    }

    #[test]
    fn loads_a_button_with_a_widget() {
        // It needs no more than its name, and no widget has to be there.
        assert_eq!(
            widget_of("widget: { name: performance-meter }"),
            Ok(performance_meter(&[]))
        );
        assert_eq!(
            widget_of(
                "keys: \"m\"\n        widget: { name: my-clock, look: big_dial, params: { measure: memory, size: -3, turns: false }, hide_value: true }"
            ),
            Ok(WidgetUse {
                name: WidgetName::new("my-clock").unwrap(),
                look: Some(word("big_dial")),
                params: values(&[
                    ("measure", choice("memory")),
                    ("size", ParamValue::Number(-3)),
                    ("turns", ParamValue::Flag(false)),
                ]),
                hide_value: true,
            })
        );
    }

    /// With the gestures a template gives any button, and its keys by language.
    #[test]
    fn a_button_with_a_widget_loads_its_gestures() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let body = "widget: { name: performance-meter }
        label: { en: \"CPU\", es: \"Procesador\" }
        long_press: { keys: \"m\" }
        double_tap: { action: \"v_eject\" }";
        let template = match src.load_str(&with_component(body)) {
            Ok(template) => template,
            Err(error) => panic!("{error}"),
        };
        let button = &template.pages()[0].components()[0];
        assert!(button.widget.is_some());
        assert_eq!(button.action, None);
        assert!(matches!(button.long_press, Some(Action::Keys(_))));
        assert!(matches!(button.double_tap, Some(Action::Game(_))));
        assert_eq!(button.visual.label.as_deref(), Some("CPU"));
        let spanish = &button.languages[&LanguageTag::parse("es").unwrap()];
        assert_eq!(spanish.label.as_deref(), Some("Procesador"));
    }

    #[test]
    fn a_param_is_a_number_a_yes_or_no_or_an_option() {
        let with = |value: &str| {
            widget_of(&format!(
                "widget: {{ name: performance-meter, params: {{ measure: {value} }} }}"
            ))
            .map(|widget| widget.params[&word("measure")].clone())
        };
        let number = |n| Ok(ParamValue::Number(n));
        assert_eq!(with("0"), number(0));
        assert_eq!(with("2147483647"), number(i32::MAX));
        assert_eq!(with("-2147483648"), number(i32::MIN));
        assert_eq!(with("true"), Ok(ParamValue::Flag(true)));
        assert_eq!(with("cpu"), Ok(choice("cpu")));
        for value in [
            "\"Hello world\"",
            "\"\"",
            "\"CPU\"",
            "\"ctrl+shift+esc\"",
            "\"../up\"",
            "4.5",
            "2147483648",
            "[cpu]",
            "{ a: 1 }",
            "null",
        ] {
            assert_eq!(
                with(value),
                Err("`btn` gives its widget a `measure` that is not a whole number, `true`, `false` or an option".into()),
                "{value}"
            );
        }
    }

    #[test]
    fn the_schema_closes_widget() {
        let long = format!("a{}", "b".repeat(32));
        for body in [
            "widget: {}".to_string(),
            "widget: performance-meter".into(),
            "widget: { look: radar }".into(),
            "widget: { name: Performance }".into(),
            "widget: { name: performance_meter }".into(),
            "widget: { name: \"../up\" }".into(),
            format!("widget: {{ name: {long} }}"),
            "widget: { name: performance-meter, look: \"looks/radar.svg\" }".into(),
            "widget: { name: performance-meter, look: Radar }".into(),
            "widget: { name: performance-meter, params: [] }".into(),
            "widget: { name: performance-meter, params: { \"cpu-warn\": 1 } }".into(),
            "widget: { name: performance-meter, hide_value: 1 }".into(),
            // Nothing a template could make run.
            "widget: { name: performance-meter, brain: \"brain.wasm\" }".into(),
            "widget: { name: performance-meter, keys: \"m\" }".into(),
        ] {
            let error = widget_of(&body).unwrap_err();
            assert!(
                error.contains("does not satisfy the schema at `/pages/0/components/0/widget"),
                "{body}: {error}"
            );
        }
    }

    /// What a face says in a language.
    fn says(label: &str, sublabel: Option<&str>) -> FaceEntry {
        FaceEntry {
            label: Some(label.to_string()),
            sublabel: sublabel.map(str::to_string),
        }
    }

    #[test]
    fn loads_the_states_of_a_button() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_component(
                r##"keys: "m"
        label: "CPU {value}%"
        show:
          source: system.cpu
          states:
            - when: { above: 80 }
              label: "Hot {value}%"
              style: { color.button.background.rest: "#7a1f1f" }
              keys: "ctrl+shift+esc"
              languages: { es: { label: "Caliente {value}%" } }
            - when: { below: 10 }
              action: "v_eject"
            - when: { above: 50 }
              steps:
                - keys: "m"
                - wait_ms: 100
                - keys: "b"
            - when: { below: 100000 }"##,
            ))
            .map_err(|e| e.to_string())
            .unwrap();
        let button = &template.pages()[0].components()[0];
        let faces = &button.show.as_ref().unwrap().faces;
        assert_eq!(faces.len(), 4);
        assert_eq!(
            faces.iter().map(|face| face.condition).collect::<Vec<_>>(),
            vec![
                Condition::Above(80),
                Condition::Below(10),
                Condition::Above(50),
                Condition::Below(100_000),
            ]
        );
        let hot = &faces[0];
        assert_eq!(hot.label.as_deref(), Some("Hot {value}%"));
        assert_eq!(
            hot.style
                .get("color.button.background.rest")
                .map(ToString::to_string)
                .as_deref(),
            Some("#7a1f1f")
        );
        let keys_of_tap = |action: &Option<Action>| match action {
            Some(Action::Keys(keys)) => keys.clone(),
            other => panic!("expected keys, got {other:?}"),
        };
        assert_eq!(
            keys_of_tap(&hot.tap),
            map_keys(&Value::String("ctrl+shift+esc".into())).unwrap()
        );
        assert_eq!(
            hot.languages,
            BTreeMap::from([(
                LanguageTag::parse("es").unwrap(),
                says("Caliente {value}%", None)
            )])
        );
        assert!(matches!(faces[1].tap, Some(Action::Game(_))));
        assert!(matches!(faces[2].tap, Some(Action::Sequence(_))));
        // What a face does not say, it does not have.
        let bare = &faces[3];
        assert_eq!(
            (&bare.label, bare.icon, bare.image, &bare.tap),
            (&None, None, None, &None)
        );
        assert!(bare.style.is_empty() && bare.languages.is_empty());
        assert!(hot.icon.is_none() && hot.image.is_none());
    }

    #[test]
    fn loads_a_button_of_two_states() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_component(
                r#"keys: "f11"
        label: "Full screen"
        show:
          source: self.toggle
          states:
            - value: on
              label: "Exit full screen"
              keys: "esc"
            - value: off
              languages: { es: { label: "Apagado" } }"#,
            ))
            .map_err(|e| e.to_string())
            .unwrap();
        let show = template.pages()[0].components()[0].show.clone().unwrap();
        assert_eq!(show.source, Source::SelfToggle);
        assert_eq!(show.every_ms, None);
        assert_eq!(
            show.faces
                .iter()
                .map(|face| face.condition)
                .collect::<Vec<_>>(),
            vec![Condition::Value(true), Condition::Value(false)]
        );
        assert_eq!(show.faces[0].label.as_deref(), Some("Exit full screen"));
        assert_eq!(
            show.faces[0].tap,
            Some(Action::Keys(
                map_keys(&Value::String("esc".into())).unwrap()
            ))
        );
        assert_eq!(
            show.faces[1].languages,
            BTreeMap::from([(LanguageTag::parse("es").unwrap(), says("Apagado", None))])
        );
        // Without states, it loads too.
        let plain = src
            .load_str(&with_component(
                "keys: \"f11\"\n        show: { source: self.toggle }",
            ))
            .map_err(|e| e.to_string())
            .unwrap();
        assert_eq!(
            plain.pages()[0].components()[0]
                .show
                .as_ref()
                .unwrap()
                .source,
            Source::SelfToggle
        );
    }

    #[test]
    fn a_toggle_keeps_the_rules_of_a_button() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let refused = |body: &str| src.load_str(&with_component(body)).unwrap_err().to_string();
        for (body, message) in [
            (
                "show: { source: self.toggle }",
                "`btn` shows `self.toggle` and has no tap to switch it",
            ),
            (
                "keys: \"m\"\n        show: { source: self.toggle, every_ms: 1000 }",
                "`btn` gives `every_ms` to `self.toggle`, which changes on a tap",
            ),
            (
                "keys: \"m\"\n        show: { source: self.toggle, states: [{ when: { above: 80 } }] }",
                "`btn` has a state with `when` for `self.toggle`, which takes `value`",
            ),
            (
                "keys: \"m\"\n        show: { source: system.cpu, states: [{ value: on }] }",
                "`btn` has a state with `value` for `system.cpu`, which takes `when`",
            ),
            (
                "keys: \"m\"\n        show: { source: self.toggle, params: { unit: gb } }",
                "`btn` gives `unit` to `self.toggle`, which does not take it",
            ),
        ] {
            assert_eq!(refused(body), message, "{body}");
        }
    }

    #[test]
    fn a_state_keeps_the_rules_of_a_button() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let refused = |body: &str| src.load_str(&with_component(body)).unwrap_err().to_string();
        for (body, message) in [
            (
                "keys: \"m\"\n        show: { source: clock, states: [{ when: { above: 1 } }] }",
                "`btn` has `states` for `clock`, which shows text",
            ),
            (
                "show: { source: system.cpu, states: [{ when: { above: 80 }, keys: \"m\" }] }",
                "`btn` has a state with a tap and no tap of its own",
            ),
            (
                "keys: \"m\"\n        show: { source: system.cpu, states: [{ when: { above: 80 }, action: \"app.home\" }] }",
                "`btn` has a state whose tap is a panel action; a state only sends keys (state 1)",
            ),
            (
                "keys: \"m\"\n        show: { source: system.cpu, states: [{ when: { above: 80 }, steps: [{ keys: \"m\" }, { action: \"app.next_page\" }] }] }",
                "`btn` has a state whose tap is a panel action; a state only sends keys (state 1)",
            ),
            (
                "keys: \"m\"\n        show: { source: system.memory, states: [{ when: { above: 80 } }, { when: { below: 5 }, steps: [{ keys: \"q\", hold_ms: 3000 }, { keys: \"m\" }] }] }",
                "`btn` takes 3030 ms, more than the 3000 ms a press may take (state 2)",
            ),
        ] {
            assert_eq!(refused(body), message, "{body}");
        }
    }

    #[test]
    fn the_schema_closes_states() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let states = |faces: &str| {
            format!("keys: \"m\"\n        show: {{ source: system.cpu, states: [{faces}] }}")
        };
        let nine = ["{ when: { above: 1 } }"; 9].join(", ");
        for faces in [
            nine.as_str(),
            "",
            "{ when: {} }",
            "{ when: { above: 1, below: 2 } }",
            "{ when: { above: -1 } }",
            "{ when: { below: 100001 } }",
            "{ when: { equals: 1 } }",
            "{ label: \"x\" }",
            "{ when: { above: 1 }, hold: \"w\" }",
            "{ when: { above: 1 }, loop: { keys: \"w\", every_ms: 100 } }",
            "{ when: { above: 1 }, repeat: { keys: \"w\", every_ms: 100 } }",
            "{ when: { above: 1 }, value: on }",
            "{ value: maybe }",
            "{ value: true }",
            "{ value: \"\" }",
            "{ when: { above: 1 }, languages: { es: { keys: \"a\" } } }",
            "{ when: { above: 1 }, keys: \"a\", action: \"v_eject\" }",
            "{ when: { above: 1 }, long_press: { keys: \"a\" } }",
        ] {
            let err = src.load_str(&with_component(&states(faces))).unwrap_err();
            assert!(
                err.to_string().contains("does not satisfy the schema"),
                "{faces}: {}",
                err
            );
        }
        // `value` gets through the schema on any source: the domain says
        // which takes it.
        let err = src
            .load_str(&with_component(&states("{ value: on }")))
            .unwrap_err();
        assert!(
            !err.to_string().contains("does not satisfy the schema"),
            "{}",
            err.to_string()
        );
        // At the edges, it loads.
        let eight = ["{ when: { above: 1 } }"; 8].join(", ");
        for faces in [
            eight.as_str(),
            "{ when: { above: 0 } }",
            "{ when: { below: 100000 } }",
        ] {
            let loaded = src.load_str(&with_component(&states(faces)));
            assert!(loaded.is_ok(), "{faces}: {loaded:?}");
        }
    }

    #[test]
    fn rejects_empty_keys_list() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src.load_str(&with_component("keys: []")).unwrap_err();
        assert!(
            err.to_string().contains("does not satisfy the schema"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn rejects_empty_keys_text() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src.load_str(&with_component(r#"keys: """#)).unwrap_err();
        assert!(
            err.to_string().contains("does not satisfy the schema"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn rejects_seventeen_keys() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let sixteen = format!("keys: [{}]", vec!["\"m\""; 16].join(", "));
        assert!(src.load_str(&with_component(&sixteen)).is_ok());
        let seventeen = format!("keys: [{}]", vec!["\"m\""; 17].join(", "));
        // The schema refuses it first; the domain limit backs it up.
        let err = src.load_str(&with_component(&seventeen)).unwrap_err();
        assert!(
            err.to_string().contains("does not satisfy the schema"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn rejects_unknown_key_name_in_a_template() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src.load_str(&with_component(r#"keys: "f25""#)).unwrap_err();
        assert!(
            err.to_string().contains("unknown key name `f25` in `f25`"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn loads_the_arrows_in_keys_and_in_a_hold() {
        let src = FsTemplateSource::new(catalog()).unwrap();

        let list = src
            .load_str(&with_component(r#"keys: ["left", "shift+right"]"#))
            .unwrap();
        let keys = keys_of(&list);
        let chords: Vec<_> = keys
            .steps()
            .iter()
            .map(|c| (c.modifiers().to_vec(), c.key()))
            .collect();
        assert_eq!(
            chords,
            vec![
                (vec![], ScanCode::new(105)),
                (vec![ScanCode::new(42)], ScanCode::new(106)),
            ]
        );

        let held = src.load_str(&with_component(r#"hold: "up""#)).unwrap();
        assert_eq!(
            held.pages()[0].components()[0].action,
            Some(Action::Hold(
                KeyMacro::new(vec![plinth_domain::KeyChord::single(ScanCode::new(103))]).unwrap()
            ))
        );
    }

    #[test]
    fn loads_win_in_a_chord_and_a_numpad_key_in_a_hold() {
        let src = FsTemplateSource::new(catalog()).unwrap();

        let peek = src.load_str(&with_component(r#"keys: "win+d""#)).unwrap();
        let keys = keys_of(&peek);
        let chord = &keys.steps()[0];
        assert_eq!(chord.modifiers(), &[ScanCode::new(125)]);
        assert_eq!(chord.key(), ScanCode::new(32));

        let held = src.load_str(&with_component(r#"hold: "num8""#)).unwrap();
        assert_eq!(
            held.pages()[0].components()[0].action,
            Some(Action::Hold(
                KeyMacro::new(vec![plinth_domain::KeyChord::single(ScanCode::new(72))]).unwrap()
            ))
        );
    }

    #[test]
    fn rejects_repeated_modifier_in_a_template() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_component(r#"keys: "shift+shift+1""#))
            .unwrap_err();
        assert!(err.to_string().contains("twice"), "{}", err.to_string());
    }

    // --- Steps ---

    fn sequence_of(template: &Template) -> Sequence {
        match &template.pages()[0].components()[0].action {
            Some(Action::Sequence(sequence)) => sequence.clone(),
            other => panic!("expected Action::Sequence, got {other:?}"),
        }
    }

    /// A one-page template whose only button is `combo`, with `steps`
    /// written as the YAML block `steps`.
    fn with_steps(steps: &str) -> String {
        format!(
            r#"
schema_version: "1"
metadata: {{ game: WoW, version: "1", author: dev }}
pages:
  - id: main
    components:
      - id: combo
        position: {{ row: 0, col: 0 }}
        steps:
{steps}
sidebar: {{ default_side: right, components: [] }}
"#
        )
    }

    #[test]
    fn maps_steps_of_keys_and_waits() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_steps(
                r#"          - keys: "shift+m"
            hold_ms: 800
          - wait_ms: 200
          - keys: ["c", "b"]"#,
            ))
            .unwrap();
        let chord = |text: &str| parse_chord(text).unwrap();
        let expected = Sequence::new(vec![
            Step::Keys {
                keys: KeyMacro::new(vec![chord("shift+m")]).unwrap(),
                hold: std::time::Duration::from_millis(800),
            },
            Step::Wait(std::time::Duration::from_millis(200)),
            Step::Keys {
                keys: KeyMacro::new(vec![chord("c"), chord("b")]).unwrap(),
                hold: std::time::Duration::ZERO,
            },
        ])
        .unwrap();
        assert_eq!(sequence_of(&template), expected);
    }

    #[test]
    fn maps_steps_of_game_and_panel_actions() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_steps(
                r#"          - keys: "m"
          - action: "v_eject"
          - action: "app.switch_sidebar""#,
            ))
            .unwrap();
        let expected = Sequence::new(vec![
            Step::Keys {
                keys: KeyMacro::new(vec![parse_chord("m").unwrap()]).unwrap(),
                hold: std::time::Duration::ZERO,
            },
            Step::Game(GameAction(ActionId::new("v_eject"))),
            Step::App(AppAction::SwitchSidebarSide),
        ])
        .unwrap();
        assert_eq!(sequence_of(&template), expected);
    }

    #[test]
    fn a_step_action_error_names_its_button() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_steps(
                r#"          - keys: "m"
          - action: "v_nope""#,
            ))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            format!(
                "`combo` step 2: {}",
                catalog().resolve("v_nope").unwrap_err()
            )
        );
        let err = src
            .load_str(&with_steps(
                r#"          - keys: "m"
          - action: "app.quit""#,
            ))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "`combo` cannot have `app.quit` in its steps"
        );
    }

    #[test]
    fn rejects_steps_with_keys_or_action() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for other in ["keys: \"m\"", "action: \"v_eject\""] {
            let body = format!("{other}\n        steps:\n          - keys: \"b\"");
            let err = src.load_str(&with_component(&body)).unwrap_err();
            assert!(
                err.to_string().starts_with(
                    "the template does not satisfy the schema at `/pages/0/components/0`"
                ),
                "{other}: {}",
                err
            );
        }
    }

    #[test]
    fn a_step_error_names_its_button() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_steps(
                r#"          - keys: "m"
          - keys: "nokey""#,
            ))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("`combo` step 2: {}", parse_chord("nokey").unwrap_err())
        );
        assert_eq!(
            err.to_string(),
            "`combo` step 2: unknown key name `nokey` in `nokey`"
        );
        // A rule of the sequence names the button too.
        let err = src
            .load_str(&with_steps(
                r#"          - keys: "m"
          - wait_ms: 100"#,
            ))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "`combo` ends its steps with a wait, which does nothing"
        );
    }

    #[test]
    fn a_step_without_a_kind_is_refused() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let yaml = with_steps("          - {}");
        let package = TemplatePackage::single_file(yaml);
        let doc = strict_yaml::from_str(&package.yaml).unwrap();
        let err = src.map_unchecked(&doc, &package.assets).unwrap_err();
        assert_eq!(
            err.to_string(),
            "`combo` has a step without `keys`, `wait_ms` or `action`"
        );
    }

    // --- Long press ---

    #[test]
    fn maps_a_long_press() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let long_press = |body: &str| {
            let template = src
                .load_str(&with_component(&format!("keys: \"m\"\n        {body}")))
                .unwrap();
            template.pages()[0].components()[0].long_press.clone()
        };
        let chord = |text: &str| parse_chord(text).unwrap();

        assert_eq!(
            long_press(r#"long_press: { keys: ["c", "b"] }"#),
            Some(Action::Keys(
                KeyMacro::new(vec![chord("c"), chord("b")]).unwrap()
            ))
        );
        assert_eq!(
            long_press(r#"long_press: { action: "v_eject" }"#),
            Some(Action::Game(GameAction(ActionId::new("v_eject"))))
        );
        assert_eq!(
            long_press(
                "long_press:\n          steps:\n            - keys: \"m\"\n            - wait_ms: 100\n            - action: \"app.next_page\""
            ),
            Some(Action::Sequence(
                Sequence::new(vec![
                    Step::Keys {
                        keys: KeyMacro::new(vec![chord("m")]).unwrap(),
                        hold: std::time::Duration::ZERO,
                    },
                    Step::Wait(std::time::Duration::from_millis(100)),
                    Step::App(AppAction::Navigate(plinth_domain::NavIntent::NextPage)),
                ])
                .unwrap()
            ))
        );
        // Without one, none; and the tap stays the tap.
        assert_eq!(long_press(""), None);
        let template = src
            .load_str(&with_component(
                "keys: \"m\"\n        long_press: { action: \"v_eject\" }",
            ))
            .unwrap();
        assert_eq!(
            keys_of(&template)
                .steps()
                .iter()
                .map(|c| c.key())
                .collect::<Vec<_>>(),
            vec![chord("m").key()]
        );
        // An error in the steps of a long press names the button.
        let err = src
            .load_str(&with_component(
                "keys: \"m\"\n        long_press:\n          steps:\n            - keys: \"m\"\n            - wait_ms: 100",
            ))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "`btn` ends its steps with a wait, which does nothing"
        );
    }

    #[test]
    fn maps_a_hold() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let chord = |text: &str| parse_chord(text).unwrap();
        let held = |text: &str| Action::Hold(KeyMacro::new(vec![chord(text)]).unwrap());
        let button = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].clone())
                .map_err(|e| e.to_string())
        };

        // On the tap: a key, or a chord.
        assert_eq!(button(r#"hold: "w""#).unwrap().action, Some(held("w")));
        assert_eq!(
            button(r#"hold: "shift+w""#).unwrap().action,
            Some(held("shift+w"))
        );
        // On a long press and a double tap, with keys on the tap.
        let both = button("keys: \"m\"\n        long_press: { hold: \"w\" }").unwrap();
        assert_eq!(both.long_press, Some(held("w")));
        let both = button("keys: \"m\"\n        double_tap: { hold: \"ctrl+a\" }").unwrap();
        assert_eq!(both.double_tap, Some(held("ctrl+a")));

        // A list reaches the builder, which refuses it with its message.
        assert_eq!(
            button(r#"hold: ["w", "a"]"#).unwrap_err(),
            "`btn` holds a list of keys; `hold` takes a single key or chord"
        );
        // A hold is one kind of action: not with keys, steps or action.
        for body in [
            r#"hold: "w"
        keys: "m""#,
            r#"hold: "w"
        action: "v_eject""#,
            r#"long_press: { hold: "w", keys: "m" }
        keys: "m""#,
        ] {
            let error = button(body).unwrap_err();
            assert!(
                error.starts_with("the template does not satisfy the schema"),
                "{body}: {error}"
            );
        }
    }

    #[test]
    fn maps_a_loop() {
        use plinth_domain::action::LoopAction;
        let src = FsTemplateSource::new(catalog()).unwrap();
        let button = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].clone())
                .map_err(|e| e.to_string())
        };
        let tap = |text: &str| Step::Keys {
            keys: map_keys(&Value::String(text.into())).unwrap(),
            hold: Duration::ZERO,
        };
        let looped = |steps: Vec<Step>, ms: u64| {
            Action::Loop(LoopAction {
                body: Sequence::new(steps).unwrap(),
                every: Duration::from_millis(ms),
            })
        };

        // Keys, one step or a list, as one step of the body.
        assert_eq!(
            button(r#"loop: { keys: "1", every_ms: 1000 }"#)
                .unwrap()
                .action,
            Some(looped(vec![tap("1")], 1000))
        );
        let list = map_keys(&serde_json::json!(["shift+1", "2"])).unwrap();
        assert_eq!(
            button(r#"loop: { keys: ["shift+1", "2"], every_ms: 10 }"#)
                .unwrap()
                .action,
            Some(looped(
                vec![Step::Keys {
                    keys: list,
                    hold: Duration::ZERO
                }],
                10
            ))
        );
        // Steps, as a button's steps, on a long press and a double tap.
        let steps = "keys: \"m\"\n        double_tap:\n          loop:\n            every_ms: 2000\n            steps:\n              - keys: \"1\"\n              - wait_ms: 100\n              - action: \"v_eject\"";
        assert_eq!(
            button(steps).unwrap().double_tap,
            Some(looped(
                vec![
                    tap("1"),
                    Step::Wait(Duration::from_millis(100)),
                    Step::Game(plinth_domain::GameAction(ActionId::new("v_eject"))),
                ],
                2000
            ))
        );
        let long =
            button("keys: \"m\"\n        long_press: { loop: { keys: \"2\", every_ms: 500 } }")
                .unwrap();
        assert_eq!(long.long_press, Some(looped(vec![tap("2")], 500)));

        // The domain's rules, with their messages.
        assert_eq!(
            button(r#"loop: { keys: "1", every_ms: 5 }"#).unwrap_err(),
            "`btn` repeats every 5 ms; the least is 10 ms"
        );
        assert_eq!(
            button(
                r#"loop: { steps: [{ keys: "1" }, { action: "app.next_page" }], every_ms: 100 }"#
            )
            .unwrap_err(),
            "`btn` cannot have `app.next_page` in its loop"
        );
        // The schema's: one of keys or steps, and every_ms, nothing else, and a loop
        // is one kind of action.
        for body in [
            r#"loop: { keys: "1" }"#,
            r#"loop: { every_ms: 100 }"#,
            r#"loop: { keys: "1", steps: [{ keys: "2" }], every_ms: 100 }"#,
            r#"loop: { action: "v_eject", every_ms: 100 }"#,
            r#"loop: { keys: "1", every_ms: -1 }"#,
            r#"loop: { keys: "1", every_ms: 100, hold_ms: 10 }"#,
            r#"loop: { keys: "1", every_ms: 100 }
        keys: "m""#,
            r#"long_press: { loop: { keys: "1", every_ms: 100 }, keys: "m" }
        keys: "m""#,
        ] {
            let error = button(body).unwrap_err();
            assert!(
                error.starts_with("the template does not satisfy the schema"),
                "{body}: {error}"
            );
        }
    }

    #[test]
    fn maps_a_repeat() {
        use plinth_domain::action::RepeatAction;
        let src = FsTemplateSource::new(catalog()).unwrap();
        let button = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].clone())
                .map_err(|e| e.to_string())
        };
        let repeated = |keys: Value, ms: u64| {
            Action::Repeat(RepeatAction {
                keys: map_keys(&keys).unwrap(),
                every: Duration::from_millis(ms),
            })
        };

        // Keys, one step or a list, as a button's keys.
        assert_eq!(
            button(r#"repeat: { keys: "1", every_ms: 100 }"#)
                .unwrap()
                .action,
            Some(repeated(serde_json::json!("1"), 100))
        );
        assert_eq!(
            button(r#"repeat: { keys: ["shift+1", "2"], every_ms: 10 }"#)
                .unwrap()
                .action,
            Some(repeated(serde_json::json!(["shift+1", "2"]), 10))
        );

        // The domain's rules, with their messages.
        assert_eq!(
            button(r#"repeat: { keys: "1", every_ms: 5 }"#).unwrap_err(),
            "`btn` repeats every 5 ms; the least is 10 ms"
        );
        for gesture in ["long_press", "double_tap"] {
            assert_eq!(
                button(&format!(
                    "repeat: {{ keys: \"1\", every_ms: 100 }}\n        {gesture}: {{ keys: \"2\" }}"
                ))
                .unwrap_err(),
                "`btn` repeats while held, so it cannot have a long_press or a double_tap",
                "{gesture}"
            );
        }
        // The schema's: keys and every_ms, nothing else; a repeat is one kind of action,
        // and only a tap.
        for body in [
            r#"repeat: { keys: "1" }"#,
            r#"repeat: { every_ms: 100 }"#,
            r#"repeat: { steps: [{ keys: "2" }], every_ms: 100 }"#,
            r#"repeat: { action: "v_eject", every_ms: 100 }"#,
            r#"repeat: { keys: "1", every_ms: -1 }"#,
            r#"repeat: { keys: "1", every_ms: 100, hold_ms: 10 }"#,
            r#"repeat: { keys: "1", every_ms: 100 }
        keys: "m""#,
            r#"long_press: { repeat: { keys: "1", every_ms: 100 } }
        keys: "m""#,
            r#"double_tap: { repeat: { keys: "1", every_ms: 100 } }
        keys: "m""#,
        ] {
            let error = button(body).unwrap_err();
            assert!(
                error.starts_with("the template does not satisfy the schema"),
                "{body}: {error}"
            );
        }
    }

    #[test]
    fn rejects_a_long_press_with_two_kinds() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for body in [
            r#"long_press: { keys: "m", action: "v_eject" }"#,
            r#"long_press: { keys: "m", steps: [{ keys: "b" }] }"#,
            "long_press: {}",
            r#"long_press: { keys: "m", label: "x" }"#,
        ] {
            let err = src
                .load_str(&with_component(&format!("keys: \"m\"\n        {body}")))
                .unwrap_err();
            assert!(
                err.to_string().starts_with(
                    "the template does not satisfy the schema at `/pages/0/components/0/long_press`"
                ),
                "{body}: {}",
                err
            );
        }
    }

    // --- Double tap ---

    #[test]
    fn maps_a_double_tap() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let gestures = |body: &str| {
            let template = src
                .load_str(&with_component(&format!("keys: \"m\"\n        {body}")))
                .unwrap();
            let button = &template.pages()[0].components()[0];
            (button.long_press.clone(), button.double_tap.clone())
        };
        let chord = |text: &str| parse_chord(text).unwrap();
        let keys = |text: &str| Action::Keys(KeyMacro::new(vec![chord(text)]).unwrap());

        assert_eq!(
            gestures(r#"double_tap: { keys: ["c", "b"] }"#),
            (
                None,
                Some(Action::Keys(
                    KeyMacro::new(vec![chord("c"), chord("b")]).unwrap()
                ))
            )
        );
        assert_eq!(
            gestures(r#"double_tap: { action: "v_eject" }"#).1,
            Some(Action::Game(GameAction(ActionId::new("v_eject"))))
        );
        assert_eq!(
            gestures("double_tap:\n          steps:\n            - keys: \"m\"\n            - wait_ms: 100\n            - action: \"app.next_page\"").1,
            Some(Action::Sequence(
                Sequence::new(vec![
                    Step::Keys {
                        keys: KeyMacro::new(vec![chord("m")]).unwrap(),
                        hold: std::time::Duration::ZERO,
                    },
                    Step::Wait(std::time::Duration::from_millis(100)),
                    Step::App(AppAction::Navigate(plinth_domain::NavIntent::NextPage)),
                ])
                .unwrap()
            ))
        );
        // Both gestures on one button, each with its own.
        assert_eq!(
            gestures("long_press: { keys: \"b\" }\n        double_tap: { keys: \"c\" }"),
            (Some(keys("b")), Some(keys("c")))
        );
        // Without one, none.
        assert_eq!(gestures(""), (None, None));
        // An error in the steps of a double tap names the button.
        let err = src
            .load_str(&with_component(
                "keys: \"m\"\n        double_tap:\n          steps:\n            - keys: \"m\"\n            - wait_ms: 100",
            ))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "`btn` ends its steps with a wait, which does nothing"
        );
    }

    #[test]
    fn rejects_a_double_tap_with_two_kinds() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for body in [
            r#"double_tap: { keys: "m", action: "v_eject" }"#,
            "double_tap: {}",
            r#"double_tap: { keys: "m", label: "x" }"#,
        ] {
            let err = src
                .load_str(&with_component(&format!("keys: \"m\"\n        {body}")))
                .unwrap_err();
            assert!(
                err.to_string().starts_with(
                    "the template does not satisfy the schema at `/pages/0/components/0/double_tap`"
                ),
                "{body}: {}",
                err
            );
        }
    }

    // --- Keys written twice ---

    #[test]
    fn rejects_a_duplicate_theme_key() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_theme(&[
                r##"color.button.background.rest: "#1e1e2e""##,
                r##"color.button.background.rest: "#262a3b""##,
            ]))
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("theme: duplicate key `color.button.background.rest`"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn rejects_a_duplicate_component_key() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_component("id: again\n        action: \"v_eject\""))
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("pages[0].components[0]: duplicate key `id`"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn rejects_a_duplicate_root_key() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let twice = format!("{VALID}sidebar: {{ default_side: left, components: [] }}\n");
        let err = src.load_str(&twice).unwrap_err();
        assert!(
            err.to_string().starts_with("invalid YAML: "),
            "{}",
            err.to_string()
        );
        assert!(
            err.to_string().contains("duplicate key `sidebar`"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn yaml_infinity_becomes_null() {
        let infinite = VALID.replacen("{ row: 0, col: 0 }", "{ row: .inf, col: 0 }", 1);
        let doc = strict_yaml::from_str(&infinite).unwrap();
        assert_eq!(
            doc["pages"][0]["components"][0]["position"]["row"],
            Value::Null
        );

        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src.load_str(&infinite).unwrap_err();
        assert!(
            err.to_string()
                .contains("does not satisfy the schema at `/pages/0/components/0/position/row`"),
            "{}",
            err.to_string()
        );
    }

    // --- The template's theme ---

    const BUTTON_BACKGROUND: &str = "color.button.background.rest";
    const BUTTON_TEXT: &str = "color.button.text.rest";
    const BUTTON_ICON: &str = "color.button.icon.rest";

    /// `VALID` with a `theme` block of `entries` (one `key: value` per line).
    fn with_theme(entries: &[&str]) -> String {
        let block: String = entries.iter().map(|e| format!("  {e}\n")).collect();
        format!("{VALID}theme:\n{block}")
    }

    fn colour(r: u8, g: u8, b: u8) -> TokenValue {
        TokenValue::Color(plinth_domain::Srgb8 { r, g, b }.into())
    }

    #[test]
    fn theme_override_reaches_the_template() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_theme(&[
                r##"color.button.background.rest: "#1e1e2e""##,
            ]))
            .unwrap();
        assert_eq!(
            template.theme().get(BUTTON_BACKGROUND),
            Some(&colour(30, 30, 46))
        );
    }

    #[test]
    fn a_theme_halo_loads() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let halo = src
            .load_str(&with_theme(&[r##"color.button.halo.rest: "#39e3ff80""##]))
            .map_err(|e| e.to_string())
            .map(|template| {
                template
                    .theme()
                    .get("color.button.halo.rest")
                    .map(ToString::to_string)
            });
        assert_eq!(halo, Ok(Some("#39e3ff80".to_string())));
    }

    /// The theme `default` of the embedded catalog with `overrides`.
    fn default_theme_with(overrides: Vec<(&str, TokenValue)>) -> Theme {
        embedded_catalog()
            .unwrap()
            .resolve_with(
                &ThemeName::default_name(),
                overrides
                    .into_iter()
                    .map(|(name, value)| (name.to_string(), value))
                    .collect(),
            )
            .unwrap()
    }

    /// What `yaml` loads as: its theme and the base it wrote.
    fn theme_of(yaml: &str) -> Result<(Theme, Option<String>), String> {
        FsTemplateSource::new(catalog())
            .unwrap()
            .load_str(yaml)
            .map(|t| (t.theme().clone(), t.theme_base().map(ToString::to_string)))
            .map_err(|e| e.to_string())
    }

    #[test]
    fn a_template_without_theme_is_default() {
        assert_eq!(theme_of(VALID), Ok((default_theme_with(vec![]), None)));
    }

    #[test]
    fn a_theme_name_resolves_the_catalog_theme() {
        assert_eq!(
            theme_of(&format!("{VALID}theme: default\n")),
            Ok((default_theme_with(vec![]), Some("default".into())))
        );
    }

    #[test]
    fn a_theme_map_with_base_layers_tokens_over_it() {
        let yaml = with_theme(&[
            "base: default",
            r##"color.button.background.rest: "#1e1e2e""##,
        ]);
        assert_eq!(
            theme_of(&yaml),
            Ok((
                default_theme_with(vec![(BUTTON_BACKGROUND, colour(30, 30, 46))]),
                Some("default".into())
            ))
        );
    }

    #[test]
    fn the_template_keeps_the_base_it_wrote() {
        let base = |yaml: &str| theme_of(yaml).map(|(_, base)| base);
        assert_eq!(base(VALID), Ok(None));
        assert_eq!(
            base(&format!("{VALID}theme: default\n")),
            Ok(Some("default".into()))
        );
        assert_eq!(
            base(&with_theme(&[
                r##"color.button.background.rest: "#1e1e2e""##
            ])),
            Ok(None)
        );
        assert_eq!(
            base(&with_theme(&[
                "base: default",
                r#"size.button.min: "72px""#
            ])),
            Ok(Some("default".into()))
        );
    }

    #[test]
    fn the_schema_lists_the_themes_and_the_tones() {
        let err = theme_of(&format!("{VALID}theme: paper\n")).unwrap_err();
        assert!(
            err.starts_with("the template does not satisfy the schema at `/theme`: ")
                && err.contains(r#""default""#),
            "{err}"
        );
        let err = theme_of(&with_theme(&["base: paper"])).unwrap_err();
        assert!(
            err.starts_with("the template does not satisfy the schema at `/theme/base`: ")
                && err.contains(r#""default""#),
            "{err}"
        );
        let err = theme_of(&with_component("keys: \"m\"\n        tone: red")).unwrap_err();
        assert!(
            err.starts_with(
                "the template does not satisfy the schema at `/pages/0/components/0/tone`: "
            ) && err.contains(r#""accent", "danger""#),
            "{err}"
        );
    }

    #[test]
    fn an_unknown_theme_names_every_theme_of_the_catalog() {
        // Taken from the catalog, so a theme added there has to be in the message.
        let catalog = embedded_catalog().unwrap();
        let names: Vec<String> = catalog
            .theme_names()
            .iter()
            .map(|name| format!("\"{}\"", name.as_str()))
            .collect();
        let (last, others) = names.split_last().unwrap();
        let known = format!("{} or {last}", others.join(", "));
        for (at, yaml) in [
            ("/theme", format!("{VALID}theme: paper\n")),
            ("/theme/base", with_theme(&["base: paper"])),
        ] {
            assert_eq!(
                theme_of(&yaml),
                Err(format!(
                    "the template does not satisfy the schema at `{at}`: \"paper\" is not one of {known}"
                ))
            );
        }
    }

    #[test]
    fn only_an_unknown_theme_changes_the_words_of_the_schema() {
        // The same keyword elsewhere, and another failure of `theme`.
        let tone = theme_of(&with_component("keys: \"m\"\n        tone: red")).unwrap_err();
        assert!(tone.ends_with(" other candidates"), "{tone}");
        assert_eq!(
            theme_of(&format!("{VALID}theme: 3\n")),
            Err("the template does not satisfy the schema at `/theme`: 3 is not of types \"object\", \"string\"".into())
        );
    }

    #[test]
    fn a_template_cannot_write_a_tone_token() {
        assert_eq!(
            theme_of(&with_theme(&[r##"color.tone.danger.text: "#ffffff""##])),
            Err("invalid theme: theme token `color.tone.danger.text` can only be changed by a theme, not by a template".into())
        );
    }

    #[test]
    fn a_button_and_a_face_map_their_tone() {
        use plinth_domain::theme::Tone;
        let yaml = with_component(concat!(
            "keys: \"m\"\n",
            "        tone: danger\n",
            "        show: { source: system.cpu, states: [{ when: { above: 80 }, tone: success }, { when: { below: 10 }, label: \"Idle\" }] }",
        ));
        let template = FsTemplateSource::new(catalog())
            .unwrap()
            .load_str(&yaml)
            .unwrap();
        let button = &template.pages()[0].components()[0];
        assert_eq!(button.tone, Some(Tone::Danger));
        let faces = &button.show.as_ref().unwrap().faces;
        assert_eq!(
            faces.iter().map(|face| face.tone).collect::<Vec<_>>(),
            vec![Some(Tone::Success), None]
        );
    }

    #[test]
    fn template_without_theme_gets_the_defaults() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_str(VALID).unwrap();
        assert_eq!(
            template.theme().get(BUTTON_BACKGROUND),
            Some(&colour(38, 42, 59))
        );
        assert_eq!(template.theme(), &embedded_catalog().unwrap().defaults());
    }

    #[test]
    fn rejects_unknown_theme_token() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_theme(&[r##"color.button.nope: "#1e1e2e""##]))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid theme: unknown theme token `color.button.nope`"
        );
    }

    #[test]
    fn rejects_css_injection_in_a_colour() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_theme(&[r#"color.button.background.rest: "url(x)""#]))
            .unwrap_err();
        assert!(
            err.to_string()
                .contains("does not satisfy the schema at `/theme/color.button.background.rest`"),
            "{}",
            err.to_string()
        );
    }

    #[test]
    fn unquoted_hex_gets_a_quoting_hint() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_theme(&["color.button.background.rest: #1e1e2e"]))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            r##"invalid theme: `color.button.background.rest` has no value; a colour must be quoted, like "#1e1e2e", because an unquoted # starts a YAML comment"##
        );
    }

    #[test]
    fn rejects_a_three_digit_hex() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&with_theme(&[r##"color.button.background.rest: "#fff""##]))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            r##"invalid theme: theme token `color.button.background.rest` expects a colour like "#1e1e2e", or "#1e1e2e80" with transparency"##
        );
    }

    // --- Every kind a template can override ---

    #[test]
    fn template_override_of_each_kind_loads() {
        use plinth_domain::Hundredths;

        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_theme(&[
                r##"color.button.text.rest: "#FFFFFF""##,
                r#"size.button.min: "72px""#,
                r#"motion.page-transition.duration: "150ms""#,
                "font.label.weight: 700",
                "font.label.line-height: 1.35",
            ]))
            .unwrap();
        let theme = template.theme();
        assert_eq!(
            theme.get("color.button.text.rest"),
            Some(&colour(255, 255, 255))
        );
        assert_eq!(theme.get("size.button.min"), Some(&TokenValue::Px(72)));
        assert_eq!(
            theme.get("motion.page-transition.duration"),
            Some(&TokenValue::Ms(150))
        );
        assert_eq!(
            theme.get("font.label.weight"),
            Some(&TokenValue::FontWeight(700))
        );
        assert_eq!(
            theme.get("font.label.line-height"),
            Some(&TokenValue::Number(Hundredths(135)))
        );

        let alias = src
            .load_str(&with_theme(&[r#"font.label.weight: "semi-bold""#]))
            .unwrap();
        assert_eq!(
            alias.theme().get("font.label.weight"),
            Some(&TokenValue::FontWeight(600))
        );
    }

    fn theme_rejection(entries: &[&str]) -> String {
        let src = FsTemplateSource::new(catalog()).unwrap();
        src.load_str(&with_theme(entries)).unwrap_err().to_string()
    }

    #[test]
    fn rejects_out_of_range_dimension() {
        assert_eq!(
            theme_rejection(&[r#"size.button.min: "40px""#]),
            "invalid theme: theme token `size.button.min`: 40px is outside the allowed range 44px to 96px"
        );
        assert_eq!(
            theme_rejection(&[r#"size.sidebar.width: "241px""#]),
            "invalid theme: theme token `size.sidebar.width`: 241px is outside the allowed range 96px to 240px"
        );
    }

    #[test]
    fn rejects_rem() {
        assert_eq!(
            theme_rejection(&[r#"size.button.min: "4rem""#]),
            r#"invalid theme: theme token `size.button.min` expects a dimension in whole pixels, like "64px""#
        );
    }

    #[test]
    fn rejects_fixed_tokens() {
        assert_eq!(
            theme_rejection(&[r##"color.quit.background: "#000000""##]),
            "invalid theme: theme token `color.quit.background` is fixed and cannot be changed by a template"
        );
        assert_eq!(
            theme_rejection(&[r##"color.quit.text: "#b23a48""##]),
            "invalid theme: theme token `color.quit.text` is fixed and cannot be changed by a template"
        );
        // Fixed comes before kind: no value a template can write is a font
        // list, and the author still learns the token is fixed.
        assert_eq!(
            theme_rejection(&[r#"font.label.family: "Arial""#]),
            "invalid theme: theme token `font.label.family` is fixed and cannot be changed by a template"
        );
    }

    #[test]
    fn rejects_kind_mismatch() {
        assert_eq!(
            theme_rejection(&["size.button.min: 64"]),
            r#"invalid theme: theme token `size.button.min` expects a dimension in whole pixels, like "64px""#
        );
        assert_eq!(
            theme_rejection(&[r#"motion.page-transition.duration: "0.2s""#]),
            r#"invalid theme: theme token `motion.page-transition.duration` expects a duration in whole milliseconds, like "200ms""#
        );
        assert_eq!(
            theme_rejection(&[r#"font.label.weight: "Bold""#]),
            r#"invalid theme: theme token `font.label.weight` expects a font weight from 1 to 1000 or a name like "bold""#
        );
        assert_eq!(
            theme_rejection(&[r#"font.label.line-height: "1.2""#]),
            "invalid theme: theme token `font.label.line-height` expects a number with at most two decimals, like 1.2"
        );
        assert_eq!(
            theme_rejection(&[r#"color.button.text.rest: "72px""#]),
            r##"invalid theme: theme token `color.button.text.rest` expects a colour like "#1e1e2e", or "#1e1e2e80" with transparency"##
        );
    }

    #[test]
    fn rejects_spaces_semicolons_and_braces() {
        for value in [
            r#""64px 1px""#,
            r#""64px;color:red""#,
            r#""{64px}""#,
            r#""64px}""#,
        ] {
            let err = theme_rejection(&[&format!("size.button.min: {value}")]);
            assert!(
                err.contains("does not satisfy the schema at `/theme/size.button.min`"),
                "{value}: {err}"
            );
        }
    }

    #[test]
    fn rejects_more_than_42_entries() {
        // `base` and 41 tokens at most, every token a template may write.
        let mut entries: Vec<String> = vec!["base: default".into()];
        entries.extend((0..42).map(|i| format!("size.x{i}.min: \"64px\"")));
        let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
        let err = theme_rejection(&refs);
        assert!(
            err.contains("does not satisfy the schema at `/theme`"),
            "{err}"
        );
        assert!(err.contains("has more than 42 properties"), "{err}");
    }

    #[test]
    fn rejects_a_huge_number() {
        assert_eq!(
            theme_rejection(&["font.label.line-height: 1000000"]),
            "invalid theme: theme token `font.label.line-height` expects a number with at most two decimals, like 1.2"
        );
    }

    // --- Images from a template folder ---

    use crate::image_check::test_images::png;

    /// A template folder of its own under the temp dir with `files` (path
    /// below it, bytes), unique to the test.
    fn image_folder(test: &str, files: &[(&str, Vec<u8>)]) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("plinth-template-fs-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        for (path, bytes) in files {
            let file = folder.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        folder
    }

    /// The path of an image read from the template's folder.
    fn file_path(asset: &ImageAsset) -> &str {
        match &asset.origin {
            ImageOrigin::File(path) => path.as_str(),
            ImageOrigin::Library(icon) => panic!("`{icon}` is not a file"),
        }
    }

    fn folder_package(folder: &Path, yaml: String) -> TemplatePackage {
        TemplatePackage {
            yaml,
            assets: TemplateAssets::Folder(folder.to_path_buf()),
        }
    }

    #[test]
    fn loads_a_folder_template_with_a_button_image() {
        let bytes = png(3, 2);
        let folder = image_folder("button-image", &[("img/fire.png", bytes.clone())]);
        let src = FsTemplateSource::new(catalog()).unwrap();
        let yaml = with_component("keys: \"m\"\n        image: \"img/fire.png\"");

        let template = src.load_package(&folder_package(&folder, yaml)).unwrap();

        let component = &template.pages()[0].components()[0];
        assert_eq!(component.visual.image, Some(ImageRef(0)));
        let [image] = template.images() else {
            panic!("one image, got {:?}", template.images().len());
        };
        assert_eq!(file_path(image), "img/fire.png");
        assert_eq!(image.kind, plinth_domain::ImageKind::Png);
        assert_eq!((image.width, image.height), (3, 2));
        assert_eq!(&image.bytes[..], &bytes[..]);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_png_named_webp_is_a_format_mismatch() {
        let folder = image_folder("mismatch", &[("x.webp", png(3, 2))]);
        let src = FsTemplateSource::new(catalog()).unwrap();
        let yaml = with_component("keys: \"m\"\n        image: \"x.webp\"");

        let err = src
            .load_package(&folder_package(&folder, yaml))
            .unwrap_err();

        assert_eq!(err.to_string(), "`x.webp` is not a webp file");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_gif_named_png_is_a_format_mismatch() {
        use crate::image_check::test_images::gif;
        let folder = image_folder("gif-as-png", &[("x.png", gif(1, 1, 1))]);
        let src = FsTemplateSource::new(catalog()).unwrap();
        let yaml = with_component("keys: \"m\"\n        image: \"x.png\"");

        let err = src
            .load_package(&folder_package(&folder, yaml))
            .unwrap_err();

        assert_eq!(err.to_string(), "`x.png` is not a png file");
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A template whose page has one button per path in `images`, ten to a
    /// row: `b0` shows `images[0]`, and so on.
    fn with_images(images: &[String]) -> String {
        let components: String = images
            .iter()
            .enumerate()
            .map(|(i, path)| {
                format!(
                    "      - {{ id: b{i}, position: {{ row: {}, col: {} }}, keys: \"m\", image: \"{path}\" }}\n",
                    i / 10,
                    i % 10
                )
            })
            .collect();
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{components}sidebar: {{ default_side: right, components: [] }}\n"
        )
    }

    const TOO_MANY_IMAGES: &str = "the template's images exceed 64 files or 16 MiB";

    #[test]
    fn a_template_with_65_images_is_rejected() {
        let files: Vec<(String, Vec<u8>)> =
            (0..65).map(|i| (format!("p{i}.png"), png(1, 1))).collect();
        let refs: Vec<(&str, Vec<u8>)> =
            files.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
        let folder = image_folder("65-images", &refs);
        let src = FsTemplateSource::new(catalog()).unwrap();
        let paths: Vec<String> = files.into_iter().map(|(p, _)| p).collect();

        let sixty_four = src.load_package(&folder_package(&folder, with_images(&paths[..64])));
        assert_eq!(
            sixty_four
                .map(|t| t.images().len())
                .map_err(|e| e.to_string()),
            Ok(64)
        );

        let sixty_five = src.load_package(&folder_package(&folder, with_images(&paths)));
        assert_eq!(
            sixty_five.err().map(|e| e.to_string()).as_deref(),
            Some(TOO_MANY_IMAGES)
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    /// A valid 1 × 1 PNG of exactly `len` bytes, padded with a `tEXt` chunk.
    fn png_of_len(len: usize) -> Vec<u8> {
        use crate::image_check::test_images::{chunk, idat, ihdr, png_from};
        let bare = png(1, 1).len();
        let mut text = b"Comment\0".to_vec();
        text.resize(len - bare - 12, b'x');
        png_from(&[
            ihdr(1, 1),
            idat(1, 1),
            chunk(b"tEXt", &text),
            chunk(b"IEND", &[]),
        ])
    }

    #[test]
    fn a_template_over_16_mib_is_rejected() {
        // The largest a button image may be: 16 of them are 16 MiB exactly.
        let one_mib = png_of_len(1024 * 1024);
        assert_eq!(one_mib.len(), 1024 * 1024);
        let files: Vec<(String, Vec<u8>)> = (0..17)
            .map(|i| (format!("big{i}.png"), one_mib.clone()))
            .collect();
        let refs: Vec<(&str, Vec<u8>)> =
            files.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
        let folder = image_folder("16-mib", &refs);
        let src = FsTemplateSource::new(catalog()).unwrap();
        let paths: Vec<String> = files.into_iter().map(|(p, _)| p).collect();

        let sixteen = src.load_package(&folder_package(&folder, with_images(&paths[..16])));
        assert_eq!(
            sixteen.map(|t| t.images().len()).map_err(|e| e.to_string()),
            Ok(16)
        );

        let seventeen = src.load_package(&folder_package(&folder, with_images(&paths)));
        assert_eq!(
            seventeen.err().map(|e| e.to_string()).as_deref(),
            Some(TOO_MANY_IMAGES)
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    // --- Icons Plinth brings, by name ---

    use plinth_domain::{ImageKind, NamedIcon};

    /// A single-file template with a named icon on a button, on a button
    /// that only shows the clock, on a second button that uses the first
    /// one's again, and on the sidebar's lock.
    const NAMED_ICONS: &str = r#"
schema_version: "1"
metadata: { game: WoW, version: "1", author: dev }
pages:
  - id: main
    components:
      - { id: fire, position: { row: 0, col: 0 }, keys: "m", label: "Fire", icon: "lucide:swords" }
      - { id: clock, position: { row: 0, col: 1 }, label: "{value}", show: { source: clock }, icon: "lucide:clock" }
      - { id: again, position: { row: 0, col: 2 }, keys: "n", label: "Again", icon: "lucide:swords" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock", icon: "lucide:lock" }
"#;

    fn named(raw: &str) -> NamedIcon {
        NamedIcon::parse(raw).unwrap().unwrap()
    }

    /// The image `image` as the library gives it, or why it is not one.
    fn library_icon(template: &Template, image: Option<ImageRef>) -> (String, ImageKind, bool) {
        let asset = &template.images()[image.expect("an icon").0];
        let ImageOrigin::Library(icon) = &asset.origin else {
            panic!("`{}` is not an icon of Plinth", asset.origin);
        };
        let svg = crate::icon_library::svg(icon).expect("an icon Plinth has");
        (
            icon.to_string(),
            asset.kind,
            &asset.bytes[..] == svg && !asset.animated,
        )
    }

    #[test]
    fn a_single_file_template_names_icons_of_plinth() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(NAMED_ICONS)
            .map_err(|e| e.to_string())
            .unwrap();
        let page = template.pages()[0].components();
        let sidebar = &template.sidebar().components;
        assert_eq!(
            library_icon(&template, page[0].visual.icon),
            ("lucide:swords".into(), ImageKind::Svg, true)
        );
        assert_eq!(
            library_icon(&template, page[1].visual.icon),
            ("lucide:clock".into(), ImageKind::Svg, true)
        );
        assert_eq!(
            library_icon(&template, sidebar[0].visual.icon),
            ("lucide:lock".into(), ImageKind::Svg, true)
        );
        // The same name twice is one image.
        assert_eq!(page[2].visual.icon, page[0].visual.icon);
        assert_eq!(template.images().len(), 3);
        let swords = &template.images()[page[0].visual.icon.unwrap().0];
        assert_eq!(swords.origin, ImageOrigin::Library(named("lucide:swords")));
        assert_eq!((swords.width, swords.height), (24, 24));
    }

    #[test]
    fn a_face_names_an_icon_and_another_face_a_file() {
        let folder = image_folder("named-face", &[("img/off.png", png(4, 4))]);
        let yaml = with_component(
            r#"keys: "f11"
        label: "Full screen"
        icon: "img/off.png"
        show:
          source: self.toggle
          states:
            - { value: on, icon: "lucide:swords" }
            - { value: off, icon: "img/off.png" }"#,
        );
        let template = load_in(&folder, yaml).unwrap();
        let button = &template.pages()[0].components()[0];
        let faces = &button.show.as_ref().unwrap().faces;
        assert_eq!(
            library_icon(&template, faces[0].icon),
            ("lucide:swords".into(), ImageKind::Svg, true)
        );
        // A file icon loads as before: read from the folder, once.
        assert_eq!(faces[1].icon, button.visual.icon);
        let off = &template.images()[faces[1].icon.unwrap().0];
        assert_eq!(file_path(off), "img/off.png");
        assert_eq!((off.kind, off.width, off.height), (ImageKind::Png, 4, 4));
        assert_eq!(template.images().len(), 2);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn named_icons_do_not_count_towards_the_image_limits() {
        let files: Vec<(String, Vec<u8>)> =
            (0..64).map(|i| (format!("p{i}.png"), png(1, 1))).collect();
        let refs: Vec<(&str, Vec<u8>)> =
            files.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
        let folder = image_folder("64-and-named", &refs);
        let paths: Vec<String> = files.into_iter().map(|(p, _)| p).collect();
        // Named icons before the files, on the page, and after them, in
        // the sidebar.
        let yaml = with_images(&paths)
            .replacen(
                "    components:\n",
                concat!(
                    "    components:\n",
                    "      - { id: first, position: { row: 7, col: 0 }, keys: \"m\", icon: \"lucide:swords\" }\n",
                    "      - { id: second, position: { row: 7, col: 1 }, keys: \"m\", icon: \"lucide:map\" }\n",
                ),
                1,
            )
            .replace(
                "sidebar: { default_side: right, components: [] }",
                concat!(
                    "sidebar:\n  default_side: right\n  components:\n",
                    "    - { id: lock, position: { row: 0, col: 0 }, action: \"app.toggle_lock\", icon: \"lucide:lock\" }\n",
                    "    - { id: side, position: { row: 1, col: 0 }, action: \"app.switch_sidebar\", icon: \"lucide:arrow-left-right\" }\n",
                ),
            );
        let template = load_in(&folder, yaml).unwrap();
        assert_eq!(template.images().len(), 68);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Why the template with `icon` (or, with `field`, another field)
    /// written `raw` on its only button is refused.
    fn named_refusal(field: &str, raw: &str) -> String {
        let src = FsTemplateSource::new(catalog()).unwrap();
        src.load_str(&with_component(&format!(
            "keys: \"m\"\n        {field}: \"{raw}\""
        )))
        .err()
        .map(|e| e.to_string())
        .unwrap_or_else(|| panic!("`{field}: {raw}` loaded"))
    }

    #[test]
    fn a_named_icon_plinth_does_not_have_is_refused() {
        assert_eq!(
            named_refusal("icon", "lucide:mapp"),
            "`lucide:mapp` is not an icon Plinth has"
        );
        assert_eq!(
            named_refusal("icon", "game:delapouite/nope"),
            "`game:delapouite/nope` is not an icon Plinth has"
        );
    }

    #[test]
    fn a_game_icon_without_its_folder_is_refused() {
        assert_eq!(
            named_refusal("icon", "game:backpack"),
            "`game:backpack` needs its folder, as in `game:delapouite/backpack`"
        );
    }

    #[test]
    fn a_badly_written_icon_name_is_refused() {
        for raw in ["lucide:", "lucide:Map", "lucide:a/b", "game:a/b/c", "game:"] {
            assert_eq!(
                named_refusal("icon", raw),
                format!(
                    "`{raw}` is not an icon name: it is `lucide:<name>` or `game:<folder>/<name>`"
                ),
                "`{raw}`"
            );
        }
    }

    #[test]
    fn a_named_icon_goes_only_in_icon() {
        assert_eq!(
            named_refusal("image", "lucide:map"),
            "`lucide:map` is an icon of Plinth: it goes in `icon`"
        );
        let src = FsTemplateSource::new(catalog()).unwrap();
        let background = src
            .load_str(&format!(
                "background: {{ image: \"game:delapouite/backpack\" }}\n{}",
                with_component("keys: \"m\"")
            ))
            .err()
            .map(|e| e.to_string());
        assert_eq!(
            background.as_deref(),
            Some("`game:delapouite/backpack` is an icon of Plinth: it goes in `icon`")
        );
        let face = src
            .load_str(&with_component(
                "keys: \"m\"\n        show: { source: self.toggle, states: [{ value: on, image: \"lucide:map\" }] }",
            ))
            .err()
            .map(|e| e.to_string());
        assert_eq!(
            face.as_deref(),
            Some("`lucide:map` is an icon of Plinth: it goes in `icon`")
        );
    }

    #[test]
    fn anything_else_in_icon_is_still_a_path() {
        for raw in ["xyz:map", "C:x.png", "Lucide:map"] {
            assert_eq!(
                named_refusal("icon", raw),
                format!(
                    "`{raw}` is not a valid image path: each part must start with a letter or a digit and hold only letters, digits, `.`, `_` and `-`, up to 64 characters"
                ),
                "`{raw}`"
            );
        }
        assert_eq!(
            named_refusal("icon", "img/x.png"),
            "a single-file template cannot reference images; put it in a folder with template.yaml"
        );
    }

    #[test]
    fn the_same_file_used_twice_counts_once() {
        let mut files: Vec<(String, Vec<u8>)> =
            (0..63).map(|i| (format!("p{i}.png"), png(1, 1))).collect();
        files.push((
            "img/dup.webp".into(),
            include_bytes!("fixtures/lossless-3x2.webp").to_vec(),
        ));
        let refs: Vec<(&str, Vec<u8>)> =
            files.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
        let folder = image_folder("same-file", &refs);
        // On a disk that ignores case (macOS, Windows) another spelling is the
        // same file, and only its canonical path tells; elsewhere the same
        // spelling twice is.
        let again = if folder.join("img/Dup.webp").is_file() {
            "img/Dup.webp"
        } else {
            "img/dup.webp"
        };
        let mut paths: Vec<String> = files.into_iter().map(|(p, _)| p).collect();
        paths.push(again.into());
        let src = FsTemplateSource::new(catalog()).unwrap();

        // 65 buttons, 64 files.
        let template = src
            .load_package(&folder_package(&folder, with_images(&paths)))
            .unwrap();

        assert_eq!(template.images().len(), 64);
        let components = template.pages()[0].components();
        assert_eq!(components[63].visual.image, Some(ImageRef(63)));
        assert_eq!(components[64].visual.image, Some(ImageRef(63)));
        let webp = &template.images()[63];
        assert_eq!(webp.kind, plinth_domain::ImageKind::Webp);
        assert_eq!((webp.width, webp.height), (3, 2));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn loads_jpeg_gif_and_animated_images() {
        use crate::image_check::test_images::{chunk, gif, idat, ihdr, jpeg, png_from};
        use plinth_domain::ImageKind;
        // `acTL`: two frames, played forever.
        let apng = png_from(&[
            ihdr(3, 2),
            chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]),
            idat(3, 2),
            chunk(b"IEND", &[]),
        ]);
        let folder = image_folder(
            "formats",
            &[
                ("img/glow.png", apng),
                ("img/spin.gif", gif(3, 2, 2)),
                ("img/still.gif", gif(4, 4, 1)),
                ("img/photo.jpg", jpeg(0xC0, 8, 40, 30)),
                ("img/scan.jpeg", jpeg(0xC2, 8, 20, 10)),
            ],
        );
        let button = |id: &str, col: u32, look: &str| {
            format!(
                "      - {{ id: {id}, position: {{ row: 0, col: {col} }}, keys: \"m\", {look} }}\n"
            )
        };
        let yaml = format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\nbackground: {{ image: \"img/glow.png\" }}\npages:\n  - id: main\n    components:\n{}{}{}{}sidebar: {{ default_side: right, components: [] }}\n",
            button("spin", 0, r#"image: "img/spin.gif""#),
            button("still", 1, r#"image: "img/still.gif""#),
            button("photo", 2, r#"icon: "img/photo.jpg""#),
            button("scan", 3, r#"icon: "img/scan.jpeg", hide_label: true"#),
        );

        let template = load_in(&folder, yaml).unwrap();

        let image_of = |id: &str| {
            let component = template.pages()[0]
                .components()
                .iter()
                .find(|c| c.id.as_str() == id)
                .unwrap();
            let image = component.visual.image.or(component.visual.icon).unwrap();
            let asset = &template.images()[image.0];
            (
                file_path(asset),
                asset.kind,
                (asset.width, asset.height),
                asset.animated,
            )
        };
        assert_eq!(
            image_of("spin"),
            ("img/spin.gif", ImageKind::Gif, (3, 2), true)
        );
        assert_eq!(
            image_of("still"),
            ("img/still.gif", ImageKind::Gif, (4, 4), false)
        );
        assert_eq!(
            image_of("photo"),
            ("img/photo.jpg", ImageKind::Jpeg, (40, 30), false)
        );
        assert_eq!(
            image_of("scan"),
            ("img/scan.jpeg", ImageKind::Jpeg, (20, 10), false)
        );
        let background = template.page_background(&root_view(0)).unwrap();
        let glow = &template.images()[background.0];
        assert_eq!(
            (file_path(glow), glow.kind, glow.animated),
            ("img/glow.png", ImageKind::Png, true)
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_single_file_template_cannot_reference_images() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let yaml = with_component("keys: \"m\"\n        image: \"img/fire.png\"");

        let err = src.load_str(&yaml).unwrap_err();

        assert_eq!(
            err.to_string(),
            "a single-file template cannot reference images; put it in a folder with template.yaml"
        );
    }
    // --- Icons, hidden labels, and where each look is allowed ---

    /// A PNG of `width` × `height` with no pixels: the loader only reads the
    /// header, so it can claim any size and stay a few bytes long.
    fn png_head(width: u32, height: u32) -> Vec<u8> {
        use crate::image_check::test_images::{chunk, ihdr, png_from};
        png_from(&[ihdr(width, height), chunk(b"IEND", &[])])
    }

    fn load_in(folder: &Path, yaml: String) -> Result<Template, String> {
        let src = FsTemplateSource::new(catalog()).unwrap();
        src.load_package(&folder_package(folder, yaml))
            .map_err(|e| e.to_string())
    }

    /// `with_component` for a button that sends `m`, plus `extra` lines.
    #[test]
    fn maps_languages() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let button = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].clone())
                .map_err(|e| e.to_string())
        };
        let ctrl = |key: u16| {
            Action::Keys(
                KeyMacro::new(vec![plinth_domain::KeyChord::new(
                    vec![ScanCode(29)],
                    ScanCode(key),
                )
                .unwrap()])
                .unwrap(),
            )
        };
        let tag = |raw: &str| LanguageTag::parse(raw).unwrap();

        let mapped = button(concat!(
            "keys: \"ctrl+a\"\n        label: \"Select all\"\n",
            "        languages:\n",
            "          es: { keys: \"ctrl+e\", label: \"Seleccionar todo\" }\n",
            "          fr-FR: { label: \"Tout sélectionner\" }\n",
            "          pt-BR: { keys: [\"ctrl+a\", \"ctrl+e\"] }",
        ))
        .unwrap();
        assert_eq!(mapped.action, Some(ctrl(30)));
        assert_eq!(mapped.visual.label.as_deref(), Some("Select all"));
        let expected: BTreeMap<LanguageTag, LanguageEntry> = [
            (
                tag("es"),
                LanguageEntry {
                    action: Some(ctrl(18)),
                    label: Some("Seleccionar todo".into()),
                    sublabel: None,
                    ..LanguageEntry::default()
                },
            ),
            (
                tag("fr-FR"),
                LanguageEntry {
                    action: None,
                    label: Some("Tout sélectionner".into()),
                    sublabel: None,
                    ..LanguageEntry::default()
                },
            ),
            (
                tag("pt-BR"),
                LanguageEntry {
                    action: Some(Action::Keys(
                        KeyMacro::new(vec![
                            plinth_domain::KeyChord::new(vec![ScanCode(29)], ScanCode(30)).unwrap(),
                            plinth_domain::KeyChord::new(vec![ScanCode(29)], ScanCode(18)).unwrap(),
                        ])
                        .unwrap(),
                    )),
                    label: None,
                    sublabel: None,
                    ..LanguageEntry::default()
                },
            ),
        ]
        .into();
        assert_eq!(mapped.languages, expected);

        // An entry's `action` and `steps` are mapped as the button's.
        let tap = |body: &str| button(body).unwrap().action.unwrap();
        let steps =
            "steps: [{ keys: \"m\", hold_ms: 50 }, { wait_ms: 20 }, { action: \"v_eject\" }]";
        let mapped = button(&format!(
            "keys: \"m\"\n        languages:\n          es: {{ action: \"v_eject\" }}\n          de: {{ {steps}, label: \"Karte\" }}"
        ))
        .unwrap();
        let expected: BTreeMap<LanguageTag, LanguageEntry> = [
            (
                tag("es"),
                LanguageEntry {
                    action: Some(tap(r#"action: "v_eject""#)),
                    label: None,
                    sublabel: None,
                    ..LanguageEntry::default()
                },
            ),
            (
                tag("de"),
                LanguageEntry {
                    action: Some(tap(steps)),
                    label: Some("Karte".into()),
                    sublabel: None,
                    ..LanguageEntry::default()
                },
            ),
        ]
        .into();
        assert_eq!(mapped.languages, expected);
        // Its action goes through the catalog, as the button's, and what
        // fails names the language.
        assert_eq!(
            button("keys: \"m\"\n        languages: { es: { action: \"v_nope\" } }").unwrap_err(),
            "unknown action: `v_nope` (not in the catalog) (language `es`)"
        );
        // Its steps follow the button's rules, with the language too.
        assert_eq!(
            button(
                "keys: \"m\"\n        languages: { es: { steps: [{ keys: \"m\" }, { wait_ms: 20 }] } }"
            )
            .unwrap_err(),
            "`btn` ends its steps with a wait, which does nothing (language `es`)"
        );

        // A button without `languages` has none.
        assert!(button(r#"keys: "m""#).unwrap().languages.is_empty());
        // The keys of an entry go through the same names as the button's.
        assert_eq!(
            button("keys: \"m\"\n        languages: { es: { keys: \"f25\" } }").unwrap_err(),
            "unknown key name `f25` in `f25` (language `es`)"
        );
        // An entry takes only `label` and one of `keys`, `action` or
        // `steps`, and the schema says where.
        for entry in [
            "{ long_press: { keys: \"x\" } }",
            "{ hold: \"x\" }",
            "{ keys: \"\" }",
            "{ keys: \"x\", action: \"v_eject\" }",
            "{ keys: \"x\", steps: [{ keys: \"x\" }] }",
            "{ action: \"v_eject\", steps: [{ keys: \"x\" }] }",
        ] {
            let refused = button(&format!(
                "keys: \"m\"\n        languages: {{ es: {entry} }}"
            ))
            .unwrap_err();
            assert!(
                refused.starts_with(
                    "the template does not satisfy the schema at `/pages/0/components/0/languages/es"
                ),
                "{entry}: {refused}"
            );
        }
    }

    #[test]
    fn a_sublabel_loads_with_its_languages() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let mapped = src
            .load_str(&with_component(concat!(
                "keys: \"m\"\n        label: \"42%\"\n        sublabel: \"CPU\"\n",
                "        languages:\n",
                "          es: { sublabel: \"Procesador\" }\n",
                "          fr: { label: \"Charge\" }\n",
                "        show:\n",
                "          source: system.cpu\n",
                "          states:\n",
                "            - { when: { above: 80 }, sublabel: \"Hot {value}%\" }",
            )))
            .map(|template| template.pages()[0].components()[0].clone())
            .map_err(|e| e.to_string())
            .unwrap();
        assert_eq!(mapped.visual.label.as_deref(), Some("42%"));
        assert_eq!(mapped.visual.sublabel.as_deref(), Some("CPU"));
        let entry = |language: &str| {
            mapped
                .languages
                .get(&LanguageTag::parse(language).unwrap())
                .cloned()
        };
        assert_eq!(
            entry("es"),
            Some(LanguageEntry {
                action: None,
                label: None,
                sublabel: Some("Procesador".into()),
                ..LanguageEntry::default()
            })
        );
        // A language that does not give one keeps the button's.
        assert_eq!(entry("fr").and_then(|entry| entry.sublabel), None);
        // A face gives its own.
        let faces = &mapped.show.as_ref().unwrap().faces;
        assert_eq!(faces[0].sublabel.as_deref(), Some("Hot {value}%"));
    }

    // --- A text with its languages beside it ---

    /// A template with every text there is, written as the entries of
    /// `texts`: the name of a page; the label and the sublabel of a button,
    /// and those of its face; the name of a folder and of its page; and the
    /// label of a button of the sidebar. Each is the lines of its place, from
    /// its first field on, with no indentation.
    fn all_texts(texts: [&str; 6]) -> String {
        let at = |indent: usize, lines: &str| -> String {
            lines
                .lines()
                .map(|line| format!("{}{line}\n", " ".repeat(indent)))
                .collect()
        };
        let [page, button, face, folder, folder_page, sidebar] = texts;
        [
            "schema_version: \"1\"\nmetadata: { game: SC, version: \"4.0\", author: dev }\npages:\n  - id: main\n",
            &at(4, page),
            "    components:\n      - id: cpu\n        position: { row: 0, col: 0 }\n        keys: \"m\"\n",
            &at(8, button),
            "        show:\n          source: system.cpu\n          states:\n            - when: { above: 80 }\n",
            &at(14, face),
            "      - { id: open, position: { row: 0, col: 1 }, action: \"app.open_folder:raid\", label: \"Open\" }\n",
            "folders:\n  - id: raid\n",
            &at(4, folder),
            "    pages:\n      - id: boss\n",
            &at(8, folder_page),
            "        components:\n          - { id: raid_back, position: { row: 0, col: 0 }, action: \"app.back\" }\n",
            "sidebar:\n  default_side: right\n  components:\n    - id: lock\n      position: { row: 0, col: 0 }\n      action: \"app.toggle_lock\"\n",
            &at(6, sidebar),
        ]
        .concat()
    }

    fn load(yaml: &str) -> Result<Template, String> {
        FsTemplateSource::new(catalog())
            .unwrap()
            .load_str(yaml)
            .map_err(|e| e.to_string())
    }

    /// `a` and `b` are the same template but for how it was written: whether
    /// its own texts are said to be in English.
    fn assert_same_parts(a: &Template, b: &Template) {
        assert_eq!(a.pages(), b.pages());
        assert_eq!(a.folders(), b.folders());
        assert_eq!(a.sidebar(), b.sidebar());
        assert_eq!(a.metadata(), b.metadata());
        assert_eq!(a.schema_version(), b.schema_version());
    }

    #[test]
    fn a_template_is_the_same_written_either_way() {
        let beside = load(&all_texts([
            "name: { en: \"Main\", es: \"Principal\", zh-Hans: \"主页\" }",
            "label: { es: \"Procesador\", en: \"CPU\", fr: \"Processeur\" }\nsublabel: { en: \"Load\", es: \"Carga\" }",
            "label: { en: \"Hot {value}\", es: \"Caliente {value}\" }\nsublabel: { en: \"Now\", es: \"Ahora\", pt-BR: \"Agora\" }",
            "name: { en: \"Raid\", es: \"Banda\" }",
            "name: { en: \"Boss\", es: \"Jefe\" }",
            "label: { en: \"Lock\", es: \"Bloquear\" }",
        ]))
        .unwrap();
        let apart = load(&all_texts([
            "name: \"Main\"\nlanguages: { es: { name: \"Principal\" }, zh-Hans: { name: \"主页\" } }",
            "label: \"CPU\"\nsublabel: \"Load\"\nlanguages: { es: { label: \"Procesador\", sublabel: \"Carga\" }, fr: { label: \"Processeur\" } }",
            "label: \"Hot {value}\"\nsublabel: \"Now\"\nlanguages: { es: { label: \"Caliente {value}\", sublabel: \"Ahora\" }, pt-BR: { sublabel: \"Agora\" } }",
            "name: \"Raid\"\nlanguages: { es: { name: \"Banda\" } }",
            "name: \"Boss\"\nlanguages: { es: { name: \"Jefe\" } }",
            "label: \"Lock\"\nlanguages: { es: { label: \"Bloquear\" } }",
        ]))
        .unwrap();

        assert_same_parts(&beside, &apart);
        // Not by losing them in both: the texts are where they go.
        let tag = |raw: &str| LanguageTag::parse(raw).unwrap();
        let page = &beside.pages()[0];
        assert_eq!(page.name().map(DisplayName::as_str), Some("Main"));
        assert_eq!(page.names().len(), 2);
        let cpu = &page.components()[0];
        assert_eq!(cpu.visual.label.as_deref(), Some("CPU"));
        assert_eq!(cpu.visual.sublabel.as_deref(), Some("Load"));
        assert_eq!(
            cpu.languages.get(&tag("es")),
            Some(&LanguageEntry {
                action: None,
                label: Some("Procesador".into()),
                sublabel: Some("Carga".into()),
                ..LanguageEntry::default()
            })
        );
        assert_eq!(cpu.languages.len(), 2);
        let face = &cpu.show.as_ref().unwrap().faces[0];
        assert_eq!(face.label.as_deref(), Some("Hot {value}"));
        assert_eq!(face.sublabel.as_deref(), Some("Now"));
        assert_eq!(
            face.languages.get(&tag("es")),
            Some(&says("Caliente {value}", Some("Ahora")))
        );
        assert_eq!(face.languages.len(), 2);
        // What differs is only what the author says of their own texts.
        assert!(beside.english_base());
        assert!(!apart.english_base());
        for language in ["es", "fr", "pt-BR", "zh-Hans", "en"] {
            assert_same_parts(
                &beside.in_language(Some(&tag(language)), Some(&tag(language))),
                &apart.in_language(Some(&tag(language)), Some(&tag(language))),
            );
        }
    }

    #[test]
    fn a_text_in_any_part_makes_the_template_one_in_english() {
        let none = ["", "", "", "", "", ""];
        assert!(!load(&all_texts(none)).unwrap().english_base());
        for (place, text) in [
            (0, "name: { en: \"Main\", es: \"Principal\" }"),
            (1, "label: { en: \"CPU\", es: \"Procesador\" }"),
            (1, "sublabel: { en: \"Load\", es: \"Carga\" }"),
            (2, "label: { en: \"Hot\", es: \"Caliente\" }"),
            (2, "sublabel: { en: \"Now\", es: \"Ahora\" }"),
            (3, "name: { en: \"Raid\", es: \"Banda\" }"),
            (4, "name: { en: \"Boss\", es: \"Jefe\" }"),
            (5, "label: { en: \"Lock\", es: \"Bloquear\" }"),
        ] {
            let mut texts = none;
            texts[place] = text;
            let template = load(&all_texts(texts)).unwrap_or_else(|e| panic!("{text}: {e}"));
            assert!(template.english_base(), "{text}");
            assert_eq!(
                template.text_languages(),
                [LanguageTag::parse("es").unwrap()].into(),
                "{text}"
            );
        }
    }

    #[test]
    fn a_text_in_english_alone_is_the_text_as_it_is() {
        let beside = load(&all_texts([
            "name: { en: \"Main\" }",
            "label: { en: \"CPU\" }\nsublabel: { en-US: \"Load\" }",
            "label: { en: \"Hot\" }",
            "name: { en-GB: \"Raid\" }",
            "",
            "label: { en: \"\" }",
        ]))
        .unwrap();
        let plain = load(&all_texts([
            "name: \"Main\"",
            "label: \"CPU\"\nsublabel: \"Load\"",
            "label: \"Hot\"",
            "name: \"Raid\"",
            "",
            "label: \"\"",
        ]))
        .unwrap();
        assert_same_parts(&beside, &plain);
        // Nobody misses its other languages.
        assert!(beside.text_languages().is_empty());
        assert!(beside.missing_texts().values().all(|missing| *missing == 0));
    }

    /// The button of `with_component` with `body`.
    fn button_with(body: &str) -> Component {
        load(&with_component(&format!("keys: \"m\"\n        {body}")))
            .unwrap_or_else(|e| panic!("{body}: {e}"))
            .pages()[0]
            .components()[0]
            .clone()
    }

    #[test]
    fn any_english_is_the_one_of_the_template() {
        for (label, own, others) in [
            ("{ en-GB: Colour, es: Color }", "Colour", &["es"][..]),
            ("{ es: Color, en-US: Color! }", "Color!", &["es"]),
            // `en` before any other, wherever it is written.
            (
                "{ en-US: Color!, en-GB: Colour, en: Hue }",
                "Hue",
                &["en-GB", "en-US"],
            ),
            // And without it, the first by its name.
            ("{ en-US: Color!, en-GB: Colour }", "Colour", &["en-US"]),
            ("{ en-US: Color!, en-AU: Colour }", "Colour", &["en-US"]),
        ] {
            let button = button_with(&format!("label: {label}"));
            assert_eq!(button.visual.label.as_deref(), Some(own), "{label}");
            let languages: Vec<&str> = button.languages.keys().map(LanguageTag::as_str).collect();
            assert_eq!(languages, others, "{label}");
        }
    }

    #[test]
    fn an_english_that_is_the_base_of_a_text_is_not_missing_from_it() {
        // The first is told in `en-GB`, and the second in `en-US`: neither lacks
        // its English. French is missing from one.
        let template = load(&all_texts([
            "",
            "label: { en-US: Color, en-GB: Colour, es: Color, fr: Couleur }",
            "",
            "",
            "",
            "label: { en-US: Jump, es: Saltar }",
        ]))
        .unwrap();
        let missing: Vec<(String, usize)> = template
            .missing_texts()
            .into_iter()
            .map(|(language, texts)| (language.to_string(), texts))
            .collect();
        let expected = [("en", 0), ("en-US", 0), ("es", 0), ("fr", 1)];
        assert_eq!(missing, expected.map(|(tag, texts)| (tag.into(), texts)));
    }

    /// Before, a language could not change what goes on while it is pressed.
    #[test]
    fn a_hold_with_keys_in_the_old_languages_is_a_tap_in_them() {
        let template = load(&with_component(
            "hold: \"shift\"\n        label: Run\n        languages: { es: { keys: \"r\" } }",
        ))
        .unwrap();
        let tap = |language: Option<LanguageTag>| {
            let template = template.in_language(language.as_ref(), language.as_ref());
            template.pages()[0].components()[0].action.clone()
        };
        assert!(
            matches!(tap(None), Some(Action::Hold(_))),
            "{:?}",
            tap(None)
        );
        let spanish = tap(LanguageTag::parse("es").ok());
        assert!(matches!(spanish, Some(Action::Keys(_))), "{spanish:?}");
    }

    #[test]
    fn a_template_in_another_english_is_shown_in_it() {
        let template = load(&with_component(
            "keys: \"m\"\n        label: { en-GB: \"Colour\", es: \"Color\" }",
        ))
        .unwrap();
        let shown = |preferred: &[&str]| {
            let preferred: Vec<LanguageTag> = preferred
                .iter()
                .map(|raw| LanguageTag::parse(raw).unwrap())
                .collect();
            template
                .in_language(template.language_for(&preferred).as_ref(), None)
                .pages()[0]
                .components()[0]
                .visual
                .label
                .clone()
                .unwrap()
        };
        assert_eq!(shown(&["en-US", "es-ES"]), "Colour");
        assert_eq!(shown(&["en-GB"]), "Colour");
        assert_eq!(shown(&["es-ES", "en-US"]), "Color");
        assert_eq!(shown(&["fr-FR"]), "Colour");
        assert_eq!(shown(&["fr-FR", "es-ES"]), "Color");
    }

    #[test]
    fn a_language_reads_as_text_whatever_its_letters() {
        // `no` is a language here, and not the `false` of YAML.
        let button =
            button_with("label: { en: Jump, no: Hopp, zh-Hans: 跳, ar: قفز, es-419: Salta }");
        let label = |raw: &str| {
            button
                .languages
                .get(&LanguageTag::parse(raw).unwrap())
                .and_then(|entry| entry.label.as_deref())
        };
        assert_eq!(label("no"), Some("Hopp"));
        assert_eq!(label("zh-Hans"), Some("跳"));
        assert_eq!(label("ar"), Some("قفز"));
        assert_eq!(label("es-419"), Some("Salta"));
        assert_eq!(button.languages.len(), 4);
    }

    #[test]
    fn a_text_by_language_needs_english() {
        let refused = |place: usize, text: &str| {
            let mut texts = ["", "", "", "", "", ""];
            texts[place] = text;
            load(&all_texts(texts)).err()
        };
        let why = |place: &str| {
            Some(format!(
                "{place} has a text by language without English; add `en`"
            ))
        };
        let (name, label, sublabel) = (
            "name: { es: \"Uno\", fr: \"Un\" }",
            "label: { es: \"Uno\", fr: \"Un\" }",
            "sublabel: { es: \"Uno\" }",
        );
        assert_eq!(refused(0, name), why("page `main`"));
        assert_eq!(refused(1, label), why("`cpu`"));
        assert_eq!(refused(1, sublabel), why("`cpu`"));
        assert_eq!(refused(2, label), why("`cpu`"));
        assert_eq!(refused(2, sublabel), why("`cpu`"));
        assert_eq!(refused(3, name), why("folder `raid`"));
        assert_eq!(refused(4, name), why("page `boss` of folder `raid`"));
        assert_eq!(refused(5, label), why("`lock`"));
        // Each text needs its own: the other one having it is not enough.
        assert_eq!(
            refused(1, "label: { en: \"One\" }\nsublabel: { es: \"Uno\" }"),
            why("`cpu`")
        );
        // English is `en` and its variants, not what starts like it.
        assert_eq!(refused(1, "label: { enm: \"One\" }"), why("`cpu`"));
    }

    #[test]
    fn a_part_says_its_languages_one_way() {
        let (map, apart) = (
            "label: { en: \"One\", es: \"Uno\" }",
            "languages: { fr: { label: \"Un\" } }",
        );
        let both_names = "name: { en: \"One\", es: \"Uno\" }\nlanguages: { fr: { name: \"Un\" } }";
        let refused = |texts: [&str; 6]| load(&all_texts(texts)).err();
        let why = |place: &str| {
            Some(format!(
                "{place} has `languages` and a text by language; write it one way"
            ))
        };
        let both = format!("{map}\n{apart}");
        assert_eq!(refused(["", &both, "", "", "", ""]), why("`cpu`"));
        assert_eq!(refused(["", "", &both, "", "", ""]), why("`cpu`"));
        assert_eq!(refused(["", "", "", "", "", &both]), why("`lock`"));
        // A button is one with its faces.
        assert_eq!(refused(["", map, apart, "", "", ""]), why("`cpu`"));
        assert_eq!(refused(["", apart, map, "", "", ""]), why("`cpu`"));
        // The second line counts as the first, and so does a language that
        // only has keys.
        for both in [
            "label: \"One\"\nsublabel: { en: \"Two\", es: \"Dos\" }\nlanguages: { es: { label: \"Uno\" } }",
            "label: { en: \"One\", es: \"Uno\" }\nlanguages: { es: { keys: \"n\" } }",
        ] {
            assert_eq!(refused(["", both, "", "", "", ""]), why("`cpu`"), "{both}");
        }
        assert_eq!(
            refused([both_names, "", "", "", "", ""]),
            why("page `main`")
        );
        assert_eq!(
            refused(["", "", "", both_names, "", ""]),
            why("folder `raid`")
        );
        assert_eq!(
            refused(["", "", "", "", both_names, ""]),
            why("page `boss` of folder `raid`")
        );

        // Each part on its own can be written its way.
        let mixed = load(&all_texts([
            "name: \"One\"\nlanguages: { es: { name: \"Uno\" } }",
            map,
            "",
            "name: { en: \"One\", es: \"Uno\" }",
            "",
            "label: \"One\"\nlanguages: { es: { label: \"Uno\" } }",
        ]))
        .unwrap();
        assert!(mixed.english_base());
        assert_eq!(
            mixed.text_languages(),
            [LanguageTag::parse("es").unwrap()].into()
        );
    }

    // --- Keys with their languages beside them ---

    fn tag(raw: &str) -> LanguageTag {
        LanguageTag::parse(raw).unwrap()
    }

    /// The button of `with_component` with only `body`, or why it is refused.
    fn button_of(body: &str) -> Result<Component, String> {
        load(&with_component(body)).map(|template| template.pages()[0].components()[0].clone())
    }

    /// What `body` fires, by a tap, a long press and a double tap.
    fn fires(body: &str) -> [Option<Action>; 3] {
        let button = button_of(body).unwrap_or_else(|e| panic!("{body}: {e}"));
        [button.action, button.long_press, button.double_tap]
    }

    /// Every place a key goes by language, as a body with `{}` where its
    /// keys go, and what is written there in English and in Spanish.
    const PLACES: [(&str, &str, &str); 14] = [
        ("keys: {}", "\"ctrl+a\"", "\"ctrl+e\""),
        ("keys: {}", "[\"a\", \"b\"]", "[\"c\", \"d\"]"),
        ("keys: {}", "\"m\"", "[\"c\", \"d\"]"),
        ("action: {}", "\"v_eject\"", "\"app.next_page\""),
        (
            "steps: {}",
            "[{ keys: \"m\", hold_ms: 50 }]",
            "[{ keys: \"n\" }, { wait_ms: 20 }, { action: \"v_eject\" }]",
        ),
        ("hold: {}", "\"w\"", "\"shift+e\""),
        ("loop: { keys: {}, every_ms: 1000 }", "\"f\"", "\"g\""),
        ("repeat: { keys: {}, every_ms: 120 }", "\"q\"", "\"e\""),
        (
            "keys: \"m\"\n        long_press: { keys: {} }",
            "\"x\"",
            "\"y\"",
        ),
        (
            "keys: \"m\"\n        long_press: { steps: {} }",
            "[{ keys: \"x\" }]",
            "[{ keys: \"y\" }]",
        ),
        (
            "keys: \"m\"\n        long_press: { hold: {} }",
            "\"x\"",
            "\"y\"",
        ),
        (
            "keys: \"m\"\n        long_press: { loop: { keys: {}, every_ms: 50 } }",
            "\"x\"",
            "\"y\"",
        ),
        (
            "keys: \"m\"\n        double_tap: { keys: {} }",
            "\"x\"",
            "\"y\"",
        ),
        (
            "keys: \"m\"\n        double_tap: { action: {} }",
            "\"v_eject\"",
            "\"app.next_page\"",
        ),
    ];

    /// `place` with `keys` in it.
    fn put(place: &str, keys: &str) -> String {
        place.replacen("{}", keys, 1)
    }

    #[test]
    fn every_key_can_have_its_languages_beside_it() {
        for (place, en, es) in PLACES {
            let body = put(place, &format!("{{ es: {es}, en: {en} }}"));
            let template = load(&with_component(&body)).unwrap_or_else(|e| panic!("{body}: {e}"));
            assert_eq!(template.key_languages(), [tag("es")].into(), "{body}");
            assert!(template.text_languages().is_empty(), "{body}");
            let fired_in = |keys: Option<&LanguageTag>| {
                let shown = template.in_language(None, keys);
                let button = shown.pages()[0].components()[0].clone();
                [button.action, button.long_press, button.double_tap]
            };
            // As the same button written with the keys of one language.
            assert_eq!(fired_in(None), fires(&put(place, en)), "{body}");
            assert_eq!(fired_in(Some(&tag("es"))), fires(&put(place, es)), "{body}");
        }
    }

    #[test]
    fn keys_in_english_alone_are_the_keys_as_they_are() {
        for (place, en, _) in PLACES {
            for english in ["en", "en-GB"] {
                let body = put(place, &format!("{{ {english}: {en} }}"));
                let beside = button_of(&body).unwrap_or_else(|e| panic!("{body}: {e}"));
                assert_eq!(beside, button_of(&put(place, en)).unwrap(), "{body}");
            }
        }
        // `en` before its variants, wherever it is written.
        let button = button_of("keys: { en-GB: \"b\", es: \"c\", en: \"a\" }").unwrap();
        assert_eq!(button.action, fires("keys: \"a\"")[0]);
        let languages: Vec<&str> = button.languages.keys().map(LanguageTag::as_str).collect();
        assert_eq!(languages, ["en-GB", "es"]);
    }

    #[test]
    fn a_button_is_the_same_with_its_keys_written_either_way() {
        for (field, en, es) in [
            ("keys", "\"ctrl+a\"", "\"ctrl+e\""),
            ("action", "\"v_eject\"", "\"app.next_page\""),
            (
                "steps",
                "[{ keys: \"m\" }]",
                "[{ keys: \"n\", hold_ms: 50 }]",
            ),
        ] {
            let beside = button_of(&format!("{field}: {{ en: {en}, es: {es} }}")).unwrap();
            let apart = button_of(&format!(
                "{field}: {en}\n        languages: {{ es: {{ {field}: {es} }} }}"
            ))
            .unwrap();
            assert_eq!(beside, apart, "{field}");
        }
    }

    #[test]
    fn a_button_joins_its_texts_and_the_keys_of_each_gesture() {
        let button = button_of(concat!(
            "keys: { en: \"a\", es: \"b\" }\n",
            "        label: { en: \"One\", es: \"Uno\", fr: \"Un\" }\n",
            "        sublabel: { en: \"Two\", es: \"Dos\" }\n",
            "        long_press: { keys: { en: \"c\", es: \"d\", de: \"e\" } }\n",
            "        double_tap: { keys: { en: \"f\", fr: \"g\" } }",
        ))
        .unwrap();
        let key = |raw: &str| fires(&format!("keys: \"{raw}\""))[0].clone();
        assert_eq!(
            [&button.action, &button.long_press, &button.double_tap],
            [&key("a"), &key("c"), &key("f")]
        );
        let expected: BTreeMap<LanguageTag, LanguageEntry> = [
            (
                tag("de"),
                LanguageEntry {
                    long_press: key("e"),
                    ..LanguageEntry::default()
                },
            ),
            (
                tag("es"),
                LanguageEntry {
                    action: key("b"),
                    long_press: key("d"),
                    double_tap: None,
                    label: Some("Uno".into()),
                    sublabel: Some("Dos".into()),
                },
            ),
            (
                tag("fr"),
                LanguageEntry {
                    double_tap: key("g"),
                    label: Some("Un".into()),
                    ..LanguageEntry::default()
                },
            ),
        ]
        .into();
        assert_eq!(button.languages, expected);
    }

    #[test]
    fn keys_by_language_need_english() {
        for (place, _, es) in PLACES {
            let body = put(place, &format!("{{ es: {es}, fr: {es} }}"));
            let why = button_of(&body)
                .err()
                .unwrap_or_else(|| panic!("{body} loads"));
            assert!(
                why.starts_with("`btn` has ")
                    && why.ends_with(" by language without English; add `en`"),
                "{body}: {why}"
            );
        }
        // The label having it is not enough.
        let why = button_of("keys: { es: \"m\" }\n        label: { en: \"Map\" }").unwrap_err();
        assert!(why.ends_with("without English; add `en`"), "{why}");
    }

    #[test]
    fn a_button_with_languages_has_no_keys_by_language() {
        for (place, en, es) in PLACES {
            let body = format!(
                "{}\n        languages: {{ fr: {{ label: \"Un\" }} }}",
                put(place, &format!("{{ en: {en}, es: {es} }}"))
            );
            let why = button_of(&body)
                .err()
                .unwrap_or_else(|| panic!("{body} loads"));
            assert!(
                why.starts_with("`btn` has `languages` and ") && why.ends_with("write it one way"),
                "{body}: {why}"
            );
        }
    }

    #[test]
    fn keys_by_language_make_the_template_one_in_english_too() {
        for (place, en, es) in PLACES {
            let keys = |keys: &str| load(&with_component(&put(place, keys))).unwrap();
            assert!(!keys(en).english_base(), "{place}");
            let beside = keys(&format!("{{ en: {en}, es: {es} }}"));
            assert!(beside.english_base(), "{place}");
        }
    }

    #[test]
    fn a_mistake_in_the_keys_of_a_language_names_it() {
        for (body, why) in [
            (
                "keys: { en: \"m\", es: \"f25\" }",
                "unknown key name `f25` in `f25` (language `es`)",
            ),
            (
                "loop: { keys: { en: \"m\", es: \"f25\" }, every_ms: 50 }",
                "unknown key name `f25` in `f25` (language `es`)",
            ),
            (
                "keys: \"m\"\n        long_press: { keys: { en: \"m\", es: \"f25\" } }",
                "unknown key name `f25` in `f25` (language `es`)",
            ),
            (
                "action: { en: \"v_eject\", es: \"v_nope\" }",
                "unknown action: `v_nope` (not in the catalog) (language `es`)",
            ),
            (
                "steps: { en: [{ keys: \"m\" }], es: [{ keys: \"m\" }, { wait_ms: 20 }] }",
                "`btn` ends its steps with a wait, which does nothing (language `es`)",
            ),
            (
                "steps: { en: [{ keys: \"m\" }], es: [{ keys: \"q\", hold_ms: 3000 }, { keys: \"m\" }] }",
                "`btn` takes 3030 ms, more than the 3000 ms a press may take (language `es`)",
            ),
            (
                "keys: \"m\"\n        double_tap: { steps: { en: [{ keys: \"m\" }], es: [{ keys: \"q\", hold_ms: 3000 }, { keys: \"m\" }] } }",
                "`btn` takes 3030 ms, more than the 3000 ms a press may take (language `es`)",
            ),
            (
                "hold: { en: \"w\", es: [\"w\", \"e\"] }",
                "`btn` holds a list of keys; `hold` takes a single key or chord (language `es`)",
            ),
            (
                "keys: \"m\"\n        long_press: { action: { en: \"app.next_page\", es: \"app.open_folder:nada\" } }",
                "invalid folder reference: nada (language `es`)",
            ),
        ] {
            assert_eq!(button_of(body).err().as_deref(), Some(why), "{body}");
        }
    }

    #[test]
    fn the_schema_says_what_is_wrong_in_keys_by_language() {
        for (body, place) in [
            ("keys: {}", "/keys"),
            ("keys: { en: 3 }", "/keys/en"),
            ("keys: { en: \"m\", es: \"\" }", "/keys/es"),
            ("keys: { en: \"m\", es: [] }", "/keys/es"),
            ("keys: { en: \"m\", es_ES: \"n\" }", "/keys"),
            ("keys: { en: \"m\", spanish: \"n\" }", "/keys"),
            ("action: { en: \"v_eject\", es: 3 }", "/action/es"),
            ("steps: { en: [{ keys: \"m\" }], es: [] }", "/steps/es"),
            ("steps: { en: [{ keys: \"m\" }], es: \"n\" }", "/steps/es"),
            ("hold: { en: \"w\", es: 3 }", "/hold/es"),
            ("loop: { keys: { en: \"f\", es: 3 }, every_ms: 50 }", "/loop/keys/es"),
            ("repeat: { keys: { en: \"f\", es: 3 }, every_ms: 50 }", "/repeat/keys/es"),
            (
                "keys: \"m\"\n        long_press: { keys: { en: \"f\", es: 3 } }",
                "/long_press/keys/es",
            ),
            (
                "keys: \"m\"\n        double_tap: { keys: { en: \"f\", es: 3 } }",
                "/double_tap/keys/es",
            ),
            // Inside `languages`, keys are only keys.
            (
                "keys: \"m\"\n        languages: { es: { keys: { en: \"n\" } } }",
                "/languages/es/keys",
            ),
            (
                "keys: \"m\"\n        languages: { es: { action: { en: \"v_eject\" } } }",
                "/languages/es/action",
            ),
            (
                "keys: \"m\"\n        languages: { es: { steps: { en: [{ keys: \"n\" }] } } }",
                "/languages/es/steps",
            ),
            // The keys of a state have no languages.
            (
                "keys: \"m\"\n        show: { source: self.toggle, states: [{ value: on, keys: { en: \"n\", es: \"o\" } }] }",
                "/show/states/0/keys",
            ),
            (
                "keys: \"m\"\n        show: { source: self.toggle, states: [{ value: on, action: { en: \"v_eject\" } }] }",
                "/show/states/0/action",
            ),
            (
                "keys: \"m\"\n        show: { source: self.toggle, states: [{ value: on, steps: { en: [{ keys: \"n\" }] } }] }",
                "/show/states/0/steps",
            ),
        ] {
            let why = button_of(body).err().unwrap_or_else(|| panic!("{body} loads"));
            assert!(
                why.starts_with(&format!(
                    "the template does not satisfy the schema at `/pages/0/components/0{place}`: "
                )),
                "{body}: {why}"
            );
        }
    }

    #[test]
    fn the_schema_says_what_is_wrong_in_a_text_by_language() {
        let at = |body: &str| {
            let refused = load(&with_component(&format!("keys: \"m\"\n        {body}")))
                .err()
                .unwrap_or_else(|| panic!("{body} loads"));
            let (_, rest) = refused
                .split_once("the template does not satisfy the schema at `/pages/0/components/0")
                .unwrap_or_else(|| panic!("{body}: {refused}"));
            rest.split_once('`').unwrap().0.to_string()
        };
        for field in ["label", "sublabel"] {
            for (text, place) in [
                ("{}", ""),
                ("{ en: 3 }", "/en"),
                ("{ en: x, es: { label: y } }", "/es"),
                ("{ en: x, es: null }", "/es"),
                ("{ en: x, Es: y }", ""),
                ("{ en: x, es_ES: y }", ""),
                ("{ en: x, spanish: y }", ""),
                ("[x]", ""),
                ("3", ""),
            ] {
                assert_eq!(
                    at(&format!("{field}: {text}")),
                    format!("/{field}{place}"),
                    "{field}: {text}"
                );
            }
        }
        // Inside `languages`, a text is only a text.
        assert_eq!(
            at("languages: { es: { label: { en: x } } }"),
            "/languages/es/label"
        );
        let name = load(&all_texts(["name: { en: 3 }", "", "", "", "", ""])).unwrap_err();
        assert!(
            name.starts_with("the template does not satisfy the schema at `/pages/0/name/en`: "),
            "{name}"
        );
        let folder = load(&all_texts(["", "", "", "name: {}", "", ""])).unwrap_err();
        assert!(
            folder.starts_with("the template does not satisfy the schema at `/folders/0/name`: "),
            "{folder}"
        );
        let face = load(&all_texts(["", "", "sublabel: { en: 3 }", "", "", ""])).unwrap_err();
        assert!(
            face.starts_with(
                "the template does not satisfy the schema at `/pages/0/components/0/show/states/0/sublabel/en`: "
            ),
            "{face}"
        );
    }

    #[test]
    fn a_name_by_language_beside_it_follows_the_rules_of_a_name() {
        let refused = |name: &str| load(&all_texts([name, "", "", "", "", ""])).unwrap_err();
        assert_eq!(
            refused("name: { en: \"Main\", es: \"Una banda de veinticinco jugadores\" }"),
            "page `main` has an invalid name: it is longer than 24 characters (language `es`)"
        );
        let english = refused("name: { en: \" \", es: \"Principal\" }");
        assert!(
            english.starts_with("page `main` has an invalid name: it is empty"),
            "{english}"
        );
    }

    #[test]
    fn the_languages_of_a_state_give_its_sublabel() {
        let button = button_with(concat!(
            "label: \"CPU\"\n        show:\n          source: system.cpu\n          states:\n",
            "            - { when: { above: 80 }, sublabel: \"Now\", languages: { es: { sublabel: \"Ahora\" }, fr: { label: \"Chaud\", sublabel: \"Fort\" } } }",
        ));
        let entry = |raw: &str| {
            button.show.as_ref().unwrap().faces[0]
                .languages
                .get(&LanguageTag::parse(raw).unwrap())
                .cloned()
        };
        assert_eq!(
            entry("es"),
            Some(FaceEntry {
                label: None,
                sublabel: Some("Ahora".into())
            })
        );
        assert_eq!(entry("fr"), Some(says("Chaud", Some("Fort"))));
    }

    #[test]
    fn a_bad_language_is_refused() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for language in ["Es", "es_ES", "español", "e", "es-es"] {
            let yaml = with_component(&format!(
                "keys: \"m\"\n        languages: {{ \"{language}\": {{ label: \"x\" }} }}"
            ));
            assert_eq!(
                src.load_str(&yaml).unwrap_err().to_string(),
                format!(
                    "`btn` has the language `{language}`; a language is written like `es`, `es-ES` or `zh-Hans`"
                ),
                "{language}"
            );
        }
    }

    fn keys_button(extra: &[&str]) -> String {
        let lines: String = extra
            .iter()
            .map(|line| format!("\n        {line}"))
            .collect();
        with_component(&format!("keys: \"m\"{lines}"))
    }

    #[test]
    fn icon_and_image_together_load() {
        let folder = image_folder("icon-with-image", &[("x.png", png_head(3, 2))]);

        let template = load_in(
            &folder,
            keys_button(&[r#"icon: "lucide:swords""#, r#"image: "x.png""#]),
        )
        .expect("an icon over the image of one button");

        let button = &template.pages()[0].components()[0];
        assert_eq!(
            library_icon(&template, button.visual.icon),
            ("lucide:swords".into(), ImageKind::Svg, true)
        );
        let image = &template.images()[button.visual.image.unwrap().0];
        assert_eq!(file_path(image), "x.png");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_face_with_an_icon_and_an_image_loads() {
        let folder = image_folder("face-icon-with-image", &[("x.png", png_head(3, 2))]);
        let yaml = with_component(
            r#"keys: "m"
        show:
          source: system.cpu
          states:
            - { when: { above: 80 }, icon: "lucide:swords", image: "x.png" }"#,
        );

        let template = load_in(&folder, yaml).expect("an icon over the image of one face");

        let button = &template.pages()[0].components()[0];
        let face = &button.show.as_ref().unwrap().faces[0];
        assert_eq!(
            library_icon(&template, face.icon),
            ("lucide:swords".into(), ImageKind::Svg, true)
        );
        let image = &template.images()[face.image.unwrap().0];
        assert_eq!(file_path(image), "x.png");
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn an_icon_over_256_px_is_rejected() {
        let kib = 1024;
        let folder = image_folder(
            "big-icon",
            &[
                ("ok.png", png_head(256, 256)),
                ("wide.png", png_head(257, 1)),
                ("tall.png", png_head(1, 257)),
                ("full.png", png_of_len(256 * kib)),
                ("heavy.png", png_of_len(256 * kib + 1)),
            ],
        );
        let icon = |path: &str| keys_button(&[&format!("icon: \"{path}\"")]);

        for fits in ["ok.png", "full.png"] {
            let template = load_in(&folder, icon(fits)).unwrap_or_else(|e| panic!("{fits}: {e}"));
            assert_eq!(
                template.pages()[0].components()[0].visual.icon,
                Some(ImageRef(0))
            );
        }
        for (path, err) in [
            (
                "wide.png",
                "`wide.png` is too large for an icon: 257x1 > 256x256",
            ),
            (
                "tall.png",
                "`tall.png` is too large for an icon: 1x257 > 256x256",
            ),
            (
                "heavy.png",
                "`heavy.png` is too large: 262145 bytes > 262144 bytes",
            ),
        ] {
            assert_eq!(load_in(&folder, icon(path)).err().as_deref(), Some(err));
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_file_that_fits_a_button_image_is_too_large_for_an_icon() {
        let folder = image_folder("two-uses", &[("img/a.png", png_head(300, 300))]);
        let button = |id: &str, col: u16, look: &str| {
            format!("      - {{ id: {id}, position: {{ row: 0, col: {col} }}, keys: \"m\", {look}: \"img/a.png\" }}\n")
        };
        let template = |buttons: String| {
            format!(
                "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n{buttons}sidebar: {{ default_side: right, components: [] }}\n"
            )
        };

        // As a button image it fits, on one button or two.
        let images = template(button("one", 0, "image") + &button("two", 1, "image"));
        assert_eq!(load_in(&folder, images).map(|t| t.images().len()), Ok(1));

        // Already read for the image, the same file is no icon.
        let mixed = template(button("one", 0, "image") + &button("two", 1, "icon"));
        assert_eq!(
            load_in(&folder, mixed).err().as_deref(),
            Some("`img/a.png` is too large for an icon: 300x300 > 256x256")
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_button_maps_whether_it_blocks_other_presses() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let written = |extra: &[&str]| {
            let template = src.load_str(&keys_button(extra)).unwrap();
            template.pages()[0].components()[0].block_other_presses
        };
        assert_eq!(written(&["block_other_presses: true"]), Some(true));
        assert_eq!(written(&["block_other_presses: false"]), Some(false));
        assert_eq!(written(&[]), None);
    }

    #[test]
    fn a_button_maps_its_lock_rule() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let written = |extra: &[&str]| {
            let template = src.load_str(&keys_button(extra)).unwrap();
            template.pages()[0].components()[0].disabled_when_locked
        };
        assert_eq!(written(&["disabled_when_locked: true"]), Some(true));
        assert_eq!(written(&["disabled_when_locked: false"]), Some(false));
        assert_eq!(written(&[]), None);
    }

    #[test]
    fn a_template_maps_its_swipe_lock_rule() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let rule = |root: &str| {
            let template = src
                .load_str(&format!("{root}{}", keys_button(&[])))
                .unwrap();
            template.swipe_lock_rule()
        };
        assert_eq!(
            rule("swipe_disabled_when_locked: false\n"),
            LockRule::Allows
        );
        assert_eq!(rule("swipe_disabled_when_locked: true\n"), LockRule::Blocks);
        assert_eq!(rule(""), LockRule::Blocks);
    }

    /// The quit button on a page, with `extra` lines.
    fn quit_button(extra: &str) -> String {
        with_component(&format!("action: \"app.quit\"\n        {extra}"))
    }

    /// What each line of a button's look gives it: its icon, its image, whether its name is hidden, its
    /// tone and its own colour of the background.
    type Dress = (Option<ImageRef>, Option<ImageRef>, bool, Option<Tone>, bool);

    fn dress_of(button: &Component) -> Dress {
        let visual = &button.visual;
        let is_black = |value: &TokenValue| value.to_string() == "#000000";
        let own = button.style.get("color.button.background.rest");
        (
            visual.icon,
            visual.image,
            visual.hide_label,
            button.tone,
            own.is_some_and(is_black),
        )
    }

    /// Each line of a look, with what it gives.
    fn dresses() -> [(&'static str, Dress); 5] {
        let picture = Some(ImageRef(0));
        [
            (r#"icon: "x.png""#, (picture, None, false, None, false)),
            (r#"image: "x.png""#, (None, picture, false, None, false)),
            (
                r##"style: { color.button.background.rest: "#000000" }"##,
                (None, None, false, None, true),
            ),
            ("hide_label: true", (None, None, true, None, false)),
            (
                "tone: danger",
                (None, None, false, Some(Tone::Danger), false),
            ),
        ]
    }

    #[test]
    fn quit_takes_icon_image_style_tone_and_hide_label() {
        let folder = image_folder("quit", &[("x.png", png_head(3, 2))]);
        // A plain quit button loads.
        assert!(load_in(&folder, quit_button(r#"label: "Quit""#)).is_ok());

        for (extra, wanted) in dresses() {
            let on_page =
                load_in(&folder, quit_button(extra)).unwrap_or_else(|why| panic!("{extra}: {why}"));
            let quit = &on_page.pages()[0].components()[0];
            assert_eq!(dress_of(quit), wanted, "{extra}");
            let in_sidebar = with_sidebar_lock(extra)
                .replace("action: \"app.toggle_lock\"", "action: \"app.quit\"");
            let in_sidebar =
                load_in(&folder, in_sidebar).unwrap_or_else(|why| panic!("{extra}: {why}"));
            let quit = &in_sidebar.sidebar().components[0];
            assert_eq!(quit.action, Some(Action::App(AppAction::Quit)));
            assert_eq!(dress_of(quit), wanted, "{extra}");
        }

        // A second text, on a page.
        let told = load_in(&folder, quit_button(r#"sublabel: "Bye""#)).unwrap();
        let quit = &told.pages()[0].components()[0];
        assert_eq!(quit.visual.sublabel.as_deref(), Some("Bye"));
        let _ = std::fs::remove_dir_all(folder);
    }

    /// `VALID` with the lock button of its sidebar carrying `extra`.
    fn with_sidebar_lock(extra: &str) -> String {
        VALID.replace(
            "      action: \"app.toggle_lock\"\n",
            &format!("      action: \"app.toggle_lock\"\n      {extra}\n"),
        )
    }

    #[test]
    fn the_sidebar_takes_image() {
        let folder = image_folder("sidebar", &[("x.png", png_head(3, 2))]);

        // An icon alone, with its label hidden, is fine in the sidebar.
        let icon = with_sidebar_lock("icon: \"x.png\"\n      hide_label: true");
        let template = load_in(&folder, icon).unwrap();
        let lock = &template.sidebar().components[0].visual;
        assert_eq!(lock.icon, Some(ImageRef(0)));
        assert!(lock.hide_label);

        let image = load_in(&folder, with_sidebar_lock("image: \"x.png\"")).unwrap();
        let lock = &image.sidebar().components[0].visual;
        assert_eq!(lock.image, Some(ImageRef(0)));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_sidebar_takes_style_and_tone() {
        let folder = image_folder("sidebar-style", &[("x.png", png_head(3, 2))]);
        for (extra, wanted) in dresses() {
            let template = load_in(&folder, with_sidebar_lock(extra))
                .unwrap_or_else(|why| panic!("{extra}: {why}"));
            assert_eq!(
                dress_of(&template.sidebar().components[0]),
                wanted,
                "{extra}"
            );
        }
        // A second text still does not go there.
        assert_eq!(
            load_in(&folder, with_sidebar_lock(r#"sublabel: "Panel""#))
                .err()
                .as_deref(),
            Some("`lock` is in the sidebar, which does not allow `sublabel`")
        );
        let _ = std::fs::remove_dir_all(folder);
    }

    // --- Page backgrounds ---

    /// A template with one button per page: `root` is the default background,
    /// `own[i]` the background of page `i`, and `extra` goes on every button.
    fn with_backgrounds(root: Option<&str>, own: &[Option<&str>], extra: &str) -> String {
        let background = |path: &str| format!("background: {{ image: \"{path}\" }}");
        let pages: String = own
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let id = if i == 0 { "main".to_string() } else { format!("page_{}", i + 1) };
                let first = path.map(|p| background(p) + "\n    ").unwrap_or_default();
                format!(
                    "  - id: {id}\n    {first}components:\n      - {{ id: b{i}, position: {{ row: 0, col: 0 }}, keys: \"m\"{extra} }}\n"
                )
            })
            .collect();
        let root = root.map(|p| background(p) + "\n").unwrap_or_default();
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\n{root}pages:\n{pages}sidebar: {{ default_side: right, components: [] }}\n"
        )
    }

    /// The root view of the page `index` of [`with_backgrounds`]: `main`,
    /// then `page_2`, `page_3`…
    fn root_view(index: usize) -> ViewKey {
        let id = if index == 0 {
            "main".to_string()
        } else {
            format!("page_{}", index + 1)
        };
        ViewKey::root(PageId::declared(&id).unwrap())
    }

    /// The path of the background the page `index` of [`with_backgrounds`]
    /// shows, if any.
    fn background_of(template: &Template, index: usize) -> Option<&str> {
        template
            .page_background(&root_view(index))
            .map(|image| file_path(&template.images()[image.0]))
    }

    #[test]
    fn a_background_over_its_limits_is_rejected() {
        let mib = 1024 * 1024;
        let folder = image_folder(
            "big-background",
            &[
                ("ok.png", png_head(2048, 2048)),
                ("wide.png", png_head(2049, 1)),
                ("tall.png", png_head(1, 2049)),
                ("full.png", png_of_len(4 * mib)),
                ("heavy.png", png_of_len(4 * mib + 1)),
            ],
        );

        // Too large for a button image, but not for a background.
        for fits in ["ok.png", "full.png"] {
            let template = load_in(&folder, with_backgrounds(Some(fits), &[None], ""))
                .unwrap_or_else(|e| panic!("{fits}: {e}"));
            assert_eq!(background_of(&template, 0), Some(fits));
        }
        for (path, err) in [
            (
                "wide.png",
                "`wide.png` is too large for a background: 2049x1 > 2048x2048",
            ),
            (
                "tall.png",
                "`tall.png` is too large for a background: 1x2049 > 2048x2048",
            ),
            (
                "heavy.png",
                "`heavy.png` is too large: 4194305 bytes > 4194304 bytes",
            ),
        ] {
            // At the root and on a page alike.
            let at_root = with_backgrounds(Some(path), &[None], "");
            let on_page = with_backgrounds(None, &[Some(path)], "");
            for yaml in [at_root, on_page] {
                assert_eq!(load_in(&folder, yaml).err().as_deref(), Some(err));
            }
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_page_background_wins_over_the_default() {
        let folder = image_folder(
            "own-background",
            &[
                ("root.png", png_head(4, 4)),
                ("img/own.png", png_head(5, 5)),
            ],
        );

        let yaml = with_backgrounds(Some("root.png"), &[None, Some("img/own.png"), None], "");
        let template = load_in(&folder, yaml).unwrap();

        assert_eq!(background_of(&template, 1), Some("img/own.png"));
        // Only for its page: the others keep the default.
        assert_eq!(background_of(&template, 0), Some("root.png"));
        assert_eq!(background_of(&template, 2), Some("root.png"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn pages_without_their_own_background_take_the_default() {
        let folder = image_folder(
            "default-background",
            &[("root.png", png_head(4, 4)), ("own.png", png_head(5, 5))],
        );

        let shared = load_in(
            &folder,
            with_backgrounds(Some("root.png"), &[None, None], ""),
        )
        .unwrap();
        assert_eq!(background_of(&shared, 0), Some("root.png"));
        assert_eq!(background_of(&shared, 1), Some("root.png"));
        assert_eq!(shared.images().len(), 1);
        // Past the last page there is no page, and no background.
        assert_eq!(shared.page_background(&root_view(2)), None);

        // With no default, a page without its own has none.
        let no_default = load_in(
            &folder,
            with_backgrounds(None, &[Some("own.png"), None], ""),
        )
        .unwrap();
        assert_eq!(background_of(&no_default, 0), Some("own.png"));
        assert_eq!(no_default.page_background(&root_view(1)), None);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// [`with_backgrounds`] with `panel` as its panel background, written
    /// before every other background so the order it is read in is not the
    /// order it is written in.
    fn with_panel_background(panel: &str, root: Option<&str>, own: &[Option<&str>]) -> String {
        with_backgrounds(root, own, "").replacen(
            "author: dev }\n",
            &format!("author: dev }}\npanel_background: {{ image: \"{panel}\" }}\n"),
            1,
        )
    }

    /// The path of the panel background of `template`, if any.
    fn panel_background_of(template: &Template) -> Option<&str> {
        template
            .panel_background()
            .map(|image| file_path(&template.images()[image.0]))
    }

    #[test]
    fn the_panel_background_is_read_with_the_limits_of_a_background() {
        let folder = image_folder(
            "panel-background-limits",
            &[
                ("ok.png", png_head(2048, 2048)),
                ("wide.png", png_head(2049, 1)),
            ],
        );

        // Too large for a button image, but not for a background.
        let fits = load_in(&folder, with_panel_background("ok.png", None, &[None])).unwrap();
        assert_eq!(panel_background_of(&fits), Some("ok.png"));

        let err = "`wide.png` is too large for a background: 2049x1 > 2048x2048";
        let as_panel = with_panel_background("wide.png", None, &[None]);
        let as_page = with_backgrounds(Some("wide.png"), &[None], "");
        for yaml in [as_panel, as_page] {
            assert_eq!(load_in(&folder, yaml).err().as_deref(), Some(err));
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_panel_background_and_a_page_background_can_live_together() {
        let folder = image_folder(
            "panel-and-page-background",
            &[("panel.png", png_head(4, 4)), ("own.png", png_head(5, 5))],
        );

        let yaml = with_panel_background("panel.png", None, &[Some("own.png"), None]);
        let template = load_in(&folder, yaml).unwrap();

        assert_eq!(panel_background_of(&template), Some("panel.png"));
        // The pages keep what they wrote: the panel's is no page background.
        assert_eq!(background_of(&template, 0), Some("own.png"));
        assert_eq!(background_of(&template, 1), None);
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_panel_background_is_numbered_after_the_default_background() {
        let folder = image_folder(
            "panel-background-order",
            &[("panel.png", png_head(4, 4)), ("root.png", png_head(5, 5))],
        );

        let yaml = with_panel_background("panel.png", Some("root.png"), &[None]);
        let template = load_in(&folder, yaml).unwrap();

        assert_eq!(template.page_background(&root_view(0)), Some(ImageRef(0)));
        assert_eq!(template.panel_background(), Some(ImageRef(1)));
        assert_eq!(panel_background_of(&template), Some("panel.png"));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_same_file_meets_the_limits_of_each_use() {
        let folder = image_folder(
            "background-and-image",
            &[("img/big.png", png_head(1500, 1500))],
        );
        const TOO_LARGE: &str =
            "`img/big.png` is too large for a button image: 1500x1500 > 1024x1024";
        let image = r#", image: "img/big.png""#;

        // As a background it fits, at the root and on a page, as one image.
        let backgrounds = with_backgrounds(Some("img/big.png"), &[Some("img/big.png")], "");
        let template = load_in(&folder, backgrounds).unwrap();
        assert_eq!(template.images().len(), 1);
        assert_eq!(template.page_background(&root_view(0)), Some(ImageRef(0)));

        // Already read for the background, the same file is no button image…
        for yaml in [
            with_backgrounds(Some("img/big.png"), &[None], image),
            with_backgrounds(None, &[Some("img/big.png")], image),
        ] {
            assert_eq!(load_in(&folder, yaml).err().as_deref(), Some(TOO_LARGE));
        }
        // …nor alone.
        let alone = with_backgrounds(None, &[None], image);
        assert_eq!(load_in(&folder, alone).err().as_deref(), Some(TOO_LARGE));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_text_icon_no_longer_loads() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let err = src
            .load_str(&keys_button(&[r#"icon: "texto""#]))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "`texto` is not a valid image path: it must end in `.png`, `.webp`, `.jpg`, `.jpeg`, `.gif` or `.svg`, in lower case"
        );
    }

    // --- A button's own style ---

    /// A page of two key buttons over a template theme that sets
    /// `color.button.background.rest`: `styled`, with `style` holding `entries`,
    /// and its neighbour `plain`, without one.
    fn with_style(entries: &[&str]) -> String {
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n      - {{ id: styled, position: {{ row: 0, col: 0 }}, keys: \"m\", style: {{ {} }} }}\n      - {{ id: plain, position: {{ row: 0, col: 1 }}, keys: \"m\" }}\nsidebar: {{ default_side: right, components: [] }}\ntheme:\n  color.button.background.rest: \"#1e1e2e\"\n",
            entries.join(", ")
        )
    }

    fn style_rejection(entries: &[&str]) -> String {
        let src = FsTemplateSource::new(catalog()).unwrap();
        src.load_str(&with_style(entries)).unwrap_err().to_string()
    }

    #[test]
    fn resolve_partial_returns_only_the_given_tokens() {
        let tokens = embedded_catalog().unwrap();
        assert_eq!(tokens.specs().len(), 131);
        let style = tokens
            .resolve_partial(vec![(BUTTON_BACKGROUND.into(), colour(122, 31, 43))])
            .unwrap();
        assert_eq!(style.get(BUTTON_BACKGROUND), Some(&colour(122, 31, 43)));
        // The other 130 tokens are left out, not filled with their defaults.
        let left_out: Vec<&str> = tokens
            .specs()
            .iter()
            .map(|spec| spec.path.as_str())
            .filter(|path| style.get(path).is_none())
            .collect();
        assert_eq!(left_out.len(), 130, "{left_out:?}");
        assert_eq!(style.iter().count(), 1);

        // Through the loader: the button carries the four colours it gives,
        // its icon and its sublabel following its text, and nothing else;
        // the template's theme stays, and the neighbour has no style.
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_style(&[
                r##"color.button.text.rest: "#FFFFFF""##,
                r##"color.button.background.rest: "#7a1f2b""##,
                r##"color.button.border: "#f2c14e""##,
                r##"color.button.background.pressed: "#9b2c3a""##,
            ]))
            .unwrap();
        let [styled, plain] = template.pages()[0].components() else {
            panic!("two buttons");
        };
        let mut tokens: Vec<(&str, String)> = styled
            .style
            .iter()
            .map(|(path, value)| (path.as_str(), value.to_string()))
            .collect();
        tokens.sort();
        assert_eq!(
            tokens,
            vec![
                ("color.button.background.pressed", "#9b2c3a".to_string()),
                ("color.button.background.rest", "#7a1f2b".to_string()),
                ("color.button.border", "#f2c14e".to_string()),
                ("color.button.icon.rest", "#ffffff".to_string()),
                ("color.button.secondary.text.rest", "#ffffff".to_string()),
                ("color.button.text.rest", "#ffffff".to_string()),
            ]
        );
        assert!(plain.style.is_empty(), "{:?}", plain.style);
        assert_eq!(
            template.theme().get(BUTTON_BACKGROUND),
            Some(&colour(30, 30, 46))
        );
    }

    #[test]
    fn a_button_style_may_be_translucent() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_component(
                r##"keys: "m"
        label: "CPU {value}%"
        style: { color.button.background.rest: "#262a3b80" }
        show:
          source: system.cpu
          states:
            - when: { above: 80 }
              style: { color.button.background.rest: "#7a1f2b40" }"##,
            ))
            .map_err(|e| e.to_string())
            .unwrap();
        let button = &template.pages()[0].components()[0];
        let background =
            |style: &ThemeOverrides| style.get(BUTTON_BACKGROUND).map(ToString::to_string);
        assert_eq!(background(&button.style).as_deref(), Some("#262a3b80"));
        let faces = &button.show.as_ref().unwrap().faces;
        assert_eq!(background(&faces[0].style).as_deref(), Some("#7a1f2b40"));
    }

    #[test]
    fn a_button_style_may_change_its_icon_colour() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_style(&[r##"color.button.icon.rest: "#e0b05c""##]))
            .map_err(|e| e.to_string())
            .unwrap();
        let styled = &template.pages()[0].components()[0];
        assert_eq!(
            styled.style.get(BUTTON_ICON).map(ToString::to_string),
            Some("#e0b05c".to_string())
        );
        // An icon is never translucent: it would blur into its key.
        assert_eq!(
            style_rejection(&[r##"color.button.icon.rest: "#e0b05c80""##]),
            format!(
                "invalid style on `styled`: {}",
                TemplateInvalid::from(InvalidCode::TokenMustBeOpaque {
                    token: BUTTON_ICON.into(),
                    reason: plinth_domain::theme::OpaqueReason::TextOrIcon,
                })
            )
        );
    }

    #[test]
    fn a_style_may_set_the_chip() {
        // Five segments, past the four of every other token of a `style`.
        let src = FsTemplateSource::new(catalog()).unwrap();
        let chip = src
            .load_str(&with_style(&[
                r##"color.button.chip.background.rest: "#7fe6a838""##,
            ]))
            .map_err(|e| e.to_string())
            .map(|template| {
                template.pages()[0].components()[0]
                    .style
                    .get("color.button.chip.background.rest")
                    .map(ToString::to_string)
            });
        assert_eq!(chip, Ok(Some("#7fe6a838".to_string())));
        // With the other seven, eight in all, the schema still takes it.
        let all = src.load_str(&with_style(&[
            r##"color.button.background.rest: "#7a1f2b""##,
            r##"color.button.text.rest: "#ffffff""##,
            r##"color.button.border: "#d08770""##,
            r##"color.button.background.pressed: "#9a2f3b""##,
            r##"color.button.icon.rest: "#f2c14e""##,
            r##"color.button.halo.rest: "#f2c14e80""##,
            r##"color.button.shadow: "#00000073""##,
            r##"color.button.chip.background.rest: "#f2c14e33""##,
        ]));
        assert_eq!(all.map(|_| ()).map_err(|e| e.to_string()), Ok(()));
    }

    #[test]
    fn a_style_with_only_the_text_colour_also_gives_the_icon() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src
            .load_str(&with_style(&[r##"color.button.text.rest: "#ff0000""##]))
            .map_err(|e| e.to_string())
            .unwrap();
        let [styled, plain] = template.pages()[0].components() else {
            panic!("two buttons");
        };
        let colour_of = |token: &str| styled.style.get(token).map(ToString::to_string);
        assert_eq!(colour_of(BUTTON_TEXT).as_deref(), Some("#ff0000"));
        assert_eq!(colour_of(BUTTON_ICON).as_deref(), Some("#ff0000"));
        // The neighbour, with no style, keeps the theme's icon.
        assert!(plain.style.is_empty(), "{:?}", plain.style);
    }

    #[test]
    fn a_style_outside_the_eight_tokens_is_rejected() {
        let not_allowed = |token: &str| {
            format!(
                "invalid style on `styled`: theme token `{token}` cannot be set on one button; its `style` only takes `color.button.background.rest`, `color.button.text.rest`, `color.button.border`, `color.button.background.pressed`, `color.button.icon.rest`, `color.button.halo.rest`, `color.button.shadow` and `color.button.chip.background.rest`"
            )
        };
        // A size a theme may change, with a value in its range.
        assert_eq!(
            style_rejection(&[r#"size.button.min: "64px""#]),
            not_allowed("size.button.min")
        );
        // A colour of a button, but not one of the eight.
        assert_eq!(
            style_rejection(&[r##"color.button.background.toggled: "#000000""##]),
            not_allowed("color.button.background.toggled")
        );
        // The toggled chip is the theme's alone.
        assert_eq!(
            style_rejection(&[r##"color.button.chip.background.toggled: "#000000""##]),
            not_allowed("color.button.chip.background.toggled")
        );
        // A fixed token is refused as fixed, like in the theme.
        assert_eq!(
            style_rejection(&[r##"color.quit.background: "#000000""##]),
            "invalid style on `styled`: theme token `color.quit.background` is fixed and cannot be changed by a template"
        );
        // An empty style says nothing, so the schema refuses it.
        let err = style_rejection(&[]);
        assert!(
            err.contains("does not satisfy the schema at `/pages/0/components/0/style`"),
            "{err}"
        );
    }

    #[test]
    fn a_style_out_of_range_is_rejected_like_the_theme() {
        let in_style = style_rejection(&[r#"size.button.min: "40px""#]);
        let in_theme = theme_rejection(&[r#"size.button.min: "40px""#]);
        assert_eq!(
            in_style,
            "invalid style on `styled`: theme token `size.button.min`: 40px is outside the allowed range 44px to 96px"
        );
        assert_eq!(
            in_style.strip_prefix("invalid style on `styled`: "),
            in_theme.strip_prefix("invalid theme: ")
        );
        // The other checks of the theme, the same way.
        for entry in [
            r##"color.button.nope: "#000000""##,
            r#"color.button.text.rest: "72px""#,
            r##"color.button.text.rest: "#fff""##,
        ] {
            let in_style = style_rejection(&[entry]);
            let in_theme = theme_rejection(&[entry]);
            assert_eq!(
                in_style.strip_prefix("invalid style on `styled`: "),
                in_theme.strip_prefix("invalid theme: "),
                "{entry}"
            );
        }
        // Its shape is the theme's too: no CSS reaches it.
        let err = style_rejection(&[r#"color.button.text.rest: "url(x)""#]);
        assert!(
            err.contains(
                "does not satisfy the schema at `/pages/0/components/0/style/color.button.text.rest`"
            ),
            "{err}"
        );
        let err = style_rejection(&[
            r##"color.button.text.rest: "#000000""##,
            r##"color.button.background.rest: "#000000""##,
            r##"color.button.border: "#000000""##,
            r##"color.button.background.pressed: "#000000""##,
            r##"color.button.icon.rest: "#000000""##,
            r##"color.button.halo.rest: "#000000""##,
            r##"color.button.shadow: "#000000""##,
            r##"color.button.chip.background.rest: "#000000""##,
            r##"color.button.text.toggled: "#000000""##,
        ]);
        assert!(
            err.contains("does not satisfy the schema at `/pages/0/components/0/style`"),
            "{err}"
        );
    }

    // --- Buttons over several cells ---

    /// A one-page template with `a` at (0, 0) and `b` at (0, 2), each with
    /// `a_extra` / `b_extra` inside its `position`.
    fn with_positions(a_extra: &str, b_extra: &str) -> String {
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\npages:\n  - id: main\n    components:\n      - {{ id: a, position: {{ row: 0, col: 0{a_extra} }}, keys: \"m\" }}\n      - {{ id: b, position: {{ row: 0, col: 2{b_extra} }}, keys: \"m\" }}\nsidebar: {{ default_side: right, components: [] }}\n"
        )
    }

    #[test]
    fn spans_on_a_page_load_within_their_range() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let spans = |template: &Template| -> Vec<(u16, u16)> {
            template.pages()[0]
                .components()
                .iter()
                .map(|c| (c.position.row_span, c.position.col_span))
                .collect()
        };

        // No span is one cell.
        let plain = src.load_str(&with_positions("", "")).unwrap();
        assert_eq!(spans(&plain), vec![(1, 1), (1, 1)]);
        // A span has no largest value in the format: 5 rows and, from
        // column 2, 11 columns load; whether the page fits the panel is
        // checked against the panel, not here.
        let large = src
            .load_str(&with_positions(
                ", row_span: 2, col_span: 2",
                ", row_span: 5, col_span: 11",
            ))
            .unwrap();
        assert_eq!(spans(&large), vec![(2, 2), (5, 11)]);

        for (extra, at) in [
            (", row_span: 0", "row_span"),
            (", col_span: 0", "col_span"),
            (", row_span: \"2\"", "row_span"),
        ] {
            let err = src
                .load_str(&with_positions("", extra))
                .unwrap_err()
                .to_string();
            assert!(
                err.contains(&format!(
                    "does not satisfy the schema at `/pages/0/components/1/position/{at}`"
                )),
                "{extra}: {err}"
            );
        }

        // Three columns from column 0 reach `b` at column 2.
        assert_eq!(
            src.load_str(&with_positions(", col_span: 3", ""))
                .err()
                .map(|e| e.to_string())
                .as_deref(),
            Some("components `a` and `b` share a cell on page main")
        );
        assert!(src.load_str(&with_positions(", col_span: 2", "")).is_ok());
    }

    /// A root page of one button and a folder `raid` of one page of one
    /// button, opened from the sidebar; `top`, `root` and `folder` go
    /// before `pages`, the root page's `components` and the folder page's.
    fn with_grids(top: &str, root: &str, folder: &str) -> String {
        format!(
            "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\n{top}pages:\n  - id: main\n    {root}components:\n      - {{ id: a, position: {{ row: 0, col: 0 }}, keys: \"m\" }}\nfolders:\n  - id: raid\n    pages:\n      - id: main\n        {folder}components:\n          - {{ id: back, position: {{ row: 0, col: 0 }}, action: \"app.back\" }}\nsidebar:\n  default_side: right\n  components:\n    - {{ id: open, position: {{ row: 0, col: 0 }}, action: \"app.open_folder:raid\" }}\n"
        )
    }

    #[test]
    fn a_grid_is_the_least_each_page_spans() {
        use plinth_domain::GridSize;
        let src = FsTemplateSource::new(catalog()).unwrap();
        let grids = |top: &str, root: &str, folder: &str| -> (GridSize, GridSize) {
            let template = src.load_str(&with_grids(top, root, folder)).unwrap();
            (
                template.pages()[0].grid_size(),
                template.folders()[0].pages()[0].grid_size(),
            )
        };
        let size = |rows, cols| GridSize { rows, cols };
        let top = "grid: { rows: 2, cols: 5 }\n";
        let own = "grid: { rows: 1, cols: 3 }\n    ";
        let own_in_folder = "grid: { rows: 1, cols: 3 }\n        ";

        // Without `grid`, each page spans its one button, as before.
        assert_eq!(grids("", "", ""), (size(1, 1), size(1, 1)));
        // The template's grid holds for the root's pages and the folders'.
        assert_eq!(grids(top, "", ""), (size(2, 5), size(2, 5)));
        // A page's own grid replaces the template's, in a folder too.
        assert_eq!(grids(top, own, own_in_folder), (size(1, 3), size(1, 3)));
        assert_eq!(grids(top, own, ""), (size(1, 3), size(2, 5)));
        assert_eq!(grids("", "", own_in_folder), (size(1, 1), size(1, 3)));
        // A grid has no largest value in the format, only the panel it has
        // to fit: past 4 rows or 10 columns it loads too.
        assert_eq!(
            grids("grid: { rows: 4, cols: 10 }\n", "", ""),
            (size(4, 10), size(4, 10))
        );
        assert_eq!(
            grids("grid: { rows: 5, cols: 5 }\n", "", ""),
            (size(5, 5), size(5, 5))
        );
        assert_eq!(
            grids("", "grid: { rows: 2, cols: 11 }\n    ", ""),
            (size(2, 11), size(1, 1))
        );
        assert_eq!(
            grids("grid: { rows: 1, cols: 1 }\n", "", ""),
            (size(1, 1), size(1, 1))
        );
    }

    #[test]
    fn a_grid_out_of_its_range_is_rejected_by_the_schema() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for (grid, at) in [
            ("{ rows: 0, cols: 5 }", "/rows"),
            ("{ rows: 2, cols: 0 }", "/cols"),
            ("{ rows: 2 }", ""),
            ("{ rows: 2, cols: 5, gap: 1 }", ""),
        ] {
            let top = src
                .load_str(&with_grids(&format!("grid: {grid}\n"), "", ""))
                .unwrap_err()
                .to_string();
            assert!(
                top.contains(&format!("does not satisfy the schema at `/grid{at}`")),
                "{grid}: {top}"
            );
            let page = src
                .load_str(&with_grids("", &format!("grid: {grid}\n    "), ""))
                .unwrap_err()
                .to_string();
            assert!(
                page.contains(&format!(
                    "does not satisfy the schema at `/pages/0/grid{at}`"
                )),
                "{grid}: {page}"
            );
        }
    }

    #[test]
    fn a_6_by_24_grid_fits_a_wide_touch_screen() {
        use plinth_domain::{GridSize, PanelSize};
        // A 1920×480 touch screen with `Small` keys, the default theme:
        // 6 rows are 6·64 + 5·8 + 2·8 = 440px of 480, and 24 columns are
        // 24·64 + 23·8 + 2·8 = 1736px of 1920 − 128.
        const TOUCH: PanelSize = PanelSize {
            width: 1920,
            height: 480,
        };
        let src = FsTemplateSource::new(catalog()).unwrap();
        let wide = |rows: u16, row_span: u16| {
            src.load_str(&format!(
                "schema_version: \"1\"\nmetadata: {{ game: WoW, version: \"1\", author: dev }}\ngrid: {{ rows: {rows}, cols: 24 }}\npages:\n  - id: main\n    components:\n      - {{ id: all, position: {{ row: 0, col: 0, row_span: {row_span}, col_span: 24 }}, keys: \"m\" }}\nsidebar: {{ default_side: right, components: [] }}\n"
            ))
            .map_err(|e| e.to_string())
        };
        let fit = |rows: u16, row_span: u16| {
            wide(rows, row_span).and_then(|template| {
                template
                    .check_fit_keys(TOUCH, 64)
                    .map_err(|e| e.to_string())?;
                Ok(template.pages()[0].grid_size())
            })
        };

        assert_eq!(fit(6, 6), Ok(GridSize { rows: 6, cols: 24 }));
        // One row more, by the grid or by the button, does not fit: the
        // same refusal as any page too tall.
        let too_tall = Err(
            "the theme does not fit the panel: page grid height needs 512px but only 480px are available"
                .to_string(),
        );
        assert_eq!(fit(7, 6), too_tall);
        assert_eq!(fit(6, 7), too_tall);
    }

    #[test]
    fn a_span_in_the_sidebar_is_rejected_even_if_it_is_1() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let lock = |position: &str| {
            VALID.replace(
                "    - id: lock\n      position: { row: 0, col: 0 }\n",
                &format!("    - id: lock\n      position: {{ row: 0, col: 0{position} }}\n"),
            )
        };
        assert!(src.load_str(&lock("")).is_ok());
        for (position, field) in [
            (", row_span: 1", "row_span"),
            (", col_span: 1", "col_span"),
            (", row_span: 2", "row_span"),
            (", col_span: 1, row_span: 1", "row_span"),
        ] {
            assert_eq!(
                src.load_str(&lock(position)).err().map(|e| e.to_string()),
                Some(format!(
                    "`lock` is in the sidebar, which does not allow `{field}`"
                )),
                "{position}"
            );
        }
    }

    // --- Effects from the catalogue ---

    #[test]
    fn effects_default_to_slide_and_lighten() {
        let slide_and_lighten = Effects {
            page_transition: PageTransition::Slide,
            press: PressEffect::Lighten,
            long_press: plinth_domain::LongPressEffect::Fill,
            hold: plinth_domain::HoldEffect::Glow,
            loop_effect: plinth_domain::template::LoopEffect::Pulse,
        };
        assert_eq!(Effects::default(), slide_and_lighten);
        let src = FsTemplateSource::new(catalog()).unwrap();
        // Without `effects`, and with an empty one.
        assert_eq!(src.load_str(VALID).unwrap().effects(), slide_and_lighten);
        let empty = format!("{VALID}effects: {{}}\n");
        assert_eq!(src.load_str(&empty).unwrap().effects(), slide_and_lighten);
    }

    #[test]
    fn effects_reads_every_catalogue_value() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let effects = |block: &str| {
            src.load_str(&format!("{VALID}effects: {{ {block} }}\n"))
                .map(|template| template.effects())
                .map_err(|e| e.to_string())
        };
        use PageTransition as T;
        use PressEffect as P;
        for (block, page_transition, press) in [
            ("page_transition: slide", T::Slide, P::Lighten),
            ("page_transition: fade", T::Fade, P::Lighten),
            ("page_transition: none", T::None, P::Lighten),
            ("press: lighten", T::Slide, P::Lighten),
            ("press: sink", T::Slide, P::Sink),
            ("press: none", T::Slide, P::None),
            ("page_transition: fade, press: sink", T::Fade, P::Sink),
            ("press: none, page_transition: none", T::None, P::None),
        ] {
            assert_eq!(
                effects(block),
                Ok(Effects {
                    page_transition,
                    press,
                    long_press: plinth_domain::LongPressEffect::Fill,
                    hold: plinth_domain::HoldEffect::Glow,
                    loop_effect: plinth_domain::template::LoopEffect::Pulse,
                }),
                "{block}"
            );
        }
        // Nothing outside the catalogue: no other name, no other field.
        for (block, path) in [
            ("page_transition: zoom", "/effects/page_transition"),
            ("press: fade", "/effects/press"),
            ("press: Sink", "/effects/press"),
            ("page_transition: true", "/effects/page_transition"),
            ("duration: 100", "/effects"),
        ] {
            let error = effects(block).unwrap_err();
            assert!(
                error.starts_with(&format!(
                    "the template does not satisfy the schema at `{path}`"
                )),
                "{block}: {error}"
            );
        }
    }

    #[test]
    fn maps_the_long_press_effect() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let long_press = |block: &str| {
            src.load_str(&format!("{VALID}effects: {{ {block} }}\n"))
                .map(|template| template.effects().long_press)
                .map_err(|e| e.to_string())
        };
        use plinth_domain::LongPressEffect as L;
        for (block, effect) in [
            ("long_press: fill", L::Fill),
            ("long_press: pulse", L::Pulse),
            ("long_press: none", L::None),
            ("press: sink", L::Fill),
        ] {
            assert_eq!(long_press(block), Ok(effect), "{block}");
        }
        // The other effects keep theirs.
        let both = src
            .load_str(&format!(
                "{VALID}effects: {{ page_transition: fade, long_press: none }}\n"
            ))
            .unwrap()
            .effects();
        assert_eq!(both.page_transition, PageTransition::Fade);
        assert_eq!(both.press, PressEffect::Lighten);
        // Nothing outside the catalogue.
        for block in ["long_press: rise", "long_press: Fill", "long_press: 1"] {
            let error = long_press(block).unwrap_err();
            assert!(
                error.starts_with(
                    "the template does not satisfy the schema at `/effects/long_press`"
                ),
                "{block}: {error}"
            );
        }
    }

    #[test]
    fn maps_stop_on_key() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let button = |body: &str| {
            src.load_str(&with_component(body))
                .map(|template| template.pages()[0].components()[0].clone())
                .map_err(|e| e.to_string())
        };

        let written = |body: &str| button(body).unwrap().stop_on_key;
        assert_eq!(
            written("hold: \"w\"\n        stop_on_key: false"),
            Some(false)
        );
        assert_eq!(
            written("hold: \"w\"\n        stop_on_key: true"),
            Some(true)
        );
        assert_eq!(written(r#"hold: "w""#), None);
        // With the hold on a gesture too.
        assert_eq!(
            written("keys: \"m\"\n        long_press: { hold: \"w\" }\n        stop_on_key: false"),
            Some(false)
        );
        // Without a hold, the builder refuses it with its message.
        assert_eq!(
            button("keys: \"m\"\n        stop_on_key: false").unwrap_err(),
            "`btn` has `stop_on_key` but does not hold a key"
        );
        // It is the button's: not a gesture's.
        assert!(
            button("keys: \"m\"\n        long_press: { hold: \"w\", stop_on_key: false }").is_err()
        );
    }

    #[test]
    fn maps_the_hold_effect() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let hold = |block: &str| {
            src.load_str(&format!("{VALID}effects: {{ {block} }}\n"))
                .map(|template| template.effects().hold)
                .map_err(|e| e.to_string())
        };
        use plinth_domain::HoldEffect as H;
        for (block, effect) in [
            ("hold: glow", H::Glow),
            ("hold: none", H::None),
            ("press: sink", H::Glow),
        ] {
            assert_eq!(hold(block), Ok(effect), "{block}");
        }
        // Without `effects`, the glow.
        assert_eq!(src.load_str(VALID).unwrap().effects().hold, H::Glow);
        // The other effects keep theirs.
        let both = src
            .load_str(&format!(
                "{VALID}effects: {{ long_press: none, hold: none }}\n"
            ))
            .unwrap()
            .effects();
        assert_eq!(both.long_press, plinth_domain::LongPressEffect::None);
        assert_eq!(both.press, PressEffect::Lighten);
        // Nothing outside the catalogue.
        for block in ["hold: pulse", "hold: Glow", "hold: true"] {
            let error = hold(block).unwrap_err();
            assert!(
                error.starts_with("the template does not satisfy the schema at `/effects/hold`"),
                "{block}: {error}"
            );
        }
    }

    #[test]
    fn maps_the_loop_effect() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let looped = |block: &str| {
            src.load_str(&format!("{VALID}effects: {{ {block} }}\n"))
                .map(|template| template.effects().loop_effect)
                .map_err(|e| e.to_string())
        };
        use plinth_domain::template::LoopEffect as L;
        for (block, effect) in [
            ("loop: pulse", L::Pulse),
            ("loop: glow", L::Glow),
            ("loop: none", L::None),
            ("hold: none", L::Pulse),
        ] {
            assert_eq!(looped(block), Ok(effect), "{block}");
        }
        // Without `effects`, the pulse.
        assert_eq!(src.load_str(VALID).unwrap().effects().loop_effect, L::Pulse);
        // The other effects keep theirs.
        let both = src
            .load_str(&format!("{VALID}effects: {{ hold: none, loop: glow }}\n"))
            .unwrap()
            .effects();
        assert_eq!(both.hold, plinth_domain::HoldEffect::None);
        assert_eq!(both.press, PressEffect::Lighten);
        // Nothing outside the catalogue.
        for block in ["loop: fill", "loop: Pulse", "loop: true"] {
            let error = looped(block).unwrap_err();
            assert!(
                error.starts_with("the template does not satisfy the schema at `/effects/loop`"),
                "{block}: {error}"
            );
        }
    }

    // --- The gesture times ---

    #[test]
    fn maps_gesture_times() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let gestures = |block: &str| {
            src.load_str(&format!("{VALID}{block}"))
                .map(|template| template.gestures())
                .map_err(|e| e.to_string())
        };
        use plinth_domain::GestureTimes;
        // Without `gestures`, or with an empty one, the defaults.
        assert_eq!(gestures(""), Ok(GestureTimes::default()));
        assert_eq!(gestures("gestures: {}\n"), Ok(GestureTimes::default()));
        for (block, times) in [
            (
                "gestures: { long_press_ms: 800, double_tap_ms: 200 }\n",
                (800, 200),
            ),
            ("gestures: { long_press_ms: 300 }\n", (300, 300)),
            ("gestures: { long_press_ms: 1500 }\n", (1500, 300)),
            ("gestures: { double_tap_ms: 150 }\n", (400, 150)),
            ("gestures: { double_tap_ms: 500 }\n", (400, 500)),
        ] {
            assert_eq!(
                gestures(block),
                Ok(GestureTimes::new(times.0, times.1).unwrap()),
                "{block}"
            );
        }
        // Outside their ranges, or of another shape, the schema stops them.
        for (block, path) in [
            (
                "gestures: { long_press_ms: 299 }\n",
                "/gestures/long_press_ms",
            ),
            (
                "gestures: { long_press_ms: 1501 }\n",
                "/gestures/long_press_ms",
            ),
            (
                "gestures: { double_tap_ms: 149 }\n",
                "/gestures/double_tap_ms",
            ),
            (
                "gestures: { double_tap_ms: 501 }\n",
                "/gestures/double_tap_ms",
            ),
            (
                "gestures: { long_press_ms: 600.5 }\n",
                "/gestures/long_press_ms",
            ),
            (
                "gestures: { long_press_ms: \"600\" }\n",
                "/gestures/long_press_ms",
            ),
            ("gestures: { triple_tap_ms: 300 }\n", "/gestures"),
        ] {
            let error = gestures(block).unwrap_err();
            assert!(
                error.starts_with(&format!(
                    "the template does not satisfy the schema at `{path}`"
                )),
                "{block}: {error}"
            );
        }
    }

    #[test]
    fn the_domain_keeps_the_gesture_times_in_range() {
        // Past the schema, the domain has the last word.
        let src = FsTemplateSource::new(catalog()).unwrap();
        let package =
            TemplatePackage::single_file(format!("{VALID}gestures: {{ long_press_ms: 1501 }}\n"));
        let doc = strict_yaml::from_str(&package.yaml).unwrap();
        let error = src.map_unchecked(&doc, &package.assets).unwrap_err();
        assert_eq!(
            error.to_string(),
            "`gestures` has `long_press_ms: 1501`; it must be from 300 to 1500"
        );
    }

    /// The schema asks for these first, so only the mapping alone gets here.
    #[test]
    fn a_part_that_is_missing_is_named() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for field in ["metadata", "pages", "sidebar"] {
            let mut doc = strict_yaml::from_str(VALID).unwrap();
            doc.as_object_mut().unwrap().remove(field);
            let error = src.map_unchecked(&doc, &TemplateAssets::None).unwrap_err();
            assert_eq!(error.to_string(), format!("missing `{field}`"));
            assert_eq!(
                error,
                TemplateError::Missing {
                    field: field.into()
                }
            );
        }
    }

    /// What the schema lets through and the reader does not know: nobody's
    /// template gets here.
    #[test]
    fn a_value_only_the_schema_knows_is_unexpected() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let mut doc = strict_yaml::from_str(VALID).unwrap();
        doc["effects"] = serde_json::json!({ "press": "melt" });
        let error = src.map_unchecked(&doc, &TemplateAssets::None).unwrap_err();
        assert_eq!(
            error,
            TemplateError::Unexpected("unknown press effect `melt`".into())
        );
        assert_eq!(error.to_string(), "unknown press effect `melt`");
    }

    // --- The format version ---

    /// `VALID` with its `schema_version` line replaced by `line`, and
    /// `extra` added at the root.
    fn with_version(line: &str, extra: &str) -> String {
        format!("{}{extra}", VALID.replace("schema_version: \"1\"", line))
    }

    #[test]
    fn a_minor_other_than_0_is_unsupported() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        // The field is unknown to the schema: the version speaks before the
        // schema does.
        let minor = with_version("schema_version: \"1.1\"", "glow: true\n");
        assert_eq!(
            src.load_str(&minor).unwrap_err().to_string(),
            "format 1.1 is not supported"
        );
        let long_minor = with_version("schema_version: \"1.9999\"", "");
        assert_eq!(
            src.load_str(&long_minor).unwrap_err().to_string(),
            "format 1.9999 is not supported"
        );
    }

    #[test]
    fn another_major_is_unsupported() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for (version, message) in [
            ("2", "format 2 is not supported"),
            ("2.0", "format 2.0 is not supported"),
            ("0.9", "format 0.9 is not supported"),
        ] {
            let other = with_version(&format!("schema_version: \"{version}\""), "glow: true\n");
            assert_eq!(
                src.load_str(&other).unwrap_err().to_string(),
                message,
                "{version}"
            );
        }
    }

    #[test]
    fn an_unquoted_version_is_rejected() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        for line in [
            "schema_version: 1.0",
            "schema_version: 1",
            "schema_version: true",
        ] {
            assert_eq!(
                src.load_str(&with_version(line, ""))
                    .unwrap_err()
                    .to_string(),
                "`schema_version` must be quoted, like \"1.0\"",
                "{line}"
            );
        }
        // Quoted, both spellings load and read as 1.0.
        for line in ["schema_version: \"1.0\"", "schema_version: '1'"] {
            let template = src.load_str(&with_version(line, "")).unwrap();
            assert_eq!(template.schema_version(), SchemaVersion::V1_0, "{line}");
        }
    }

    use crate::schema_walk::{property_pointers, property_sites};

    fn real_schema() -> Value {
        serde_json::from_str(SCHEMA_SRC).unwrap()
    }

    /// The full reference templates, by folder below `plinth-tauri/tests`
    /// and name. A new full reference template (in `reference/`) adds its
    /// row here. The languages as they were written before a text was a map
    /// have one of their own, since no template of Plinth uses them, and so do
    /// the widgets.
    const REFERENCE_FULL_TEMPLATES: &[(&str, &str)] = &[
        ("reference", "full/"),
        ("fixtures/templates", "old-languages.yaml"),
        ("fixtures/templates", "widgets.yaml"),
    ];

    #[test]
    fn removing_any_schema_property_changes_the_mapping() {
        use crate::keybinds_static::StaticKeybindProvider;
        use crate::template_dir::TemplateDir;
        use plinth_application::GameKeybindProvider;

        let schema = real_schema();
        let src = FsTemplateSource::new(StaticKeybindProvider::demo().catalog()).unwrap();
        let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../plinth-tauri/tests");

        let mut references = Vec::new();
        for (dir, name) in REFERENCE_FULL_TEMPLATES {
            let package = TemplateDir::new(tests.join(dir)).read(name).unwrap();
            let doc = strict_yaml::from_str(&package.yaml).unwrap();
            let baseline = src.load_package(&package).unwrap();
            assert_eq!(
                src.map_unchecked(&doc, &package.assets)
                    .expect("the reference template maps"),
                baseline,
                "{dir}/{name}"
            );
            let sites = property_sites(&schema, &doc);
            references.push((dir, name, package, doc, baseline, sites));
        }

        // The token keys under `theme` are generated documentation of a map
        // the catalog checks, not fields the mapper reads one by one;
        // `generated_files_are_up_to_date` keeps them in step with the
        // catalog. `base` is a field.
        let documented_token = |pointer: &str| {
            pointer
                .strip_prefix("/properties/theme/properties/")
                .is_some_and(|key| key != "base")
        };
        let pointers: std::collections::BTreeSet<String> = property_pointers(&schema)
            .into_iter()
            .filter(|pointer| !documented_token(pointer))
            .collect();
        assert!(pointers.len() >= 30, "{} properties", pointers.len());

        let mut problems = Vec::new();
        for pointer in &pointers {
            let first = references.iter().find_map(|reference| {
                let (_, _, _, _, _, sites) = reference;
                sites
                    .iter()
                    .find(|(property, _)| property == pointer)
                    .map(|(_, instance)| (reference, instance))
            });
            let Some(((dir, name, package, doc, baseline, _), instance)) = first else {
                problems.push(format!("`{pointer}` is used by no full reference template"));
                continue;
            };
            let (parent, key) = instance.rsplit_once('/').unwrap();
            let key = key.replace("~1", "/").replace("~0", "~");
            let mut without = doc.clone();
            without
                .pointer_mut(parent)
                .and_then(Value::as_object_mut)
                .unwrap()
                .remove(&key);
            let mapped = src.map_unchecked(&without, &package.assets);
            if matches!(mapped, Ok(ref t) if t == baseline) {
                problems.push(format!(
                    "`{pointer}` (at `{instance}` in {dir}/{name}): removing it does not change the mapped template"
                ));
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }

    // --- The title of the template ---

    /// `VALID` with the title `name`, as YAML.
    fn titled(name: &str) -> Result<Template, TemplateError> {
        let src = FsTemplateSource::new(catalog()).unwrap();
        src.load_str(&with_metadata(&format!("  name: {name}\n")))
    }

    fn title_of(template: &Template) -> Option<&str> {
        let title = template.metadata().title.as_ref();
        title.map(|title| title.as_str())
    }

    /// Its titles in the languages that are not its own.
    fn titles_of(template: &Template) -> Vec<(&str, &str)> {
        let titles = &template.metadata().titles;
        titles
            .iter()
            .map(|(language, title)| (language.as_str(), title.as_str()))
            .collect()
    }

    #[test]
    fn a_title_in_any_alphabet_loads() {
        for letter in ["a", "Я", "霧", "🐺"] {
            for title in [letter.to_string(), letter.repeat(40)] {
                let template = titled(&format!("\"{title}\""))
                    .unwrap_or_else(|error| panic!("{title}: {error}"));
                assert_eq!(title_of(&template), Some(title.as_str()));
                assert_eq!(titles_of(&template), []);
            }
        }
        // By language it is the one in English, with the others beside it.
        let template = titled("{ es: \"Niebla\", en: \"Mist\", ja: \"霧\" }")
            .unwrap_or_else(|error| panic!("by language: {error}"));
        assert_eq!(title_of(&template), Some("Mist"));
        assert_eq!(titles_of(&template), [("es", "Niebla"), ("ja", "霧")]);
        // Any English will do, and it is asked for, as in any text.
        let template = titled("{ es: \"Niebla\", en-GB: \"Mist\" }").unwrap();
        assert_eq!(title_of(&template), Some("Mist"));
        assert!(titled("{ es: \"Niebla\" }").is_err());
    }

    /// What `refused` breaks, with the language it is of.
    fn title_problem(refused: Result<Template, TemplateError>) -> (TitleProblem, Option<String>) {
        let error = refused.expect_err("it is no title");
        let (error, outer) = match error {
            TemplateError::InLanguage { language, error } => (*error, Some(language.to_string())),
            other => (other, None),
        };
        let TemplateError::Invalid(invalid) = error else {
            panic!("it is not refused by its title: {error}");
        };
        assert_eq!(invalid.at, Location::Template);
        match invalid.code {
            InvalidCode::InvalidTitle { reason } => (reason, outer),
            InvalidCode::InLanguage { language, code } => match *code {
                InvalidCode::InvalidTitle { reason } => (reason, Some(language)),
                other => panic!("it is not refused by its title: {other}"),
            },
            other => panic!("it is not refused by its title: {other}"),
        }
    }

    #[test]
    fn an_empty_or_long_title_is_refused() {
        for (name, problem) in [
            ("\"\"".to_string(), TitleProblem::Empty),
            ("\"  \"".into(), TitleProblem::Empty),
            (format!("\"{}\"", "霧".repeat(41)), TitleProblem::TooLong),
            ("\"Mist\\nRaid\"".into(), TitleProblem::LineBreak),
        ] {
            assert_eq!(title_problem(titled(&name)), (problem, None), "{name}");
        }
        assert_eq!(
            titled("\"\"").unwrap_err().to_string(),
            "the template has an invalid title: it is empty"
        );
        // It is a text, or one for each language.
        for name in ["3", "[Mist]"] {
            let error = titled(name).unwrap_err().to_string();
            let at_the_title = "the template does not satisfy the schema at `/metadata/name";
            assert!(error.starts_with(at_the_title), "{name}: {error}");
        }
    }

    #[test]
    fn a_template_without_a_title_loads() {
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_str(VALID).unwrap();
        assert_eq!(title_of(&template), None);
        assert_eq!(titles_of(&template), []);
    }

    #[test]
    fn a_long_title_in_one_language_is_refused() {
        let by_language =
            |count: usize| format!("{{ en: \"Mist\", ja: \"{}\" }}", "霧".repeat(count));
        let longest = titled(&by_language(40)).unwrap_or_else(|error| panic!("40: {error}"));
        assert_eq!(titles_of(&longest), [("ja", "霧".repeat(40).as_str())]);
        // It says in which one, as the name of a page does.
        assert_eq!(
            title_problem(titled(&by_language(41))),
            (TitleProblem::TooLong, Some("ja".into()))
        );
        assert_eq!(
            title_problem(titled("{ en: \"Mist\", ja: \" \" }")),
            (TitleProblem::Empty, Some("ja".into()))
        );
        // The one in English is the title of the template itself.
        let long = "a".repeat(41);
        let (problem, _) = title_problem(titled(&format!("{{ en: \"{long}\", ja: \"霧\" }}")));
        assert_eq!(problem, TitleProblem::TooLong);
    }

    // --- What a template changes of its widgets, in `widgets/` ---

    use crate::template_dir::TemplateDir;
    use plinth_domain::{PartValue, WidgetLooks};

    const METER: &str = "performance-meter";
    const METER_FILE: &str = "widgets/performance-meter/widget.yaml";

    /// The template folder `t/` below a folder of the test, with `files`, with a button for
    /// each of `images` and one for each of `widgets`, by its name.
    struct WithWidgets {
        root: PathBuf,
    }

    impl WithWidgets {
        fn new(test: &str, widgets: &[&str], images: &[String], files: &[(&str, Vec<u8>)]) -> Self {
            let root = image_folder(&format!("widgets-{test}"), &[]);
            let folder = root.join("t");
            std::fs::create_dir_all(&folder).unwrap();
            let buttons: String = (0..)
                .zip(widgets)
                .map(|(i, name)| {
                    format!(
                        "      - {{ id: w{i}, position: {{ row: {}, col: {} }}, widget: {{ name: {name} }} }}\n",
                        20 + i / 10,
                        i % 10
                    )
                })
                .collect();
            let yaml = with_images(images).replace("sidebar:", &format!("{buttons}sidebar:"));
            std::fs::write(folder.join("template.yaml"), yaml).unwrap();
            let made = Self { root };
            for (path, bytes) in files {
                made.write(path, bytes);
            }
            made
        }

        /// One with a single meter, whose file says `says`.
        fn meter(test: &str, says: &str, files: &[(&str, Vec<u8>)]) -> Self {
            let made = Self::new(test, &[METER], &[], files);
            made.write(METER_FILE, format!("version: 1\n{says}").as_bytes());
            made
        }

        fn folder(&self) -> PathBuf {
            self.root.join("t")
        }

        fn write(&self, path: &str, bytes: &[u8]) {
            let file = self.folder().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }

        /// As Plinth reads it from its folder.
        fn load(&self) -> Result<Template, String> {
            let package = TemplateDir::new(self.root.clone()).read("t/").unwrap();
            let src = FsTemplateSource::new(catalog()).unwrap();
            src.load_package(&package).map_err(|e| e.to_string())
        }

        /// The same, which loads whatever is wrong in its `widgets/`.
        fn loaded(&self) -> Template {
            self.load().unwrap_or_else(|e| panic!("it loads: {e}"))
        }
    }

    impl Drop for WithWidgets {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    /// What `template` changes of the widget `name`; of one it changes nothing of, nothing.
    fn changed(template: &Template, name: &str) -> WidgetLooks {
        let name = WidgetName::new(name).unwrap();
        template.widgets().get(&name).cloned().unwrap_or_default()
    }

    /// The names of the parts it changes of the radar.
    fn radar_parts(template: &Template) -> Vec<String> {
        let looks = changed(template, METER).looks;
        let radar = looks.get(&word("radar")).into_iter().flatten();
        radar.map(|(part, _)| part.as_str().to_string()).collect()
    }

    /// Whether `bytes` are those of an image of `template`.
    fn brings(template: &Template, bytes: &[u8]) -> bool {
        template
            .images()
            .iter()
            .any(|image| &image.bytes[..] == bytes)
    }

    #[test]
    fn a_template_says_what_it_changes_of_each_of_its_widgets() {
        let (glass, face) = (png(3, 2), png(5, 4));
        let bench = WithWidgets::new(
            "says",
            &[METER, "my-clock", METER],
            &["face.png".into()],
            &[
                ("face.png", face.clone()),
                (METER_FILE, b"version: 1\nsettings: { cpu_warn: 75 }\nlooks:\n  radar: { signal: '#7dffa0', turn: 2s, glass: glass.png }\n".to_vec()),
                ("widgets/performance-meter/glass.png", glass.clone()),
                // Nobody has this one here: its file is read all the same.
                ("widgets/my-clock/widget.yaml", b"version: 1\nlooks: { dial: { hand: '#ff0000' } }\n".to_vec()),
            ],
        );
        let template = bench.loaded();

        let meter = changed(&template, METER);
        assert_eq!(
            meter.settings,
            values(&[("cpu_warn", ParamValue::Number(75))])
        );
        assert_eq!(radar_parts(&template), ["glass", "signal", "turn"]);
        let radar = &meter.looks[&word("radar")];
        assert_eq!(
            radar[&word("turn")],
            PartValue::Time(Duration::from_secs(2))
        );
        let red = plinth_domain::Rgba8 {
            r: 255,
            g: 0,
            b: 0,
            a: 255,
        };
        assert_eq!(
            changed(&template, "my-clock").looks[&word("dial")][&word("hand")],
            PartValue::Colour(red)
        );
        assert_eq!(template.images().len(), 2);
        assert!(brings(&template, &glass) && brings(&template, &face));
        // It is of the template, in whatever language it is shown.
        let spanish = LanguageTag::parse("es").unwrap();
        let shown = template.in_language(Some(&spanish), None).shown(|_| false);
        assert_eq!(shown.widgets(), template.widgets());
    }

    /// Its own pictures keep their numbers: those of its widgets go after them.
    #[test]
    fn the_pictures_of_the_widgets_go_after_those_of_the_template() {
        let bench = WithWidgets::meter(
            "after",
            "looks: { radar: { glass: glass.png } }\n",
            &[("widgets/performance-meter/glass.png", png(3, 2))],
        );
        bench.write("a.png", &png(5, 4));
        let yaml = with_images(&["a.png".into()]).replace(
            "sidebar:",
            "      - { id: w, position: { row: 1, col: 0 }, widget: { name: performance-meter } }\nsidebar:",
        );
        bench.write("template.yaml", yaml.as_bytes());
        let template = bench.loaded();
        let button = &template.pages()[0].components()[0];
        assert_eq!(button.visual.image, Some(ImageRef(0)));
        assert_eq!(template.images().len(), 2);
        assert!(template.images()[1].bytes[..] == png(3, 2)[..]);
    }

    #[test]
    fn a_widget_folder_nobody_names_is_not_read() {
        let says = b"version: 1\nlooks: { radar: { signal: '#7dffa0', glass: glass.png } }\n";
        let glass = png(3, 2);
        let bench = WithWidgets::new(
            "nobody",
            &["my-clock"],
            &[],
            &[
                (METER_FILE, says.to_vec()),
                ("widgets/performance-meter/glass.png", glass.clone()),
                ("widgets/widget.yaml", says.to_vec()),
                ("widget.yaml", says.to_vec()),
            ],
        );
        let template = bench.loaded();
        assert_eq!(changed(&template, METER), WidgetLooks::default());
        assert_eq!(changed(&template, "my-clock"), WidgetLooks::default());
        assert_eq!(template.images().len(), 0);

        // With a button that names it, it is.
        let yaml = std::fs::read_to_string(bench.folder().join("template.yaml")).unwrap();
        bench.write("template.yaml", yaml.replace("my-clock", METER).as_bytes());
        let template = bench.loaded();
        assert_eq!(radar_parts(&template), ["glass", "signal"]);
        assert!(brings(&template, &glass));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_widget_folder_is_refused() {
        use std::os::unix::fs::symlink;
        let says = b"version: 1\nlooks: { radar: { signal: '#7dffa0', glass: glass.png } }\n";
        let glass = png(3, 2);
        // Out of the folder, and in it: a link is never followed.
        for (place, of) in [("outside", "outside"), ("inside", "t/other")] {
            for linked in [
                "widgets",
                "widgets/performance-meter",
                METER_FILE,
                "widgets/performance-meter/glass.png",
            ] {
                let bench = WithWidgets::new("linked", &[METER], &[], &[]);
                let real = bench.root.join(of);
                let of_all = |path: &str| real.join(path.strip_prefix("widgets/").unwrap());
                for (path, bytes) in [
                    (METER_FILE, &says[..]),
                    ("widgets/performance-meter/glass.png", &glass[..]),
                ] {
                    let behind = of_all(path);
                    std::fs::create_dir_all(behind.parent().unwrap()).unwrap();
                    std::fs::write(behind, bytes).unwrap();
                    bench.write(path, bytes);
                }
                let what = format!("{linked}, {place}");
                // As real files, all of it is read.
                assert_eq!(radar_parts(&bench.loaded()), ["glass", "signal"], "{what}");

                let link = bench.folder().join(linked);
                let target = match linked {
                    "widgets" => real.clone(),
                    path => of_all(path),
                };
                if link.is_dir() {
                    std::fs::remove_dir_all(&link).unwrap();
                } else {
                    std::fs::remove_file(&link).unwrap();
                }
                symlink(target, &link).unwrap();
                let template = bench.loaded();
                let kept: &[&str] = if linked.ends_with("glass.png") {
                    &["signal"]
                } else {
                    &[]
                };
                assert_eq!(radar_parts(&template), kept, "{what}");
                assert_eq!(template.images().len(), 0, "{what}");
            }
        }
    }

    /// Each of these would be a picture, if it were followed.
    #[test]
    fn a_picture_out_of_the_widget_folder_is_not_read() {
        let (own, other) = (png(3, 2), png(5, 4));
        let bench = WithWidgets::meter("out", "", &[]);
        for path in [
            "glass.png",
            "widgets/glass.png",
            "widgets/my-clock/glass.png",
            "widgets/performance-meter/con.png",
        ] {
            // Windows keeps this name for itself, and has no such file.
            let _ = std::fs::create_dir_all(bench.folder().join(path).parent().unwrap());
            let _ = std::fs::write(bench.folder().join(path), &other);
        }
        bench.write("widgets/performance-meter/in/own.png", &own);
        std::fs::write(bench.root.join("glass.png"), &other).unwrap();
        let whole = bench.folder().join("glass.png");
        let whole = whole.to_str().unwrap().to_string();
        let out = [
            // That of the template: a path of this file begins in its own folder.
            "glass.png",
            "../glass.png",
            "../../glass.png",
            "../../../glass.png",
            "../my-clock/glass.png",
            "in/../../glass.png",
            "..\\glass.png",
            "./../glass.png",
            "widgets/glass.png",
            "con.png",
            "CON.png",
            "com1.png",
            "in/nul.png",
            "C:glass.png",
            "C:\\glass.png",
            "\\\\server\\share\\glass.png",
            "//server/share/glass.png",
            "file:///glass.png",
            "http://127.0.0.1/glass.png",
            "%2e%2e/glass.png",
            whole.as_str(),
        ];
        for path in out {
            let path = path.replace('\'', "''");
            bench.write(
                METER_FILE,
                format!("version: 1\nlooks: {{ radar: {{ glass: '{path}', glass_alarm: 'in/own.png', turn: 2s }} }}\n")
                    .as_bytes(),
            );
            let template = bench.loaded();
            assert_eq!(radar_parts(&template), ["glass_alarm", "turn"], "{path}");
            assert_eq!(template.images().len(), 1, "{path}");
            assert!(brings(&template, &own), "{path}");
        }
    }

    /// The limits are those of the picture of a button.
    #[test]
    fn a_picture_that_is_not_one_of_a_button_is_left_out() {
        const MIB: usize = 1024 * 1024;
        let in_it = |name: &str| format!("widgets/performance-meter/{name}");
        for (name, bytes, is_read) in [
            ("wide.png", png(1024, 1), true),
            ("wider.png", png(1025, 1), false),
            ("tall.png", png(1, 1024), true),
            ("taller.png", png(1, 1025), false),
            ("mib.png", png_of_len(MIB), true),
            ("more.png", png_of_len(MIB + 1), false),
            ("really.webp", png(3, 2), false),
            ("words.png", b"not a picture".to_vec(), false),
            ("cut.png", png(3, 2)[..20].to_vec(), false),
            ("empty.png", Vec::new(), false),
            ("words.svg", b"<svg".to_vec(), false),
        ] {
            let says = format!("looks: {{ radar: {{ glass: {name}, turn: 2s }} }}\n");
            let bench = WithWidgets::meter("sizes", &says, &[(&in_it(name), bytes)]);
            let template = bench.loaded();
            let parts: &[&str] = if is_read {
                &["glass", "turn"]
            } else {
                &["turn"]
            };
            assert_eq!(radar_parts(&template), parts, "{name}");
            assert_eq!(template.images().len(), usize::from(is_read), "{name}");
        }
        // Nor is one that is not there, or a folder called so.
        let bench = WithWidgets::meter(
            "folder",
            "looks: { radar: { glass: dir.png, glass_alarm: gone.png, turn: 2s } }\n",
            &[(&in_it("dir.png/x.txt"), b"x".to_vec())],
        );
        assert_eq!(radar_parts(&bench.loaded()), ["turn"]);
    }

    /// They count with those of the template: 64 files and 16 MiB in all. Those of the
    /// template are first, and a template that loads without its `widgets/` loads with it.
    #[test]
    fn its_pictures_count_with_those_of_the_template() {
        const MIB: usize = 1024 * 1024;
        let glasses = "looks: { radar: { glass: a.png }, bar: { glass_warn: b.png } }\n";
        for (test, own, each, glass, of_widgets) in [
            ("files-62", 62, 200, 200, 2),
            ("files-63", 63, 200, 200, 1),
            ("files-64", 64, 200, 200, 0),
            // Fourteen of a MiB, and two more.
            ("bytes-14", 14, MIB, MIB, 2),
            ("bytes-15", 15, MIB, MIB, 1),
            ("bytes-16", 16, MIB, 200, 0),
        ] {
            let images: Vec<String> = (0..own).map(|i| format!("p{i}.png")).collect();
            let bench = WithWidgets::new(test, &[METER], &images, &[]);
            for image in &images {
                bench.write(image, &png_of_len(each));
            }
            bench.write(METER_FILE, format!("version: 1\n{glasses}").as_bytes());
            for name in ["a.png", "b.png"] {
                bench.write(
                    &format!("widgets/performance-meter/{name}"),
                    &png_of_len(glass),
                );
            }
            let template = bench.loaded();
            assert_eq!(template.images().len(), own + of_widgets, "{test}");
            let looks = changed(&template, METER).looks;
            let read: usize = looks.values().map(BTreeMap::len).sum();
            assert_eq!(read, of_widgets, "{test}");
            let buttons = template.pages()[0].components();
            assert!(
                buttons[..own].iter().all(|one| one.visual.image.is_some()),
                "{test}: the template has all of its own"
            );
        }
    }

    /// A file counts once, in however many parts it is, and if a button has it too.
    #[test]
    fn a_picture_in_several_parts_counts_once() {
        let images: Vec<String> = (0..63)
            .map(|i| format!("p{i}.png"))
            .chain(["widgets/performance-meter/a.png".into()])
            .collect();
        let bench = WithWidgets::new("once", &[METER], &images, &[]);
        for image in &images {
            bench.write(image, &png(1, 1));
        }
        bench.write(
            METER_FILE,
            b"version: 1\nlooks: { radar: { glass: a.png, glass_alarm: a.png }, bar: { glass: a.png, glass_warn: a.png } }\n",
        );
        let template = bench.loaded();
        assert_eq!(template.images().len(), 64);
        assert_eq!(radar_parts(&template), ["glass", "glass_alarm"]);
    }

    /// A file of 64 KiB is read, and one of a byte more is not: nor is a bit of it.
    #[test]
    fn a_widget_file_has_64_kib_at_most() {
        const MOST: usize = 64 * 1024;
        let says = |length: usize| {
            let mut text = "looks: { radar: { turn: 2s } }\nversion: 1\n#".to_string();
            text.extend(std::iter::repeat_n('x', length - text.len()));
            text.into_bytes()
        };
        for (length, is_read) in [(MOST, true), (MOST + 1, false), (4 * MOST, false)] {
            let bench = WithWidgets::new("64-kib", &[METER], &[], &[(METER_FILE, says(length))]);
            assert_eq!(says(length).len(), length);
            let parts: &[&str] = if is_read { &["turn"] } else { &[] };
            assert_eq!(radar_parts(&bench.loaded()), parts, "{length}");
        }
    }

    #[test]
    fn a_widget_file_that_cannot_be_read_leaves_the_template() {
        for (what, bytes) in [
            ("no text", b"version: 1\n\xff\xfe".to_vec()),
            ("no YAML", b"version: 1\nlooks: {".to_vec()),
            ("nothing", Vec::new()),
        ] {
            let bench = WithWidgets::new("broken", &[METER], &[], &[(METER_FILE, bytes)]);
            assert_eq!(
                changed(&bench.loaded(), METER),
                WidgetLooks::default(),
                "{what}"
            );
        }
        // And a folder called as the file.
        let inside = format!("{METER_FILE}/x.txt");
        let bench = WithWidgets::new("dir", &[METER], &[], &[(&inside, b"x".to_vec())]);
        assert_eq!(changed(&bench.loaded(), METER), WidgetLooks::default());
    }

    /// Of sixteen widgets, and no more: a template does not say how much is read by how many
    /// names it has.
    #[test]
    fn what_it_changes_of_sixteen_widgets_is_read() {
        for count in [16, 17, 40] {
            let names: Vec<String> = (0..count).map(|i| format!("widget-{i:02}")).collect();
            let bench = WithWidgets::new(
                "sixteen",
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
                &[],
                &[],
            );
            for name in &names {
                bench.write(
                    &format!("widgets/{name}/widget.yaml"),
                    b"version: 1\nsettings: { a: 1 }\n",
                );
            }
            let template = bench.loaded();
            let read = names
                .iter()
                .filter(|name| changed(&template, name) != WidgetLooks::default());
            assert_eq!(read.count(), 16, "of {count}");
            assert!(template.widgets().len() <= 16, "of {count}");
        }
    }

    /// A template that is a file alone has no such folder, whatever there is beside it.
    #[test]
    fn a_single_file_changes_nothing_of_its_widgets() {
        let bench = WithWidgets::meter("alone", "looks: { radar: { turn: 2s } }\n", &[]);
        let yaml = std::fs::read_to_string(bench.folder().join("template.yaml")).unwrap();
        bench.write("alone.yaml", yaml.as_bytes());
        let package = TemplateDir::new(bench.folder()).read("alone.yaml").unwrap();
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_package(&package).unwrap();
        assert_eq!(template.widgets(), &BTreeMap::new());
        assert!(template.find_component(&ComponentId::new("w0")).is_some());
    }

    /// As the window edits it, with a picture the user has just chosen and nobody has written.
    #[test]
    fn a_picture_that_is_not_written_yet_leaves_those_of_the_widgets() {
        let bench = WithWidgets::new(
            "unwritten",
            &[METER],
            &["images/new.png".into()],
            &[
                (
                    METER_FILE,
                    b"version: 1\nlooks: { radar: { glass: glass.png } }\n".to_vec(),
                ),
                ("widgets/performance-meter/glass.png", png(3, 2)),
            ],
        );
        let mut package = TemplateDir::new(bench.root.clone()).read("t/").unwrap();
        let new = ImagePath::parse("images/new.png").unwrap();
        package.assets = package
            .assets
            .with_new(BTreeMap::from([(new, png(5, 4).into())]));
        let src = FsTemplateSource::new(catalog()).unwrap();
        let template = src.load_package(&package).unwrap();
        assert_eq!(radar_parts(&template), ["glass"]);
        assert!(brings(&template, &png(3, 2)) && brings(&template, &png(5, 4)));
    }

    /// The notes of `bench`, by the name of the widget.
    fn notes(bench: &WithWidgets) -> Vec<(String, WidgetNote)> {
        let package = TemplateDir::new(bench.root.clone()).read("t/").unwrap();
        let src = FsTemplateSource::new(catalog()).unwrap();
        let loaded = src.load_noting(&package).unwrap_or_else(|e| panic!("{e}"));
        let notes = loaded.widget_notes.into_iter();
        notes
            .map(|(name, note)| (name.as_str().to_string(), note))
            .collect()
    }

    /// A widget the template changes nothing of takes the place of no other.
    #[test]
    fn only_the_widgets_with_a_file_count() {
        let names: Vec<String> = (0..20).map(|i| format!("widget-{i:02}")).collect();
        let bench = WithWidgets::new(
            "with-a-file",
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
            &[],
            &[],
        );
        let says = b"version: 1\nsettings: { a: 1 }\n";
        for name in &names[4..] {
            bench.write(&format!("widgets/{name}/widget.yaml"), says);
        }
        assert_eq!(notes(&bench), []);
        assert_eq!(bench.loaded().widgets().len(), 16);
        // One more, and it is the last of them that is left out.
        bench.write("widgets/widget-03/widget.yaml", says);
        assert_eq!(
            notes(&bench),
            [("widget-19".to_string(), WidgetNote::TooMany)]
        );
    }

    /// A file with more wrong pictures than any template has: nobody waits for all of
    /// them to be looked for, and each is told.
    #[test]
    fn wrong_pictures_without_an_end_are_not_looked_for() {
        let parts = |count: usize| -> String {
            (0..count)
                .map(|i| format!("gone{i}: gone{i}.png, "))
                .collect()
        };
        let glass = [("widgets/performance-meter/glass.png", png(3, 2))];
        for (wrong, is_read) in [(127, true), (128, false), (2000, false)] {
            // It is the last of them by its name.
            let says = format!(
                "looks: {{ radar: {{ {} zglass: glass.png }} }}\n",
                parts(wrong)
            );
            let bench = WithWidgets::meter("endless", &says, &glass);
            let told = notes(&bench);
            assert_eq!(told.len(), wrong + usize::from(!is_read), "{wrong}");
            assert_eq!(
                bench.loaded().images().len(),
                usize::from(is_read),
                "{wrong}"
            );
        }
    }

    /// Windows opens a device where it reads `con`, and there is no folder called so.
    #[test]
    fn a_widget_called_as_a_device_has_no_file() {
        let bench = WithWidgets::new("device", &["con", "nul", "com1"], &[], &[]);
        for name in ["con", "nul", "com1"] {
            // Where such a folder can be made, it is not read either.
            let folder = bench.folder().join("widgets").join(name);
            if std::fs::create_dir_all(&folder).is_ok() {
                let _ = std::fs::write(folder.join("widget.yaml"), b"version: 1\n");
            }
        }
        assert_eq!(notes(&bench), []);
        assert_eq!(bench.loaded().widgets(), &BTreeMap::new());
    }

    /// One picture is one, by whichever of its names a disk that ignores the case is
    /// asked for it, also when there is no room for another.
    #[test]
    fn a_picture_by_another_case_is_the_same_one() {
        let images: Vec<String> = (0..64).map(|i| format!("p{i}.png")).collect();
        let bench = WithWidgets::new("case", &[METER], &images, &[]);
        for image in &images {
            bench.write(image, &png(1, 1));
        }
        let own = "widgets/performance-meter/glass.png";
        let yaml = std::fs::read_to_string(bench.folder().join("template.yaml")).unwrap();
        bench.write("template.yaml", yaml.replace("p63.png", own).as_bytes());
        bench.write(own, &png(3, 2));
        bench.write(
            METER_FILE,
            b"version: 1\nlooks: { radar: { glass: GLASS.png } }\n",
        );
        let ignores_case = bench.folder().join(own.replace("glass", "GLASS")).exists();
        let template = bench.loaded();
        assert_eq!(template.images().len(), 64);
        let parts: &[&str] = if ignores_case { &["glass"] } else { &[] };
        assert_eq!(radar_parts(&template), parts);
        let name = WidgetName::new(METER).unwrap();
        let painted = template.widget_picture(&name, &ImagePath::parse("GLASS.png").unwrap());
        assert_eq!(painted.is_some(), ignores_case);
    }
}
