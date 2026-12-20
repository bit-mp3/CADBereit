//! Windows Studio launcher. Relative to the executable, independent of the
//! active drawing directory, with no shell or file paths from a browser.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{
    env, io,
    path::PathBuf,
    process::{Command, ExitCode, Stdio},
};

#[derive(Default, Debug)]
struct Options {
    en: bool,
    autocad: bool,
    check: bool,
    no_open: bool,
}

fn options(args: impl IntoIterator<Item = String>) -> Result<Options, ()> {
    let mut opt = Options::default();
    for arg in args {
        match arg.as_str() {
            "--en" => opt.en = true,
            "--autocad" => opt.autocad = true,
            "--check" => opt.check = true,
            "--no-open" => opt.no_open = true,
            _ => return Err(()),
        }
    }
    Ok(opt)
}

#[cfg(windows)]
fn show_error(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            owner: *mut std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            flags: u32,
        ) -> i32;
    }
    let body: Vec<_> = text.encode_utf16().chain([0]).collect();
    let name: Vec<_> = "CADBereit Studio".encode_utf16().chain([0]).collect();
    // Both strings are owned and NUL-terminated for the synchronous dialog.
    unsafe {
        MessageBoxW(std::ptr::null_mut(), body.as_ptr(), name.as_ptr(), 0x10);
    }
}
#[cfg(not(windows))]
fn show_error(text: &str) {
    eprintln!("{text}");
}

fn run(opt: &Options) -> io::Result<bool> {
    let mut root = env::current_exe()?;
    root.pop();
    let bundled = root.join("bin/windows-x64/studio/node.exe");
    let node = if bundled.is_file() {
        bundled
    } else {
        let path = env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::other("Node.js is missing"))?;
        path.join("nodejs/node.exe")
    };
    let mut child = Command::new(node);
    child
        .current_dir(&root)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .arg(root.join("studio/server.mjs"))
        .args(["--lang", if opt.en { "en" } else { "ru" }])
        .stdin(Stdio::null());
    if opt.autocad {
        child.arg("--autocad");
    }
    if opt.check {
        child.arg("--check");
    } else {
        child.arg("--session");
        if !opt.no_open {
            child.arg("--open");
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        child.creation_flags(CREATE_NO_WINDOW);
    }
    if !opt.check && !opt.no_open {
        child.stdout(Stdio::null()).stderr(Stdio::null());
    }
    Ok(child.status()?.success())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let quiet = args.iter().any(|a| a == "--check" || a == "--no-open");
    let Ok(opt) = options(args) else {
        if !quiet {
            show_error("CADBereit.exe [--en] [--autocad] [--check]");
        }
        return ExitCode::from(2);
    };
    if run(&opt).unwrap_or(false) {
        return ExitCode::SUCCESS;
    }
    if !quiet {
        show_error(if opt.en {
            "Studio could not start. Extract the entire package and start Studio-EN.cmd to see details."
        } else {
            "Не удалось открыть Studio. Распакуйте архив целиком и запустите Studio.cmd для диагностики."
        });
    }
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launcher_options_are_fixed() {
        let o = options(["--en", "--check", "--autocad"].map(str::to_owned)).unwrap();
        assert!(o.en && o.check && o.autocad && !o.no_open);
        for s in ["--eval", "--exe", "file.dwg", "--port=80", "--require"] {
            assert!(options([s.to_owned()]).is_err());
        }
    }
}
