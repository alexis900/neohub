//! Repository checks that are not part of the build.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use anyhow::{Context, Result};

fn main() -> Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("workspace root")?
        .to_path_buf();
    let allowlist = allowlist(&root.join("docs/architecture/modules.toml"))?;
    let known: BTreeSet<&str> = allowlist.keys().map(String::as_str).collect();

    for (module, allowed) in &allowlist {
        let manifest = root.join("crates").join(module).join("Cargo.toml");
        let content = std::fs::read_to_string(&manifest)
            .with_context(|| format!("cannot read {}", manifest.display()))?;
        let document: toml::Value = toml::from_str(&content)?;
        let Some(dependencies) = document.get("dependencies").and_then(toml::Value::as_table)
        else {
            continue;
        };
        for dependency in dependencies.keys() {
            if known.contains(dependency.as_str()) && !allowed.contains(dependency) {
                anyhow::bail!("{module} depends on {dependency}, which is not allowed");
            }
        }
    }
    println!("architecture: ok");
    Ok(())
}

fn allowlist(path: &PathBuf) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let document: toml::Value = toml::from_str(&content)?;
    let modules = document
        .get("modules")
        .and_then(toml::Value::as_table)
        .context("missing [modules] table")?;
    let mut allowlist = BTreeMap::new();
    for (name, value) in modules {
        let allowed = value
            .as_array()
            .context("module allowlist must be an array")?
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .context("module names must be strings")
            })
            .collect::<Result<BTreeSet<_>>>()?;
        allowlist.insert(name.clone(), allowed);
    }
    Ok(allowlist)
}
