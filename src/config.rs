use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Deserialize, Default)]
pub struct AuditConfig {
    #[serde(default)]
    pub naming: NamingConfig,
    #[serde(default)]
    pub size: SizeConfig,
    #[serde(default)]
    pub structure: StructureConfig,
    #[serde(default)]
    pub ignore: IgnoreConfig,
}

#[derive(Debug, Deserialize)]
pub struct NamingConfig {
    #[serde(flatten)]
    pub prefixes: HashMap<String, String>,
}

impl Default for NamingConfig {
    fn default() -> Self {
        let mut prefixes = HashMap::new();
        prefixes.insert("texture".into(), "T_".into());
        prefixes.insert("static_mesh".into(), "SM_".into());
        prefixes.insert("skeletal_mesh".into(), "SK_".into());
        prefixes.insert("material".into(), "M_".into());
        prefixes.insert("material_instance".into(), "MI_".into());
        prefixes.insert("blueprint".into(), "BP_".into());
        prefixes.insert("animation".into(), "A_".into());
        prefixes.insert("particle_system".into(), "PS_".into());
        prefixes.insert("widget".into(), "WBP_".into());
        prefixes.insert("sound_cue".into(), "SC_".into());
        prefixes.insert("sound_wave".into(), "SW_".into());
        Self { prefixes }
    }
}

#[derive(Debug, Deserialize)]
pub struct SizeConfig {
    pub max_texture_resolution: u32,
    pub max_asset_size_mb: u64,
    pub warn_asset_size_mb: u64,
}

impl Default for SizeConfig {
    fn default() -> Self {
        Self {
            max_texture_resolution: 4096,
            max_asset_size_mb: 512,
            warn_asset_size_mb: 100,
        }
    }
}

#[derive(Debug, Deserialize, Default)]
pub struct StructureConfig {
    #[serde(default)]
    pub textures: Option<String>,
    #[serde(default)]
    pub meshes: Option<String>,
    #[serde(default)]
    pub materials: Option<String>,
    #[serde(default)]
    pub blueprints: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct IgnoreConfig {
    #[serde(default)]
    pub paths: Vec<String>,
}

impl AuditConfig {
    pub fn from_file(path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let config: AuditConfig = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn should_ignore(&self, path: &Path) -> bool {
        let path_str = path.to_string_lossy();
        self.ignore.paths.iter().any(|pattern| {
            glob::Pattern::new(pattern)
                .map(|p| p.matches(&path_str))
                .unwrap_or(false)
        })
    }
}
