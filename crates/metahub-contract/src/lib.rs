use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fmt;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_DOCUMENT_BYTES: usize = 256 * 1024;
pub const MAX_PRESETS: usize = 16;
pub const MAX_FIELDS_PER_PRESET: usize = 48;
pub const MAX_LABELS_PER_OBJECT: usize = 8;
pub const MAX_ID_BYTES: usize = 64;
pub const MAX_REVISION_BYTES: usize = 64;
pub const MAX_LOCALE_BYTES: usize = 35;
pub const MAX_LABEL_CHARS: usize = 128;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetahubManifest {
    pub schema_version: u32,
    pub metahub_id: String,
    pub revision: String,
    pub default_locale: String,
    pub presets: Vec<Preset>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub labels: BTreeMap<String, String>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub id: String,
    #[serde(rename = "type")]
    pub field_type: FieldType,
    pub labels: BTreeMap<String, String>,
    pub required: bool,
    pub searchable: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    Integer,
    Decimal,
    Date,
    Multiline,
    Boolean,
    Images,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractError {
    DocumentTooLarge {
        bytes: usize,
        limit: usize,
    },
    InvalidJson(String),
    UnsupportedSchemaVersion(u32),
    EmptyPresets,
    TooManyPresets {
        count: usize,
        limit: usize,
    },
    TooManyFields {
        preset_id: String,
        count: usize,
        limit: usize,
    },
    InvalidIdentifier {
        path: String,
        value: String,
    },
    InvalidRevision(String),
    InvalidLocale {
        path: String,
        locale: String,
    },
    TooManyLabels {
        path: String,
        count: usize,
        limit: usize,
    },
    MissingDefaultLocaleLabel {
        path: String,
        locale: String,
    },
    EmptyLabel {
        path: String,
        locale: String,
    },
    LabelTooLong {
        path: String,
        locale: String,
        chars: usize,
        limit: usize,
    },
    DuplicatePresetId(String),
    DuplicateFieldId {
        preset_id: String,
        field_id: String,
    },
    MissingNameField(String),
    InvalidNameField(String),
}

impl fmt::Display for ContractError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DocumentTooLarge { bytes, limit } => {
                write!(formatter, "document is {bytes} bytes; maximum is {limit}")
            }
            Self::InvalidJson(message) => write!(formatter, "invalid metahub JSON: {message}"),
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "unsupported metahub schema version: {version}")
            }
            Self::EmptyPresets => formatter.write_str("metahub must contain at least one preset"),
            Self::TooManyPresets { count, limit } => {
                write!(formatter, "metahub has {count} presets; maximum is {limit}")
            }
            Self::TooManyFields {
                preset_id,
                count,
                limit,
            } => write!(
                formatter,
                "preset `{preset_id}` has {count} fields; maximum is {limit}"
            ),
            Self::InvalidIdentifier { path, value } => {
                write!(formatter, "invalid identifier at {path}: `{value}`")
            }
            Self::InvalidRevision(revision) => {
                write!(formatter, "invalid metahub revision: `{revision}`")
            }
            Self::InvalidLocale { path, locale } => {
                write!(formatter, "invalid locale `{locale}` at {path}")
            }
            Self::TooManyLabels { path, count, limit } => {
                write!(
                    formatter,
                    "{path} has {count} locale labels; maximum is {limit}"
                )
            }
            Self::MissingDefaultLocaleLabel { path, locale } => {
                write!(formatter, "{path} is missing the default locale `{locale}`")
            }
            Self::EmptyLabel { path, locale } => {
                write!(formatter, "{path} has an empty label for locale `{locale}`")
            }
            Self::LabelTooLong {
                path,
                locale,
                chars,
                limit,
            } => write!(
                formatter,
                "{path} label for `{locale}` has {chars} characters; maximum is {limit}"
            ),
            Self::DuplicatePresetId(id) => write!(formatter, "duplicate preset ID `{id}`"),
            Self::DuplicateFieldId {
                preset_id,
                field_id,
            } => write!(
                formatter,
                "preset `{preset_id}` has duplicate field ID `{field_id}`"
            ),
            Self::MissingNameField(preset_id) => {
                write!(
                    formatter,
                    "preset `{preset_id}` must declare a `name` field"
                )
            }
            Self::InvalidNameField(preset_id) => write!(
                formatter,
                "preset `{preset_id}` must declare `name` as required, searchable text"
            ),
        }
    }
}

