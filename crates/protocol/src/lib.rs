//! Process/artifact contract only: no frontend, MIR, or cartridge dependencies.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};
mod bytes;
pub mod debug;
mod enum_wire;
pub mod executable;
pub mod link;
pub mod object;
pub use ond_interface as interface;

pub const REVISION: u32 = 14;
pub const TARGET: &str = "kagura-v1";
pub const ABI: &str = "ond-kagura-v4";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub revision: u32,
    pub target: String,
    pub abi: String,
}
impl Default for Contract {
    fn default() -> Self {
        Self {
            revision: REVISION,
            target: TARGET.into(),
            abi: ABI.into(),
        }
    }
}
impl Contract {
    pub fn validate(&self) -> Result<(), String> {
        if self.revision < REVISION && self.target == TARGET {
            return Err(format!(
                "unsupported Ond contract revision {} (expected {REVISION}); rebuild with the current compiler",
                self.revision
            ));
        }
        if self != &Self::default() {
            return Err(format!("unsupported Ond contract: {self:?}"));
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgramMetadata {
    pub entry_symbol: String,
    pub initializers: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactRef {
    pub package: String,
    pub build_id: String,
    pub path: PathBuf,
    pub content_hash: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageArtifact {
    pub interface: ond_interface::Interface,
    pub contract: Contract,
    pub compiler_id: String,
    pub package: String,
    pub build_id: String,
    #[serde(deserialize_with = "crate::unique_map")]
    pub dependencies: BTreeMap<String, String>,
    pub imports: Vec<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub initializer: Option<String>,
    pub object: object::Object,
    pub debug: debug::DebugObject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub escape_summary: Option<EscapeSummary>,
}

pub const ESCAPE_SUMMARY_POINTER_VERSION: u32 = 1;
pub const ESCAPE_SUMMARY_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize)]
pub struct EscapeSummary {
    pub version: u32,
    pub noescape: BTreeMap<String, Vec<u32>>,
}

impl<'de> Deserialize<'de> for EscapeSummary {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Current {
            #[serde(deserialize_with = "escape_version::<true, _>")]
            version: u32,
            #[serde(deserialize_with = "unique_map")]
            noescape: BTreeMap<String, Vec<u32>>,
        }
        #[derive(Deserialize)]
        struct Future {
            #[serde(deserialize_with = "escape_version::<false, _>")]
            version: u32,
        }
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Wire {
            Current(Current),
            Future(Future),
        }
        match Wire::deserialize(deserializer)? {
            Wire::Current(summary) => {
                if summary.noescape.iter().any(|(name, indices)| {
                    name.is_empty() || indices.windows(2).any(|pair| pair[0] >= pair[1])
                }) {
                    return Err(serde::de::Error::custom("invalid escape summary entries"));
                }
                Ok(Self {
                    version: summary.version,
                    noescape: summary.noescape,
                })
            }
            Wire::Future(summary) => Ok(Self {
                version: summary.version,
                noescape: BTreeMap::new(),
            }),
        }
    }
}

fn escape_version<'de, const CURRENT: bool, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<u32, D::Error> {
    let version = u32::deserialize(d)?;
    if matches!(
        version,
        ESCAPE_SUMMARY_POINTER_VERSION | ESCAPE_SUMMARY_VERSION
    ) == CURRENT
    {
        Ok(version)
    } else {
        Err(serde::de::Error::custom("invalid escape summary version"))
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompilationManifest {
    pub contract: Contract,
    pub compiler_id: String,
    /// Deterministic Object order, separate from initialization order.
    pub packages: Vec<ArtifactRef>,
    pub program: ProgramMetadata,
}

pub(crate) fn required_nullable<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(d)
}

pub(crate) fn unique_map<'de, D, T>(d: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Unique<T>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Unique<T> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map with unique keys")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if result.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate map key"));
                }
            }
            Ok(result)
        }
    }
    d.deserialize_map(Unique(std::marker::PhantomData))
}
