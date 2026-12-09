//! Opens a launcher's target through the Windows shell, `ShellExecuteExW`
//! with the verb `open`, as double-clicking it in Explorer would: a link by
//! the application its scheme is registered to, a program with its
//! arguments. Windows shows no error dialog of its own
//! (`SEE_MASK_FLAG_NO_UI`): a target that does not open is an error the
//! panel shows. The application that opens takes the focus.

use windows::core::PCWSTR;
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
