//! The `pulsar.platform_windows` plugin: Windows as a build target.
//!
//! [`toolchain`] checks what a Windows build needs: the Rust target and, for
//! MSVC targets, Visual Studio's C++ tools and the Windows SDK, or a MinGW
//! compiler for GNU targets. [`package`] makes a build a folder that runs on a
//! machine without those. Windows builds run here: there is no device to find,
//! and a Run starts the program.

// The settings' text, in the Interface Language (`locales/`).
rust_i18n::i18n!("locales", fallback = "en");

mod package;
mod resources;
mod settings;
mod toolchain;

use pulsar_platforms::{BuildSettings, PlatformFamily, PlatformSupport, TargetPlatform};

pulsar_plugins::installed!("pulsar-plugin.toml", build);

/// A game here is a program of its own, without a console window in release.
const ENTRY: pulsar_platforms::entry::Entry = pulsar_platforms::entry::Entry {
    platform: "windows",
    kind: pulsar_platforms::entry::EntryKind::Program,
    attributes: "#![cfg_attr(not(debug_assertions), windows_subsystem = \"windows\")]",
    main: pulsar_platforms::entry::standalone_main,
};

/// The entry as the project's console setting wants it.
fn entry(settings: &settings::WindowsSettings) -> pulsar_platforms::entry::Entry {
    pulsar_platforms::entry::Entry {
        attributes: if settings.console_in_release {
            ""
        } else {
            ENTRY.attributes
        },
        ..ENTRY
    }
}

/// How the files of a build are named.
const NAMING: pulsar_platforms::folder::Naming = pulsar_platforms::folder::Naming {
    program_suffix: ".exe",
    library_prefix: "",
    library_suffix: ".dll",
    any_case: true,
};

pub fn build(p: &mut pulsar_plugins::PluginBuilder) {
    // Text registered in English, translated where shown (`locales/`).
    pulsar_plugins::translations!(p);
    p.add(pulsar_plugins::PluginIcon {
        origin: p.origin(),
        format: pulsar_plugins::IconFormat::Svg,
        bytes: include_bytes!("../icon.svg"),
    });
    p.add(pulsar_settings::project::ProjectSettingsRegistration {
        origin: p.origin(),
        name: "windows.settings",
        register: settings::register,
    });
    p.add(PlatformSupport {
        origin: p.origin(),
        id: "windows",
        label: "Windows",
        handles,
        requirements: toolchain::requirements,
        build_settings: |_| Ok(BuildSettings::default()),
        devices: None,
        prepare: Some(|context| {
            let settings = settings::WindowsSettings::from_project();
            pulsar_platforms::entry::prepare(context, &entry(&settings))
        }),
        package: Some(|request| Box::pin(package::package(request))),
        ship: Some(pulsar_platforms::ship_here),
    });
}

fn handles(platform: TargetPlatform) -> bool {
    platform.family() == PlatformFamily::Windows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_handles_windows_and_nothing_else() {
        assert!(handles(TargetPlatform::WindowsX86_64Msvc));
        assert!(handles(TargetPlatform::WindowsX86_64Gnu));
        assert!(!handles(TargetPlatform::LinuxX86_64Gnu));
    }

    #[test]
    #[ignore = "depends on this machine's tools"]
    fn this_machine() {
        let context = pulsar_platforms::TargetContext {
            platform: TargetPlatform::WindowsX86_64Msvc,
            project_root: std::path::Path::new("."),
        };
        println!("{:#?}", toolchain::requirements(&context));
    }
}

#[cfg(feature = "dll")]
plugin_editor_api::export_library_plugin!();
