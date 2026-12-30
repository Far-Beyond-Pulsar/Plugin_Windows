//! What building for Windows needs.

// The real disk, not a project provider: see architecture/std-fs-allowed.txt.
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use pulsar_platforms::{
    Install, Requirement, TargetContext, TargetPlatform, downloaded_program, std_target, tool,
};

const QUERY_TIMEOUT: Duration = Duration::from_secs(30);
const VS_REMEDY: &str = "In the Visual Studio Installer, add \"Desktop development with C++\"";
/// Microsoft's installer of the current Build Tools. It is replaced as they
/// are updated, so no digest is pinned: HTTPS from Microsoft's host is what it
/// is trusted by.
const BUILD_TOOLS: &str = "https://aka.ms/vs/17/release/vs_BuildTools.exe";
/// About what the installer itself is: the download whose progress is shown.
const BUILD_TOOLS_SIZE: u64 = 4_500_000;
/// Gigabytes are downloaded and installed.
const INSTALL_LIMIT: Duration = Duration::from_secs(2 * 3600);
/// What the installer exits with when it worked but Windows must restart.
const RESTART_REQUIRED: i32 = 3010;

pub(crate) fn requirements(context: &TargetContext<'_>) -> Vec<Requirement> {
    let mut found = vec![std_target(context.platform, context.project_root)];
    match context.platform {
        TargetPlatform::WindowsX86_64Gnu => found.push(mingw("x86_64-w64-mingw32-gcc")),
        TargetPlatform::WindowsI686Gnu => found.push(mingw("i686-w64-mingw32-gcc")),
        _ if cfg!(windows) => found.extend([visual_studio(context.platform), windows_sdk()].map(
            |requirement| {
                if requirement.is_missing() {
                    requirement.with_install(build_tools(context.platform))
                } else {
                    requirement
                }
            },
        )),
        _ => found.push(Requirement::missing(
            "Windows",
            "MSVC targets are built with Microsoft's tools, which run on Windows",
            "Build this configuration on Windows, or target Windows (GNU)",
        )),
    }
    found
}

/// The C++ Build Tools and the Windows SDK, without the Visual Studio IDE.
fn build_tools(platform: TargetPlatform) -> Install {
    let arm64 = platform == TargetPlatform::WindowsAarch64Msvc;
    Install::new(
        "Visual Studio Build Tools, C++ workload (a few GB; Windows asks for permission)",
        BUILD_TOOLS,
        BUILD_TOOLS_SIZE,
        "Microsoft Software License Terms",
        move |received| install_build_tools(arm64, received),
    )
}

fn install_build_tools(arm64: bool, received: &mut dyn FnMut(u64)) -> Result<(), String> {
    let installer = downloaded_program(BUILD_TOOLS, received, |bytes| {
        // A Windows program, not an error page.
        bytes
            .starts_with(b"MZ")
            .then_some(())
            .ok_or_else(|| "it is not a program".to_owned())
    })?;
    let mut args = vec![
        "--passive",
        "--wait",
        "--norestart",
        "--add",
        "Microsoft.VisualStudio.Workload.VCTools",
        "--includeRecommended",
    ];
    if arm64 {
        args.extend(["--add", "Microsoft.VisualStudio.Component.VC.Tools.ARM64"]);
    }
    let mut command = tool::command(&installer, &args);
    let status = smol::block_on(smol::future::or(
        async { command.status().await.map_err(|error| error.to_string()) },
        async {
            smol::Timer::after(INSTALL_LIMIT).await;
            Err("the Visual Studio installer did not finish".to_owned())
        },
    ));
    let _ = std::fs::remove_file(&installer);
    match status? {
        status if status.success() || status.code() == Some(RESTART_REQUIRED) => Ok(()),
        status => Err(format!("the Visual Studio installer ended with {status}")),
    }
}

fn mingw(compiler: &str) -> Requirement {
    let file = format!("{compiler}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH").unwrap_or_default();
    match std::env::split_paths(&path)
        .map(|folder| folder.join(&file))
        .find(|candidate| candidate.is_file())
    {
        Some(found) => Requirement::met("MinGW-w64", found.display().to_string()),
        None => Requirement::missing(
            "MinGW-w64",
            format!("{compiler} is not on PATH"),
            "Install MinGW-w64 and add its bin folder to PATH",
        ),
    }
}

