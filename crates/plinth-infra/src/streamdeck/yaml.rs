//! The template a translation writes, as structures `serde_yaml_ng` turns
//! into YAML: only the parts of the format an imported template uses, each
//! written only when it has something.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TemplateYaml {
    pub schema_version: String,
    pub metadata: MetadataYaml,
    pub grid: GridYaml,
    pub pages: Vec<PageYaml>,
    pub sidebar: SidebarYaml,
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

/// `template` as YAML.
pub fn to_yaml(template: &TemplateYaml) -> String {
    serde_yaml_ng::to_string(template).expect("a template of strings and numbers is YAML")
}
