//! The icon and version resource of a packaged game's program (Pulsar-Native#2267):
//! what Explorer shows for the file. The bytes are built here (and tested on
//! any machine); writing them into the program is Windows' own resource update.

use std::path::Path;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
/// US English, the language of the version strings.
const LANGUAGE: u16 = 0x0409;
/// The code page of the version strings: Unicode.
const UNICODE: u16 = 0x04B0;

/// What the version resource says about a program.
pub(crate) struct VersionInfo<'a> {
    pub name: &'a str,
    /// A Cargo version; its numbers are the file's version.
    pub version: &'a str,
    pub file_name: &'a str,
}

/// One resource: its type, its id and its bytes.
// Read by the Windows resource update only.
#[cfg_attr(not(any(windows, test)), expect(dead_code))]
pub(crate) struct Resource {
    pub kind: u16,
    pub id: u16,
    pub data: Vec<u8>,
}

/// The resources of a program: its version and, when `ico` holds an `.ico`
/// file, its icon.
pub(crate) fn resources(
    info: &VersionInfo<'_>,
    ico: Option<&[u8]>,
) -> Result<Vec<Resource>, String> {
    let mut made = vec![Resource {
        kind: RT_VERSION,
        id: 1,
        data: version_resource(info),
    }];
    if let Some(ico) = ico {
        made.extend(icon_resources(ico)?);
    }
    Ok(made)
}

