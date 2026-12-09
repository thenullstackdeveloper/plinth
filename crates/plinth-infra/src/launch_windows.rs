//! Opens a launcher's target through the Windows shell, `ShellExecuteExW`
//! with the verb `open`, as double-clicking it in Explorer would: a link by
//! the application its scheme is registered to, a program with its
//! arguments. Windows shows no error dialog of its own
//! (`SEE_MASK_FLAG_NO_UI`): a target that does not open is an error the
//! panel shows. The application that opens takes the focus.
//!
//! Whether a scheme has an application is in the registry: the key
//! `HKEY_CLASSES_ROOT\<scheme>` with the value `URL Protocol`.

use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CLASSES_ROOT, KEY_QUERY_VALUE,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::launchers::{command_line, LaunchTarget};

/// `text` as a wide string ending in a nul, as the shell reads it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Opens `target`: a link as it is, a program with `args` as its command
/// line. Waits only for the shell to start it, not for it to end.
pub fn open(target: &LaunchTarget, args: &[String]) -> Result<(), String> {
    let (file, parameters) = match target {
        LaunchTarget::Link(link) => (link.as_str(), String::new()),
        LaunchTarget::Program(program) => (program.as_str(), command_line(args)),
    };
    let verb = wide("open");
    let file = wide(file);
    let parameters = wide(&parameters);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>())
            .map_err(|e| e.to_string())?,
        fMask: SEE_MASK_FLAG_NO_UI,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `info` is a valid SHELLEXECUTEINFOW whose strings live until
    // the call returns.
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| e.to_string())
}

/// Whether an application is registered for `scheme` (`discord`, without
/// the `:`): `HKEY_CLASSES_ROOT\<scheme>` exists and has the value
/// `URL Protocol`. Any failure to read it counts as not registered.
pub fn scheme_registered(scheme: &str) -> bool {
    let subkey = wide(scheme);
    let mut key = HKEY::default();
    // SAFETY: `subkey` is a nul-ended wide string that lives until the call
    // returns, and `key` is a valid place for the opened key.
    let opened = unsafe {
        RegOpenKeyExW(
            HKEY_CLASSES_ROOT,
            PCWSTR(subkey.as_ptr()),
            None,
            KEY_QUERY_VALUE,
            &mut key,
        )
    };
    if opened != ERROR_SUCCESS {
        return false;
    }
    let value = wide("URL Protocol");
    // SAFETY: `key` was opened above; `value` lives until the call returns;
    // no data is read, only whether the value is there.
    let found = unsafe { RegQueryValueExW(key, PCWSTR(value.as_ptr()), None, None, None, None) };
    // SAFETY: `key` was opened above and is closed once.
    let _ = unsafe { RegCloseKey(key) };
    found == ERROR_SUCCESS
}
