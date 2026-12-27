#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::process::ExitCode;

use yulist::app::bridge;
use yulist::platform::instance;

/// `--data <folder>` runs beside the normal app on other data, for tests and measurements.
fn main() -> ExitCode {
    let mut arguments = std::env::args_os().skip(1);
    match arguments.next() {
        None => {
            let Some(_guard) = instance::acquire("YuList") else {
                return ExitCode::SUCCESS;
            };
            let Some(roaming) = std::env::var_os("APPDATA") else {
                return ExitCode::FAILURE;
            };
            bridge::run(&PathBuf::from(roaming).join("YuList"));
        }
        Some(flag) if flag == "--data" => match arguments.next() {
            Some(folder) => bridge::run(&PathBuf::from(folder)),
            // Never fall back to the real data.
            None => return ExitCode::FAILURE,
        },
        Some(_) => return ExitCode::FAILURE,
    }
    ExitCode::SUCCESS
}