/// An `.ico` file as resources: each image, and the group that lists them.
fn icon_resources(ico: &[u8]) -> Result<Vec<Resource>, String> {
    let bad = || "not an .ico file".to_owned();
    let word = |at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(ico.get(at..at + 2)?.try_into().ok()?))
    };
    let long = |at: usize| -> Option<usize> {
        Some(u32::from_le_bytes(ico.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    if word(0) != Some(0) || word(2) != Some(1) {
        return Err(bad());
    }
    let count = word(4).filter(|count| *count > 0).ok_or_else(bad)?;
    // The group is the file's directory with a resource id where the file has
    // the image's offset.
    let mut group = ico[..6].to_vec();
    let mut made = Vec::with_capacity(usize::from(count) + 1);
    for index in 0..count {
        let entry = 6 + 16 * usize::from(index);
        let size = long(entry + 8).ok_or_else(bad)?;
        let offset = long(entry + 12).ok_or_else(bad)?;
        let image = offset
            .checked_add(size)
            .and_then(|end| ico.get(offset..end))
            .ok_or_else(bad)?;
        let id = index + 1;
        group.extend_from_slice(ico.get(entry..entry + 12).ok_or_else(bad)?);
        group.extend_from_slice(&id.to_le_bytes());
        made.push(Resource {
            kind: RT_ICON,
            id,
            data: image.to_vec(),
        });
    }
    made.push(Resource {
        kind: RT_GROUP_ICON,
        id: 1,
        data: group,
    });
    Ok(made)
}

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn align(bytes: &mut Vec<u8>) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
}

/// One block of a version resource: length, value length, type (1: text), key,
/// value, children, each on a 32-bit boundary. A text value's length counts
/// UTF-16 units, a binary one's bytes.
fn block(key: &str, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let value_length = if text { value.len() / 2 } else { value.len() };
    let mut bytes = vec![0; 2];
    bytes.extend_from_slice(&(value_length as u16).to_le_bytes());
    bytes.extend_from_slice(&u16::from(text).to_le_bytes());
    bytes.extend(utf16z(key));
    align(&mut bytes);
    bytes.extend_from_slice(value);
    for child in children {
        align(&mut bytes);
        bytes.extend_from_slice(child);
    }
    let length = (bytes.len() as u16).to_le_bytes();
    bytes[..2].copy_from_slice(&length);
    bytes
}

/// The four numbers of a Cargo version's core (`1.2.3` is `1.2.3.0`).
fn numbers(version: &str) -> [u16; 4] {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let mut parts = core.split('.').map(|part| part.parse().unwrap_or(0));
    std::array::from_fn(|_| parts.next().unwrap_or(0))
}

fn version_resource(info: &VersionInfo<'_>) -> Vec<u8> {
    let [major, minor, patch, build] = numbers(info.version).map(u32::from);
    let (high, low) = (major << 16 | minor, patch << 16 | build);
    let fixed: Vec<u8> = [
        0xFEEF_04BD, // signature
        0x0001_0000, // structure version
        high,
        low,
        high,
        low,
        0x3F,        // flags mask
        0,           // flags
        0x0004_0004, // Windows
        1,           // an application
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let string = |key: &str, value: &str| block(key, true, &utf16z(value), &[]);
    let table = block(
        &format!("{LANGUAGE:04X}{UNICODE:04X}"),
        true,
        &[],
        &[
            string("FileDescription", info.name),
            string("FileVersion", info.version),
            string("InternalName", info.name),
            string("OriginalFilename", info.file_name),
            string("ProductName", info.name),
            string("ProductVersion", info.version),
        ],
    );
    let translation: Vec<u8> = [LANGUAGE, UNICODE]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    block(
        "VS_VERSION_INFO",
        false,
        &fixed,
        &[
            block("StringFileInfo", true, &[], &[table]),
            block(
                "VarFileInfo",
                true,
                &[],
                &[block("Translation", false, &translation, &[])],
            ),
        ],
    )
}

/// Write `resources` into the program at `program`, keeping what it has.
#[cfg(windows)]
pub(crate) fn embed(program: &Path, resources: &[Resource]) -> Result<(), String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn BeginUpdateResourceW(file: *const u16, delete_existing: i32) -> *mut c_void;
        fn UpdateResourceW(
            update: *mut c_void,
            kind: *const u16,
            name: *const u16,
            language: u16,
            data: *const c_void,
            length: u32,
        ) -> i32;
        fn EndUpdateResourceW(update: *mut c_void, discard: i32) -> i32;
    }

    let failed = || {
        format!(
            "the icon and version of {} could not be written: {}",
            program.display(),
            std::io::Error::last_os_error()
        )
    };
    let path: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `path` is a null-terminated string that outlives the call.
    let update = unsafe { BeginUpdateResourceW(path.as_ptr(), 0) };
    if update.is_null() {
        return Err(failed());
    }
    for resource in resources {
        // A small number in the place of a name is an id (`MAKEINTRESOURCE`).
        // SAFETY: `update` is open, and `data` is read during the call only.
        let written = unsafe {
            UpdateResourceW(
                update,
                usize::from(resource.kind) as *const u16,
                usize::from(resource.id) as *const u16,
                LANGUAGE,
                resource.data.as_ptr().cast(),
                resource.data.len() as u32,
            )
        };
        if written == 0 {
            let error = failed();
            // SAFETY: `update` is open and is not used again.
            unsafe { EndUpdateResourceW(update, 1) };
            return Err(error);
        }
    }
    // SAFETY: `update` is open and is not used again.
    if unsafe { EndUpdateResourceW(update, 0) } == 0 {
        return Err(failed());
    }
    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn embed(program: &Path, _resources: &[Resource]) -> Result<(), String> {
    tracing::warn!(
        "{} has no icon or version resource: they are written on Windows only",
        program.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: VersionInfo<'static> = VersionInfo {
        name: "star_fall",
        version: "1.2.3-beta",
        file_name: "star_fall.exe",
    };

    #[test]
    fn a_version_resource_says_its_own_length_and_the_versions_numbers() {
        let data = version_resource(&INFO);
        assert_eq!(
            usize::from(u16::from_le_bytes([data[0], data[1]])),
            data.len()
        );
        // The fixed info follows the key, on a 32-bit boundary.
        assert_eq!(data[40..44], 0xFEEF_04BD_u32.to_le_bytes());
        assert_eq!(data[48..52], 0x0001_0002_u32.to_le_bytes());
        assert_eq!(data[52..56], 0x0003_0000_u32.to_le_bytes());
    }

    #[test]
    fn an_icon_becomes_its_images_and_a_group_naming_them() {
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend([16, 16, 0, 0, 1, 0, 32, 0]);
        ico.extend(3_u32.to_le_bytes());
        ico.extend(22_u32.to_le_bytes());
        ico.extend([7, 8, 9]);
        let made = resources(&INFO, Some(&ico)).unwrap();
        let kinds: Vec<_> = made.iter().map(|r| (r.kind, r.id)).collect();
        assert_eq!(kinds, [(RT_VERSION, 1), (RT_ICON, 1), (RT_GROUP_ICON, 1)]);
        assert_eq!(made[1].data, [7, 8, 9]);
        assert_eq!(made[2].data.len(), 6 + 14);
        assert!(made[2].data.ends_with(&[1, 0]));

        assert!(resources(&INFO, Some(b"a png")).is_err());
        ico.truncate(23);
        assert!(resources(&INFO, Some(&ico)).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn the_resources_are_written_into_a_program() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("star_fall.exe");
        engine_fs::virtual_fs::copy(&std::env::current_exe().unwrap(), &program).unwrap();
        embed(&program, &resources(&INFO, None).unwrap()).unwrap();
        let bytes = engine_fs::virtual_fs::read_file(&program).unwrap();
        let written = version_resource(&INFO);
        assert!(bytes.windows(written.len()).any(|window| window == written));
    }
}
