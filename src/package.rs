//! A Windows game's folder: the program, its libraries (Microsoft's C++ runtime
//! among them, which a machine without Visual Studio may not have) and its
//! content, signed when the project names a certificate.

use std::path::{Path, PathBuf};
use std::time::Duration;

use pulsar_platforms::{PackageRequest, TargetPlatform, folder, tool};

use crate::NAMING;
use crate::resources::{self, VersionInfo};
use crate::settings::WindowsSettings;
use crate::toolchain;

const SIGN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

pub(crate) async fn package(request: PackageRequest) -> Result<PathBuf, String> {
    let settings = WindowsSettings::from_project();
    // GNU builds do not use Microsoft's runtime.
    let runtime = match architecture(request.platform) {
        Some(arch) => toolchain::visual_cpp_runtime(arch).await,
        None => None,
    };
    let found = folder::program_with(&request, NAMING, runtime.as_slice()).await?;
    if architecture(request.platform).is_some() && runtime.is_none() {
        tracing::warn!(
            "Visual Studio's redistributable runtime was not found: the packaged game needs \
             the Visual C++ Redistributable installed on the machine that runs it"
        );
    }
    let folder = request.output_dir.join(&request.game.name);
    folder::fresh(&folder)?;
    let name = format!("{}{}", request.game.name, NAMING.program_suffix);
    let program = folder::assemble(&request, &found, &name, &folder, &folder)?;
    // Before signing: a signature covers the resources.
    identify(&request, &settings, &program, &name)?;
    if !settings.certificate.is_empty() {
        let ours = found
            .libraries
            .iter()
            .filter(|library| {
                !runtime
                    .as_deref()
                    .is_some_and(|from| library.starts_with(from))
            })
            .filter_map(|library| library.file_name())
            .map(|file| folder.join(file));
        let files: Vec<PathBuf> = std::iter::once(program.clone()).chain(ours).collect();
        sign(&request.project_root, &settings, &files).await?;
    }
    Ok(program)
}

/// Give the packaged `program` its version resource and the project's icon.
fn identify(
    request: &PackageRequest,
    settings: &WindowsSettings,
    program: &Path,
    file_name: &str,
) -> Result<(), String> {
    let icon = if settings.icon.is_empty() {
        None
    } else {
        let path = request.project_root.join(&settings.icon);
        let bytes = engine_fs::virtual_fs::read_file(&path)
            .map_err(|error| format!("the game's icon {}: {error}", path.display()))?;
        Some(bytes)
    };
    let info = VersionInfo {
        name: &request.game.name,
        version: &request.game.version,
        file_name,
    };
    let made = resources::resources(&info, icon.as_deref())
        .map_err(|error| format!("the game's icon {}: {error}", settings.icon))?;
    resources::embed(program, &made)
}

/// The runtime's folder name for `platform`, when its programs use it.
fn architecture(platform: TargetPlatform) -> Option<&'static str> {
    match platform {
        TargetPlatform::WindowsX86_64Msvc => Some("x64"),
        TargetPlatform::WindowsAarch64Msvc => Some("arm64"),
        TargetPlatform::WindowsI686Msvc => Some("x86"),
        _ => None,
    }
}

async fn sign(root: &Path, settings: &WindowsSettings, files: &[PathBuf]) -> Result<(), String> {
    let signtool = toolchain::signtool()
        .ok_or("signtool was not found: install the Windows SDK, or clear the signing setting")?;
    let mut args = vec![
        "sign".to_owned(),
        "/sha1".to_owned(),
        settings.certificate.clone(),
        "/fd".to_owned(),
        "SHA256".to_owned(),
    ];
    if !settings.timestamp_server.is_empty() {
        args.extend([
            "/tr".to_owned(),
            settings.timestamp_server.clone(),
            "/td".to_owned(),
            "SHA256".to_owned(),
        ]);
    }
    args.extend(files.iter().map(|file| file.display().to_string()));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = tool::run_in(root, &signtool, &args, SIGN_TIMEOUT)
        .await
        .map_err(|error| format!("signtool: {error:?}"))?;
    if !said.success {
        return Err(format!("signtool failed: {}", said.stderr.trim()));
    }
    Ok(())
}
