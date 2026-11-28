//! Tauri commands: thin input adapters. They lock the managed panel, call it
//! and translate errors to strings. No logic lives here.

use std::collections::BTreeMap;
use std::sync::Mutex;

use plinth_application::ActionOutcome;
use plinth_infra::clock::SystemClock;
use plinth_infra::config_fs::FsConfigStore;
use plinth_infra::keybinds_static::StaticKeybindProvider;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::panel::{NavDirectionDto, Panel, PanelError, RenderView};

/// The input adapter of the running platform. Only Windows sends real keys;
/// elsewhere the panel logs them.
#[cfg(target_os = "windows")]
pub type Sender = plinth_infra::input_windows::WindowsInputSender;
#[cfg(not(target_os = "windows"))]
pub type Sender = plinth_infra::input_log::LogInputSender<std::io::Stderr>;

#[cfg(target_os = "windows")]
pub fn platform_sender() -> Sender {
    plinth_infra::input_windows::WindowsInputSender::new()
}

#[cfg(not(target_os = "windows"))]
pub fn platform_sender() -> Sender {
    plinth_infra::input_log::stderr()
}

/// Event telling the UI the panel changed outside a command (a template
/// picked in the tray), so it asks for the view again. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const PANEL_CHANGED_EVENT: &str = "panel-changed";

/// Event telling the UI a template picked in the tray did not load, so it
/// shows why on the error card. The panel keeps its template. Same name in
/// `ui/src/adapters/panelApi.ts`.
pub const TEMPLATE_ERROR_EVENT: &str = "template-error";

/// What [`TEMPLATE_ERROR_EVENT`] carries: the template's label in the tray
/// menu, without `(invalid)`, and the reason it did not load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TemplateErrorPayload {
    pub name: String,
    pub message: String,
}

/// The panel as the app manages it. The same type is used in `manage` and in
/// every `State`.
pub type AppPanel = Panel<Sender, StaticKeybindProvider, SystemClock, FsConfigStore>;

#[tauri::command]
pub fn render_state(panel: State<'_, Mutex<AppPanel>>) -> Result<RenderView, String> {
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(panel.render())
}

/// Image id → `data:` URI of the template on screen. The UI asks for it
/// before `render_state`, at start and on every `panel-changed`, so the view
/// itself only carries ids.
#[tauri::command]
pub fn template_images(
    panel: State<'_, Mutex<AppPanel>>,
) -> Result<BTreeMap<String, String>, String> {
    let panel = panel.lock().map_err(|e| e.to_string())?;
    Ok(panel.template_images())
}

/// Answers with the view after the press. A press the lock or a page edge
/// refused is not an error for the UI: it gets the unchanged view. A quit
/// ends the app.
#[tauri::command]
pub async fn press(
    component_id: String,
    panel: State<'_, Mutex<AppPanel>>,
    app: AppHandle,
) -> Result<RenderView, String> {
    let mut panel = panel.lock().map_err(|e| e.to_string())?;
    match panel.press(&component_id) {
        Ok(ActionOutcome::Quit) => {
            app.exit(0);
            Ok(panel.render())
        }
        Ok(ActionOutcome::Continue) | Err(PanelError::Blocked(_)) => Ok(panel.render()),
        Err(e) => Err(e.to_string()),
    }
}

/// A swipe. Same answer as [`press`].
#[tauri::command]
pub async fn navigate(
    direction: NavDirectionDto,
    panel: State<'_, Mutex<AppPanel>>,
) -> Result<RenderView, String> {
    let mut panel = panel.lock().map_err(|e| e.to_string())?;
    match panel.navigate(direction) {
        Ok(()) | Err(PanelError::Blocked(_)) => Ok(panel.render()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_error_payload_serializes_name_and_message() {
        let payload = TemplateErrorPayload {
            name: "broken".into(),
            message: "boom".into(),
        };
        assert_eq!(
            serde_json::to_string(&payload).unwrap(),
            r#"{"name":"broken","message":"boom"}"#
        );
    }
}