impl std::error::Error for ContractError {}

impl MetahubManifest {
    pub fn parse(document: &str) -> Result<Self, ContractError> {
        if document.len() > MAX_DOCUMENT_BYTES {
            return Err(ContractError::DocumentTooLarge {
                bytes: document.len(),
                limit: MAX_DOCUMENT_BYTES,
            });
        }

        let manifest: Self = serde_json::from_str(document)
            .map_err(|error| ContractError::InvalidJson(error.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), ContractError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(ContractError::UnsupportedSchemaVersion(self.schema_version));
        }

        validate_identifier("metahub_id", &self.metahub_id)?;
        validate_revision(&self.revision)?;
        validate_locale("default_locale", &self.default_locale)?;

        if self.presets.is_empty() {
            return Err(ContractError::EmptyPresets);
        }
        if self.presets.len() > MAX_PRESETS {
            return Err(ContractError::TooManyPresets {
                count: self.presets.len(),
                limit: MAX_PRESETS,
            });
        }

        let mut preset_ids = HashSet::with_capacity(self.presets.len());
        for preset in &self.presets {
            validate_identifier("preset.id", &preset.id)?;
            if !preset_ids.insert(&preset.id) {
                return Err(ContractError::DuplicatePresetId(preset.id.clone()));
            }
            validate_labels(
                &format!("preset `{}`", preset.id),
                &preset.labels,
                &self.default_locale,
            )?;

            if preset.fields.is_empty() {
                return Err(ContractError::MissingNameField(preset.id.clone()));
            }
            if preset.fields.len() > MAX_FIELDS_PER_PRESET {
                return Err(ContractError::TooManyFields {
                    preset_id: preset.id.clone(),
                    count: preset.fields.len(),
                    limit: MAX_FIELDS_PER_PRESET,
                });
            }

            let mut field_ids = HashSet::with_capacity(preset.fields.len());
            let mut name_field = None;
            for field in &preset.fields {
                validate_identifier(&format!("preset `{}` field.id", preset.id), &field.id)?;
                if !field_ids.insert(&field.id) {
                    return Err(ContractError::DuplicateFieldId {
                        preset_id: preset.id.clone(),
                        field_id: field.id.clone(),
                    });
                }
                validate_labels(
                    &format!("preset `{}` field `{}`", preset.id, field.id),
                    &field.labels,
                    &self.default_locale,
                )?;
                if field.id == "name" {
                    name_field = Some(field);
                }
            }

            let Some(name_field) = name_field else {
                return Err(ContractError::MissingNameField(preset.id.clone()));
            };
            if name_field.field_type != FieldType::Text
                || !name_field.required
                || !name_field.searchable
            {
                return Err(ContractError::InvalidNameField(preset.id.clone()));
            }
        }

        Ok(())
    }
}

fn validate_identifier(path: &str, value: &str) -> Result<(), ContractError> {
    let bytes = value.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= MAX_ID_BYTES
        && bytes[0].is_ascii_lowercase()
        && bytes[1..].iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
        });
    if valid {
        Ok(())
    } else {
        Err(ContractError::InvalidIdentifier {
            path: path.to_owned(),
            value: value.to_owned(),
        })
    }
}

fn validate_revision(revision: &str) -> Result<(), ContractError> {
    let valid = !revision.is_empty()
        && revision.len() <= MAX_REVISION_BYTES
        && revision
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_' | b'+'));
    if valid {
        Ok(())
    } else {
        Err(ContractError::InvalidRevision(revision.to_owned()))
    }
}

