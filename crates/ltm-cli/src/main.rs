use std::{
    env,
    path::PathBuf,
    process::{Command, ExitCode},
};

fn usage() {
    println!(
        "RustLTM command line launcher\n\nUsage: rustltm [--help | --version]\n\nWith no option, open the RustLTM desktop application.\nInstall or remove with packaging/install.sh and packaging/uninstall.sh."
    );
}

fn application_for(executable: &std::path::Path) -> Option<PathBuf> {
    if let Some(path) = env::var_os("RUSTLTM_GUI") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let bin = executable.parent()?;
    let candidates = [
        bin.join("../lib/rustltm/ltm-gui"),
        bin.join("../share/rustltm/ltm-gui"),
        bin.join("ltm-gui"),
    ];
    candidates
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .find(|path| path.is_file())
}

fn main() -> ExitCode {
    match env::args().nth(1).as_deref() {
        Some("--help" | "-h") => {
            usage();
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("rustltm {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("Unknown option: {other}");
            usage();
            ExitCode::from(2)
        }
        None => {
            let executable = match env::current_exe() {
                Ok(p) => p,
                Err(error) => {
                    eprintln!("Could not locate rustltm: {error}");
                    return ExitCode::FAILURE;
                }
            };
            let Some(gui) = application_for(&executable) else {
                eprintln!(
                    "RustLTM GUI was not found. Install it with the instructions at https://github.com/uvsser/rustltm#install-on-ubuntu-linux-mint-and-pop_os"
                );
                return ExitCode::FAILURE;
            };
            match Command::new(gui).status() {
                Ok(status) => ExitCode::from(status.code().unwrap_or(1).clamp(0, 255) as u8),
                Err(error) => {
                    eprintln!("Could not start RustLTM: {error}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn locates_gui_next_to_installed_command() {
        let root = std::env::temp_dir().join(format!("rustltm-cli-{}", std::process::id()));
        let bin = root.join("bin");
        let share = root.join("share/rustltm");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&share).unwrap();
        let exe = bin.join("rustltm");
        std::fs::write(&exe, b"cli").unwrap();
        std::fs::write(share.join("ltm-gui"), b"gui").unwrap();
        assert_eq!(application_for(&exe), Some(share.join("ltm-gui")));
        std::fs::remove_dir_all(root).unwrap();
    }
}
