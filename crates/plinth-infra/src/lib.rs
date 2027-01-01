//! `plinth-infra` — adapters that touch the world. They implement the ports
//! defined in `plinth-application`.

pub mod applications_fs;
pub mod blank_template;
pub mod clock;
pub mod config_fs;
pub mod cursor;
pub mod data_dir;
pub mod design_tokens;
pub mod devices_fs;
pub mod display_names;
pub mod display_watch;
pub mod front_app;
pub mod icon_library;
pub mod image_check;
pub mod image_import;
pub mod image_rate;
pub mod image_still;
pub mod input_log;
#[cfg(target_os = "linux")]
pub mod input_uinput;
#[cfg(target_os = "windows")]
pub mod input_windows;
pub mod instance;
pub mod key_labels;
pub mod key_names;
pub mod key_state;
#[cfg(target_os = "windows")]
pub mod key_state_windows;
pub mod keybinds_sc;
pub mod keybinds_static;
pub mod language;
#[cfg(target_os = "windows")]
pub mod launch_windows;
pub mod launchers;
pub mod mouse_guard;
pub mod open_apps;
pub mod plugins;
pub mod readings;
pub mod record;
pub mod recycle_bin;
#[cfg(test)]
mod schema_walk;
pub mod screen_watch;
pub mod streamdeck;
pub mod strict_yaml;
mod template_change;
pub mod template_dir;
pub mod template_edit;
pub mod template_fs;
pub mod template_head;
pub mod template_text;
pub mod theme_scalars;
pub mod widget_yaml;
pub mod win_keys;
pub mod window_guard;
pub mod window_placement;
