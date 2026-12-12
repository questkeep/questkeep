//! OS-specific helpers. Everything that touches the registry, OS paths or shell integration lives
//! here behind `cfg` so the rest of the core stays portable.

use std::io;
use std::path::Path;
use std::process::Command;

mod close;
#[cfg(windows)]
mod exe_icon;
#[cfg(windows)]
mod priority;
mod processes;
pub mod shortcut;
mod uri;

pub use close::{close_windows, terminate};
pub use processes::{ProcessRef, list_processes, open_process};
#[cfg(test)]
pub(crate) use uri::opened;
pub use uri::{UriPolicy, check_uri, open_uri};

#[cfg(windows)]
pub use priority::BackgroundPriority;

/// Lowers the current thread's priority until dropped (a no-op outside Windows).
#[cfg(not(windows))]
pub struct BackgroundPriority;

#[cfg(not(windows))]
impl BackgroundPriority {
    pub fn begin() -> Self {
        Self
    }
}

/// The icon of an executable at about `size` px, as RGBA pixels. Windows only; elsewhere (and
/// for files without an icon) `None`.
pub fn executable_icon(path: &Path, size: u32) -> Option<crate::images::IconRgba> {
    #[cfg(windows)]
    {
        exe_icon::executable_icon(path, size)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, size);
        None
    }
}

/// Program and arguments that open a URI on Windows. `shell:` targets (e.g.
/// `shell:AppsFolder\<PackageFamilyName>!<AppId>` for Store apps) are not URL protocol handlers,
/// so they go through `explorer.exe`; everything else through the registered protocol handler.
#[cfg(windows)]
fn windows_uri_parts(uri: &str) -> (&'static str, Vec<String>) {
    if uri
        .get(..6)
        .is_some_and(|p| p.eq_ignore_ascii_case("shell:"))
    {
        ("explorer.exe", vec![uri.to_string()])
    } else {
        (
            "rundll32.exe",
            vec!["url.dll,FileProtocolHandler".into(), uri.to_string()],
        )
    }
}

/// The command that opens a URI that [`uri::check_uri`] allowed (only [`uri::open_uri`] calls it).
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
fn uri_command(uri: &str) -> Command {
    let (program, args) = windows_uri_parts(uri);
    let mut c = Command::new(program);
    c.args(args);
    c
}

#[cfg(target_os = "macos")]
#[cfg_attr(test, allow(dead_code))]
fn uri_command(uri: &str) -> Command {
    let mut c = Command::new("open");
    c.arg(uri);
    c
}

#[cfg(not(any(windows, target_os = "macos")))]
#[cfg_attr(test, allow(dead_code))]
fn uri_command(uri: &str) -> Command {
    let mut c = Command::new("xdg-open");
    c.arg(uri);
    c
}

/// Whether starting a program failed because it must run as administrator (Windows error 740,
/// e.g. EA's `Cleanup.exe` uninstaller).
pub fn needs_elevation(err: &io::Error) -> bool {
    const ERROR_ELEVATION_REQUIRED: i32 = 740;
    cfg!(windows) && err.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED)
}

/// Starts `program` as administrator through the shell, which shows the usual UAC prompt. Does
/// not wait. `args` is passed through verbatim. Windows only; elsewhere it fails.
#[cfg_attr(windows, allow(unsafe_code))]
pub fn run_elevated(program: &str, args: Option<&str>, dir: Option<&str>) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let wide = |text: &str| -> Vec<u16> {
            std::ffi::OsStr::new(text)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        };
        let verb = wide("runas");
        let file = wide(program);
        let params = args.map(wide);
        let directory = dir.map(wide);
        // SAFETY: every pointer is a NUL-terminated UTF-16 buffer that outlives the call, or null.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ref().map_or(std::ptr::null(), |p| p.as_ptr()),
                directory.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()),
                SW_SHOWNORMAL,
            )
        };
        // Values above 32 mean success; anything else is an error code (a declined UAC prompt
        // is SE_ERR_ACCESSDENIED).
        if result as isize > 32 {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "Windows did not start it as administrator (code {})",
                result as isize
            )))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (program, args, dir);
        Err(io::Error::other(
            "starting as administrator is only possible on Windows",
        ))
    }
}

/// Prevents a console window from flashing up for helper processes on Windows.
pub fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// Appends the arguments of a launch action (as the user or the store wrote them) to a command.
/// On Windows the string is passed through verbatim so the user's quoting rules apply as typed;
/// elsewhere it is split like a shell would. Values from data never go in here unquoted (see
/// `docs/CONVENTIONS.md`, rule 1): scripts fill their placeholders per argument instead
/// ([`split_template`]).
pub fn add_raw_args(command: &mut Command, args: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if !args.trim().is_empty() {
            #[expect(
                clippy::disallowed_methods,
                reason = "the one place for raw launch arguments, typed by the user or the store"
            )]
            command.raw_arg(args);
        }
    }
    #[cfg(not(windows))]
    command.args(split_args(args));
}

/// One argument of a template split by [`split_template`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateArg {
    pub text: String,
    /// Whether any part of it was in quotes (`""` is an empty argument, nothing is none).
    pub quoted: bool,
}

/// Splits an argument template into its arguments: by the Windows (MSVC) rules on Windows, by a
/// subset of POSIX shell rules elsewhere. Placeholders are filled into each argument afterwards,
/// so a value with spaces or quotes stays one argument.
pub fn split_template(input: &str) -> Vec<TemplateArg> {
    if cfg!(windows) {
        split_windows(input)
    } else {
        split_posix(input)
    }
}

