//! Process helpers shared by the Git, auth and diagnostics layers.

/// `CREATE_NO_WINDOW`: do not allocate a console for the child process.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Hides the console window Windows would otherwise create for a console
/// program started by this GUI app. Git runs on every refresh, so one window
/// per command would cover the desktop. No-op outside Windows.
#[cfg(windows)]
pub fn hide_console_std(command: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console_std(_command: &mut std::process::Command) {}

/// The same guard for Tokio's asynchronous command.
#[cfg(windows)]
pub fn hide_console_tokio(command: &mut tokio::process::Command) {
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console_tokio(_command: &mut tokio::process::Command) {}