fn program_files_x86() -> Option<PathBuf> {
    std::env::var_os("ProgramFiles(x86)").map(PathBuf::from)
}

fn vswhere() -> Option<PathBuf> {
    program_files_x86()
        .map(|folder| folder.join("Microsoft Visual Studio/Installer/vswhere.exe"))
        .filter(|path| path.is_file())
}

fn tools_component(arch: &str) -> &'static str {
    match arch {
        "arm64" => "Microsoft.VisualStudio.Component.VC.Tools.ARM64",
        _ => "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
    }
}

/// The newest folder of the C++ runtime Visual Studio keeps for programs to
/// carry, for `arch` (`x64`, `x86`, `arm64`).
pub(crate) async fn visual_cpp_runtime(arch: &str) -> Option<PathBuf> {
    let query = [
        "-latest",
        "-products",
        "*",
        "-requires",
        tools_component(arch),
        "-property",
        "installationPath",
    ];
    let installed = tool::run_ok(&vswhere()?, &query, QUERY_TIMEOUT)
        .await
        .ok()?;
    runtime_in(&Path::new(installed.trim()).join("VC/Redist/MSVC"), arch)
}

fn runtime_in(redistributables: &Path, arch: &str) -> Option<PathBuf> {
    by_version(redistributables)
        .into_iter()
        .find_map(|version| {
            std::fs::read_dir(version.join(arch))
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .find(|folder| {
                    folder
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| {
                            name.starts_with("Microsoft.VC") && name.ends_with(".CRT")
                        })
                })
        })
}

/// The newest Windows SDK's code signing tool.
pub(crate) fn signtool() -> Option<PathBuf> {
    let versions = program_files_x86()?.join("Windows Kits/10/bin");
    by_version(&versions)
        .into_iter()
        .map(|version| version.join("x64/signtool.exe"))
        .find(|tool| tool.is_file())
}

/// The folders of `folder` named as versions, the highest first.
fn by_version(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version = name
                .split('.')
                .map(|part| part.parse().ok())
                .collect::<Option<_>>()?;
            Some((version, entry.path()))
        })
        .collect();
    found.sort();
    found.into_iter().rev().map(|(_, path)| path).collect()
}

fn visual_studio(platform: TargetPlatform) -> Requirement {
    let name = "Visual Studio C++ tools";
    let component = tools_component(match platform {
        TargetPlatform::WindowsAarch64Msvc => "arm64",
        _ => "x64",
    });
    let Some(vswhere) = vswhere() else {
        return Requirement::missing(name, "Visual Studio is not installed", VS_REMEDY);
    };
    // Build Tools count as much as the IDE (`-products *`).
    let query = [
        "-latest",
        "-products",
        "*",
        "-requires",
        component,
        "-property",
        "installationPath",
    ];
    match smol::block_on(tool::run_ok(&vswhere, &query, QUERY_TIMEOUT)) {
        Ok(path) if !path.is_empty() => Requirement::met(name, path),
        Ok(_) => Requirement::missing(name, "not installed", VS_REMEDY),
        Err(failure) => Requirement::unknown(name, failure.to_string()),
    }
}

fn windows_sdk() -> Requirement {
    let name = "Windows SDK";
    let libraries =
        program_files_x86().map(|folder| folder.join("Windows Kits").join("10").join("Lib"));
    let installed = libraries.as_ref().is_some_and(|folder| {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .any(|version| version.path().join("um").is_dir())
    });
    match libraries {
        Some(folder) if installed => Requirement::met(name, folder.display().to_string()),
        _ => Requirement::missing(name, "not found", VS_REMEDY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runtime_comes_from_the_highest_version_that_has_one() {
        let root = tempfile::tempdir().unwrap();
        for folder in [
            "9.1.0/x64/Microsoft.VC143.CRT",
            "14.44.35112/x64/Microsoft.VC143.CRT",
            "14.50.1/arm64/Microsoft.VC145.CRT",
            "v143",
        ] {
            std::fs::create_dir_all(root.path().join(folder)).unwrap();
        }
        assert_eq!(
            runtime_in(root.path(), "x64"),
            Some(root.path().join("14.44.35112/x64/Microsoft.VC143.CRT"))
        );
        assert_eq!(runtime_in(root.path(), "x86"), None);
    }
}