/// Splits like `CommandLineToArgvW` does for the arguments after the program: spaces and tabs
/// separate outside quotes; `2n` backslashes before a quote are `n` backslashes and the quote
/// toggles quoting, `2n + 1` are `n` and a literal quote; `""` inside quotes is a literal quote;
/// other backslashes are literal.
pub fn split_windows(input: &str) -> Vec<TemplateArg> {
    let chars: Vec<char> = input.chars().collect();
    let mut args = Vec::new();
    let mut current = String::new();
    let (mut in_arg, mut in_quotes, mut quoted) = (false, false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                let run = chars[i..].iter().take_while(|&&b| b == '\\').count();
                let after = i + run;
                in_arg = true;
                if chars.get(after) == Some(&'"') {
                    current.extend(std::iter::repeat_n('\\', run / 2));
                    if run % 2 == 1 {
                        current.push('"');
                        i = after + 1;
                    } else {
                        i = after;
                    }
                } else {
                    current.extend(std::iter::repeat_n('\\', run));
                    i = after;
                }
            }
            '"' => {
                if in_quotes && chars.get(i + 1) == Some(&'"') {
                    current.push('"');
                    i += 2;
                } else {
                    in_quotes = !in_quotes;
                    in_arg = true;
                    quoted = true;
                    i += 1;
                }
            }
            ' ' | '\t' if !in_quotes => {
                if in_arg {
                    args.push(TemplateArg {
                        text: std::mem::take(&mut current),
                        quoted,
                    });
                    in_arg = false;
                    quoted = false;
                }
                i += 1;
            }
            c => {
                current.push(c);
                in_arg = true;
                i += 1;
            }
        }
    }
    if in_arg {
        args.push(TemplateArg {
            text: current,
            quoted,
        });
    }
    args
}

/// Splits an argument string on whitespace, honouring single and double quotes and backslash
/// escapes (a small subset of POSIX shell rules).
pub fn split_args(input: &str) -> Vec<String> {
    split_posix(input).into_iter().map(|a| a.text).collect()
}

fn split_posix(input: &str) -> Vec<TemplateArg> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_arg = false;
    let mut quoted = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            (Some(_), c) => current.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                in_arg = true;
                quoted = true;
            }
            (None, '\\') => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    in_arg = true;
                }
            }
            (None, c) if c.is_whitespace() => {
                if in_arg {
                    args.push(TemplateArg {
                        text: std::mem::take(&mut current),
                        quoted,
                    });
                    in_arg = false;
                    quoted = false;
                }
            }
            (None, c) => {
                current.push(c);
                in_arg = true;
            }
        }
    }
    if in_arg {
        args.push(TemplateArg {
            text: current,
            quoted,
        });
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_arguments_with_quotes() {
        assert_eq!(split_args(""), Vec::<String>::new());
        assert_eq!(split_args("  -a   -b "), vec!["-a", "-b"]);
        assert_eq!(
            split_args(r#"-config "my file.cfg" 'x y' a\ b """#),
            vec!["-config", "my file.cfg", "x y", "a b", ""]
        );
        assert_eq!(split_args(r#""say \"hi\"""#), vec![r#"say "hi""#]);
    }

    #[test]
    fn splits_templates_by_the_windows_rules() {
        let texts = |input: &str| -> Vec<String> {
            split_windows(input).into_iter().map(|a| a.text).collect()
        };
        assert_eq!(texts(""), Vec::<String>::new());
        assert_eq!(texts(" -a \t -b "), vec!["-a", "-b"]);
        assert_eq!(
            texts(r#""{InstallDir}\saves" {GameName} --x="a b""#),
            vec![r"{InstallDir}\saves", "{GameName}", "--x=a b"]
        );
        // Backslashes are literal unless they come before a quote.
        assert_eq!(
            texts(r"C:\Games\ \\server\x"),
            vec![r"C:\Games\", r"\\server\x"]
        );
        assert_eq!(texts(r#"a\"b"#), vec![r#"a"b"#]);
        assert_eq!(texts(r#""a\\" b"#), vec![r"a\", "b"]);
        assert_eq!(texts(r#""a""b" c"#), vec![r#"a"b"#, "c"]);
        assert_eq!(texts(r#""unclosed arg"#), vec!["unclosed arg"]);
        let args = split_windows(r#"{Tags} "" "{Tags}""#);
        assert_eq!(
            args.iter().map(|a| a.quoted).collect::<Vec<_>>(),
            [false, true, true]
        );
        assert_eq!(args[1].text, "");
    }

    #[cfg(windows)]
    #[test]
    fn shell_uris_open_through_explorer() {
        let target = r"shell:AppsFolder\Pub.Game_8wekyb3d8bbwe!Game";
        assert_eq!(
            windows_uri_parts(target),
            ("explorer.exe", vec![target.to_string()])
        );
        assert_eq!(windows_uri_parts("SHELL:AppsFolder\\x").0, "explorer.exe");
        assert_eq!(
            windows_uri_parts("steam://rungameid/440"),
            (
                "rundll32.exe",
                vec![
                    "url.dll,FileProtocolHandler".to_string(),
                    "steam://rungameid/440".to_string()
                ]
            )
        );
        assert_eq!(windows_uri_parts("sh").0, "rundll32.exe");
        // Byte 6 inside a multi-byte character must not panic.
        assert_eq!(windows_uri_parts("sh\u{e9}ll:x").0, "rundll32.exe");
        assert_eq!(windows_uri_parts("sh{e9}ll:x").0, "rundll32.exe");
    }
}
