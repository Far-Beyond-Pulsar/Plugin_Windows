//! The project settings of Windows games (`project.windows`).

use engine_state::settings::{
    ConfigManager, ConfigValue, DropdownOption, FieldType, NamespaceSchema, SchemaEntry, Validator,
    global_config,
};

const NAMESPACE: &str = "project";
const OWNER: &str = "windows";
const CONSOLE: &str = "console";
const ICON: &str = "icon";
const IN_DEBUG: &str = "debug";
const ALWAYS: &str = "always";
const CERTIFICATE: &str = "signing_certificate";
const TIMESTAMP: &str = "timestamp_server";
const DEFAULT_TIMESTAMP: &str = "http://timestamp.digicert.com";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WindowsSettings {
    /// A release build opens a console window too.
    pub console_in_release: bool,
    /// The `.ico` file of the packaged program, from the project's folder;
    /// empty: it has no icon.
    pub icon: String,
    /// The SHA-1 thumbprint of a certificate in the user's store; empty: the
    /// package is not signed.
    pub certificate: String,
    pub timestamp_server: String,
}

impl Default for WindowsSettings {
    fn default() -> Self {
        Self {
            console_in_release: false,
            icon: String::new(),
            certificate: String::new(),
            timestamp_server: DEFAULT_TIMESTAMP.to_owned(),
        }
    }
}

impl WindowsSettings {
    pub(crate) fn from_project() -> Self {
        Self::from_config(global_config())
    }

    fn from_config(config: &ConfigManager) -> Self {
        let text = |key: &str| {
            config
                .get(NAMESPACE, OWNER, key)
                .ok()
                .and_then(|value| value.as_str().ok().map(|value| value.trim().to_owned()))
        };
        let defaults = Self::default();
        Self {
            console_in_release: text(CONSOLE).is_some_and(|value| value == ALWAYS),
            icon: text(ICON).unwrap_or_default(),
            // Certificate viewers show a thumbprint in groups.
            certificate: text(CERTIFICATE)
                .unwrap_or_default()
                .chars()
                .filter(char::is_ascii_hexdigit)
                .collect(),
            timestamp_server: text(TIMESTAMP).unwrap_or(defaults.timestamp_server),
        }
    }
}

pub(crate) fn register(config: &'static ConfigManager) {
    let text = |description: &str, label: &str, default: &str, placeholder: &str| {
        SchemaEntry::new(
            description.to_owned(),
            ConfigValue::String(default.to_owned()),
        )
        .label(label)
        .page("Signing")
        .field_type(FieldType::TextInput {
            placeholder: Some(placeholder.to_owned()),
            multiline: false,
        })
    };
    let schema = NamespaceSchema::new(
        "Windows",
        "How the game is packaged for Windows",
    )
    .setting(
        CONSOLE,
        SchemaEntry::new(
            "When the game opens a console window beside its own. The editor shows the game's log either way",
            IN_DEBUG,
        )
        .label("Console Window")
        .page("App")
        .field_type(FieldType::Dropdown {
            options: vec![
                DropdownOption::new(
                    "Debug builds only",
                    IN_DEBUG,
                ),
                DropdownOption::new("Always", ALWAYS),
            ],
        })
        .validator(Validator::StringOneOf(vec![IN_DEBUG.into(), ALWAYS.into()])),
    )
    .setting(
        ICON,
        SchemaEntry::new(
            "The .ico file Explorer and the taskbar show for the packaged game, relative to the project's folder. Empty: no icon",
            String::new(),
        )
        .label("Icon")
        .page("App")
        .field_type(FieldType::TextInput {
            placeholder: Some("assets/icon.ico".to_owned()),
            multiline: false,
        }),
    )
    .setting(
        CERTIFICATE,
        text(
            "The thumbprint of the code signing certificate, from your Windows certificate store, that signs the packaged game. Empty: not signed",
            "Certificate Thumbprint",
            "",
            "40 hexadecimal digits",
        ),
    )
    .setting(
        TIMESTAMP,
        text(
            "The timestamp server asked while signing, so the signature outlives the certificate. Empty: no timestamp",
            "Timestamp Server",
            DEFAULT_TIMESTAMP,
            DEFAULT_TIMESTAMP,
        ),
    );
    let _ = config.register(NAMESPACE, OWNER, schema);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schemas_defaults_are_the_settings_defaults() {
        let config: &'static ConfigManager = Box::leak(Box::new(ConfigManager::new()));
        register(config);
        assert_eq!(
            WindowsSettings::from_config(config),
            WindowsSettings::default()
        );
    }
}
