use std::{env, fs, io, os::unix::process::CommandExt, process::Command};

use crate::settings::Settings;

const SELECTED: &str = "KOVA_GPU_SELECTED";
const PCI_DEVICES: &str = "/sys/bus/pci/devices";
const DISPLAY_CLASS_PREFIX: &str = "0x03";
const NVIDIA: &str = "nvidia";
const DISCRETE_DRIVERS: [&str; 2] = [NVIDIA, "nouveau"];
const DISABLED_VULKAN_DRIVERS: &str = "*nvidia*,*nouveau*";
const NO_EGL_VENDORS: &str = "/dev/null";
const NO_CUDA_DEVICES: &str = "-1";
const LARGE_ALLOCATION_BYTES: &str = "1048576";

#[derive(Debug, PartialEq)]
struct Choice {
    integrated: bool,
    cuda: bool,
}

impl Choice {
    fn new(drivers: &[String], settings: &Settings) -> Self {
        let integrated = settings.integrated_gpu && has_integrated_and_discrete(drivers);
        let nvidia = drivers.iter().any(|driver| driver == NVIDIA);
        Self {
            integrated,
            cuda: !nvidia || settings.hardware_encoding && !integrated,
        }
    }
}

pub fn restart_with_choice(settings: &Settings) -> Option<io::Error> {
    if env::var_os(SELECTED).is_some() {
        return None;
    }
    let choice = Choice::new(&display_drivers(), settings);
    let executable = match env::current_exe() {
        Ok(executable) => executable,
        Err(error) => return Some(error),
    };
    let mut command = Command::new(executable);
    command
        .args(env::args_os().skip(1))
        .env(SELECTED, "1")
        .env("MALLOC_MMAP_THRESHOLD_", LARGE_ALLOCATION_BYTES);
    if choice.integrated {
        command
            .env("VK_LOADER_DRIVERS_DISABLE", DISABLED_VULKAN_DRIVERS)
            .env("__EGL_VENDOR_LIBRARY_FILENAMES", NO_EGL_VENDORS);
    }
    if !choice.cuda {
        command.env("CUDA_VISIBLE_DEVICES", NO_CUDA_DEVICES);
    }
    Some(command.exec())
}

fn display_drivers() -> Vec<String> {
    let Ok(devices) = fs::read_dir(PCI_DEVICES) else {
        return Vec::new();
    };
    devices
        .flatten()
        .map(|device| device.path())
        .filter(|path| {
            fs::read_to_string(path.join("class"))
                .is_ok_and(|class| class.starts_with(DISPLAY_CLASS_PREFIX))
        })
        .filter_map(|path| fs::read_link(path.join("driver")).ok())
        .filter_map(|driver| Some(driver.file_name()?.to_string_lossy().into_owned()))
        .collect()
}

fn has_integrated_and_discrete(drivers: &[String]) -> bool {
    let discrete = drivers
        .iter()
        .filter(|driver| DISCRETE_DRIVERS.contains(&driver.as_str()))
        .count();
    discrete > 0 && discrete < drivers.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drivers(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn switches_only_when_a_discrete_gpu_sits_next_to_another_gpu() {
        assert!(has_integrated_and_discrete(&drivers(&["nvidia", "amdgpu"])));
        assert!(has_integrated_and_discrete(&drivers(&["i915", "nouveau"])));
        assert!(!has_integrated_and_discrete(&drivers(&["nvidia"])));
        assert!(!has_integrated_and_discrete(&drivers(&["amdgpu"])));
        assert!(!has_integrated_and_discrete(&[]));
    }

    #[test]
    fn cuda_needs_hardware_encoding_and_a_gpu_that_is_in_use() {
        let choose = |names: &[&str], integrated_gpu, hardware_encoding| {
            let settings = Settings {
                integrated_gpu,
                hardware_encoding,
                ..Settings::default()
            };
            let choice = Choice::new(&drivers(names), &settings);
            (choice.integrated, choice.cuda)
        };
        assert_eq!(choose(&["nvidia"], true, false), (false, false));
        assert_eq!(choose(&["nvidia"], true, true), (false, true));
        assert_eq!(choose(&["nvidia", "amdgpu"], true, true), (true, false));
        assert_eq!(choose(&["nvidia", "amdgpu"], false, true), (false, true));
        assert_eq!(choose(&["amdgpu"], true, false), (false, true));
    }
}
