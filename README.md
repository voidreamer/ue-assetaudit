# ue-assetaudit

A fast CLI tool for auditing Unreal Engine project assets. Scans `.uasset` and `.umap` files to find issues before they become problems.

Written in Rust for speed — audits 10,000+ assets in seconds.

## What It Finds

### Size & Performance
- **Oversized textures** — Textures exceeding configurable resolution limits (default: 4096x4096)
- **Uncompressed assets** — Large assets without compression enabled
- **Duplicate assets** — Files with identical content hashes in different locations
- **Unused assets** — Assets not referenced by any map or blueprint (requires dependency scan)

### Naming & Organization
- **Naming convention violations** — Checks against configurable prefix rules (e.g., `T_` for textures, `SM_` for static meshes, `M_` for materials)
- **Misplaced assets** — Assets not in their expected content directory
- **Empty folders** — Content directories with no assets

### References & Dependencies
- **Broken references** — Assets pointing to paths that don't exist
- **Circular dependencies** — Dependency cycles between assets
- **Cross-module references** — Unexpected references across plugin/module boundaries

## Install

```bash
cargo install ue-assetaudit
```

Or build from source:

```bash
git clone https://github.com/voidreamer/ue-assetaudit
cd ue-assetaudit
cargo build --release
```

## Usage

```bash
# Audit entire project
ue-assetaudit /path/to/MyProject/Content

# Check specific rules only
ue-assetaudit /path/to/Content --rules naming,size

# Output as JSON (for CI integration)
ue-assetaudit /path/to/Content --format json

# Custom config
ue-assetaudit /path/to/Content --config audit.toml

# Check a single directory
ue-assetaudit /path/to/Content/Characters --recursive
```

## Configuration

Create an `audit.toml` in your project root:

```toml
[naming]
# Prefix rules: asset_type = "required_prefix"
texture = "T_"
static_mesh = "SM_"
skeletal_mesh = "SK_"
material = "M_"
material_instance = "MI_"
blueprint = "BP_"
animation = "A_"
particle_system = "PS_"
widget = "WBP_"
sound_cue = "SC_"
sound_wave = "SW_"

[size]
max_texture_resolution = 4096
max_asset_size_mb = 512
warn_asset_size_mb = 100

[structure]
# Expected directory layout
textures = "Content/Textures"
meshes = "Content/Meshes"
materials = "Content/Materials"
blueprints = "Content/Blueprints"

[ignore]
# Glob patterns to skip
paths = [
    "Content/Developers/*",
    "Content/ThirdParty/*",
    "Content/__ExternalActors__/*",
]
```

## Output

```
ue-assetaudit v0.1.0 — scanning Content/

  WARN  T_Hero_Diffuse.uasset — texture 8192x8192 exceeds max 4096x4096
  WARN  rock_albedo.uasset — missing prefix (expected T_ for texture)
  ERR   BP_Enemy.uasset — broken ref: /Game/Characters/Meshes/SK_Enemy_Old
  WARN  SM_Tree_01.uasset — duplicate of SM_Tree_01_copy.uasset (same hash)
  INFO  Content/OldAssets/ — 23 unreferenced assets (142 MB)

Scanned 3,847 assets in 1.2s
  2 errors, 14 warnings, 1 info
```

## CI Integration

```yaml
# GitHub Actions
- name: Audit UE Assets
  run: |
    cargo install ue-assetaudit
    ue-assetaudit Content/ --format json --fail-on error > audit-report.json
```

## How It Works

The tool reads `.uasset` file headers directly (no Unreal Engine installation required). It parses the UE4/UE5 package format to extract:

- Asset type and class
- Import/export tables (for dependency analysis)
- Thumbnail and bulk data sizes
- Name tables (for naming checks)

Reference scanning builds a dependency graph in memory, enabling cycle detection and unused asset identification.

## Requirements

- Rust 1.70+
- Works on macOS, Linux, and Windows
- No Unreal Engine installation needed

## License

MIT