fn validate_locale(path: &str, locale: &str) -> Result<(), ContractError> {
    let mut subtags = locale.split('-');
    let primary = subtags.next().unwrap_or_default();
    let valid_primary =
        (2..=8).contains(&primary.len()) && primary.bytes().all(|byte| byte.is_ascii_alphabetic());
    let valid_subtags = subtags.all(|subtag| {
        (1..=8).contains(&subtag.len()) && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
    });

    if locale.len() <= MAX_LOCALE_BYTES && valid_primary && valid_subtags {
        Ok(())
    } else {
        Err(ContractError::InvalidLocale {
            path: path.to_owned(),
            locale: locale.to_owned(),
        })
    }
}

fn validate_labels(
    path: &str,
    labels: &BTreeMap<String, String>,
    default_locale: &str,
) -> Result<(), ContractError> {
    if labels.len() > MAX_LABELS_PER_OBJECT {
        return Err(ContractError::TooManyLabels {
            path: path.to_owned(),
            count: labels.len(),
            limit: MAX_LABELS_PER_OBJECT,
        });
    }
    if !labels.contains_key(default_locale) {
        return Err(ContractError::MissingDefaultLocaleLabel {
            path: path.to_owned(),
            locale: default_locale.to_owned(),
        });
    }

    for (locale, label) in labels {
        validate_locale(path, locale)?;
        if label.trim().is_empty() {
            return Err(ContractError::EmptyLabel {
                path: path.to_owned(),
                locale: locale.clone(),
            });
        }
        let chars = label.chars().count();
        if chars > MAX_LABEL_CHARS {
            return Err(ContractError::LabelTooLong {
                path: path.to_owned(),
                locale: locale.clone(),
                chars,
                limit: MAX_LABEL_CHARS,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_DOCUMENT: &str = include_str!("../../../metahubs/collections-basic/metahub.json");

    fn valid_manifest() -> MetahubManifest {
        MetahubManifest::parse(VALID_DOCUMENT).expect("sample metahub should be valid")
    }

    #[test]
    fn parses_three_localized_common_presets() {
        let manifest = valid_manifest();

        assert_eq!(manifest.schema_version, SCHEMA_VERSION);
        assert_eq!(manifest.default_locale, "ru");
        assert_eq!(
            manifest
                .presets
                .iter()
                .map(|preset| preset.id.as_str())
                .collect::<Vec<_>>(),
            ["coins", "banknotes", "stamps"]
        );
        assert!(manifest.presets.iter().all(|preset| {
            preset.fields.iter().any(|field| {
                field.id == "name"
                    && field.field_type == FieldType::Text
                    && field.required
                    && field.searchable
            })
        }));
    }

    #[test]
    fn rejects_unknown_top_level_keys_instead_of_ignoring_them() {
        let document = VALID_DOCUMENT.replacen(
            "\"schema_version\": 1,",
            "\"schema_version\": 1,\n  \"script\": \"do not run\",",
            1,
        );

        assert!(matches!(
            MetahubManifest::parse(&document),
            Err(ContractError::InvalidJson(_))
        ));
    }

    #[test]
    fn rejects_unsupported_field_types() {
        let document = VALID_DOCUMENT.replacen("\"type\": \"text\"", "\"type\": \"script\"", 1);

        assert!(matches!(
            MetahubManifest::parse(&document),
            Err(ContractError::InvalidJson(_))
        ));
    }

    #[test]
    fn rejects_unsupported_schema_versions() {
        let document = VALID_DOCUMENT.replacen("\"schema_version\": 1", "\"schema_version\": 2", 1);

        assert_eq!(
            MetahubManifest::parse(&document).unwrap_err(),
            ContractError::UnsupportedSchemaVersion(2)
        );
    }

    #[test]
    fn rejects_duplicate_field_ids() {
        let mut manifest = valid_manifest();
        let duplicate = manifest.presets[0].fields[0].clone();
        manifest.presets[0].fields.push(duplicate);

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::DuplicateFieldId { .. })
        ));
    }

    #[test]
    fn rejects_missing_default_locale_labels() {
        let mut manifest = valid_manifest();
        manifest.presets[0].labels.remove("ru");

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::MissingDefaultLocaleLabel { .. })
        ));
    }

    #[test]
    fn rejects_invalid_identifiers() {
        let mut manifest = valid_manifest();
        manifest.presets[0].fields[0].id = "not valid".to_owned();

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::InvalidIdentifier { .. })
        ));
    }

    #[test]
    fn rejects_invalid_locale_tags() {
        let mut manifest = valid_manifest();
        manifest.presets[0]
            .labels
            .insert("r@".to_owned(), "Bad locale".to_owned());

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::InvalidLocale { .. })
        ));
    }

    #[test]
    fn rejects_too_many_locale_labels() {
        let mut manifest = valid_manifest();
        for locale in ["aa", "ab", "ac", "ad", "ae", "af", "ag"] {
            manifest.presets[0]
                .labels
                .insert(locale.to_owned(), "Extra label".to_owned());
        }

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::TooManyLabels { .. })
        ));
    }

    #[test]
    fn rejects_overlong_labels() {
        let mut manifest = valid_manifest();
        manifest.presets[0]
            .labels
            .insert("ru".to_owned(), "я".repeat(MAX_LABEL_CHARS + 1));

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::LabelTooLong { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_preset_ids() {
        let mut manifest = valid_manifest();
        manifest.presets[1].id = manifest.presets[0].id.clone();

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::DuplicatePresetId(_))
        ));
    }

    #[test]
    fn rejects_missing_name_field() {
        let mut manifest = valid_manifest();
        manifest.presets[0]
            .fields
            .retain(|field| field.id != "name");

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::MissingNameField(_))
        ));
    }

    #[test]
    fn rejects_empty_preset_list() {
        let mut manifest = valid_manifest();
        manifest.presets.clear();

        assert_eq!(manifest.validate(), Err(ContractError::EmptyPresets));
    }

    #[test]
    fn rejects_invalid_revision_tokens() {
        let mut manifest = valid_manifest();
        manifest.revision = "not a revision".to_owned();

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::InvalidRevision(_))
        ));
    }

    #[test]
    fn rejects_a_name_field_that_is_not_required_searchable_text() {
        let mut manifest = valid_manifest();
        let name = manifest.presets[0]
            .fields
            .iter_mut()
            .find(|field| field.id == "name")
            .expect("sample has a name field");
        name.searchable = false;

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::InvalidNameField(_))
        ));
    }

    #[test]
    fn rejects_documents_over_the_byte_limit_before_parsing() {
        let document = format!(
            "{}{}",
            VALID_DOCUMENT,
            " ".repeat(MAX_DOCUMENT_BYTES - VALID_DOCUMENT.len() + 1)
        );

        assert!(matches!(
            MetahubManifest::parse(&document),
            Err(ContractError::DocumentTooLarge { .. })
        ));
    }

    #[test]
    fn rejects_too_many_presets() {
        let mut manifest = valid_manifest();
        while manifest.presets.len() <= MAX_PRESETS {
            let mut extra = manifest.presets[0].clone();
            extra.id = format!("preset-{}", manifest.presets.len());
            manifest.presets.push(extra);
        }

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::TooManyPresets { .. })
        ));
    }

    #[test]
    fn rejects_too_many_fields_in_a_preset() {
        let mut manifest = valid_manifest();
        let preset = &mut manifest.presets[0];
        while preset.fields.len() <= MAX_FIELDS_PER_PRESET {
            let mut extra = preset.fields[1].clone();
            extra.id = format!("extra-{}", preset.fields.len());
            preset.fields.push(extra);
        }

        assert!(matches!(
            manifest.validate(),
            Err(ContractError::TooManyFields { .. })
        ));
    }
}
