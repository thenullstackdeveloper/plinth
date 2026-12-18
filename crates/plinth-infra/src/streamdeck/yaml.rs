//! The template a translation writes, as structures `serde_yaml_ng` turns
//! into YAML: only the parts of the format an imported template uses, each
//! written only when it has something.

use std::collections::BTreeMap;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TemplateYaml {
    pub schema_version: String,
    pub metadata: MetadataYaml,
    pub grid: GridYaml,
    pub pages: Vec<PageYaml>,
    pub sidebar: SidebarYaml,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<FolderYaml>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MetadataYaml {
    pub game: String,
    pub version: String,
    pub author: String,
    pub imported_from: ImportedFromYaml,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportedFromYaml {
    pub app: String,
    pub format: String,
    pub profile: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GridYaml {
    pub rows: u8,
    pub cols: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageYaml {
    pub id: String,
    pub components: Vec<ButtonYaml>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ButtonYaml {
    pub id: String,
    pub position: PositionYaml,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keys: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<Vec<StepYaml>>,
    /// `images/<id>.<ext>`, in the template's folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hide_label: Option<bool>,
    /// The button's own colours, by token (`color.button.text.rest`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<ShowYaml>,
}

/// One step of a button's `steps`: keys, or a wait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum StepYaml {
    Keys { keys: String },
    Wait { wait_ms: u64 },
}

/// A button's `show`: a source and the faces it chooses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShowYaml {
    pub source: String,
    pub states: Vec<FaceYaml>,
}

/// A face of a button of two states: its `value`, `on` or `off`, its
/// label and its image.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FaceYaml {
    pub value: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PositionYaml {
    pub row: u8,
    pub col: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SidebarYaml {
    pub default_side: String,
    pub components: Vec<ButtonYaml>,
}

/// A folder of the template: it stays open after a key, as the profile's.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FolderYaml {
    pub id: String,
    pub name: String,
    pub after_press: String,
    pub pages: Vec<PageYaml>,
}

/// `template` as YAML.
pub fn to_yaml(template: &TemplateYaml) -> String {
    serde_yaml_ng::to_string(template).expect("a template of strings and numbers is YAML")
}
