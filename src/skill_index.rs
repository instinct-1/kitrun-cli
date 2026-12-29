use crate::model::HARNESSES;
use anyhow::{Context, Result, bail};
use glob::{MatchOptions, Pattern};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// Relative paths to personal skills. Native and repository discovery remain harness-specific.
#[derive(Default)]
pub(crate) struct SkillIndex {
    paths: BTreeSet<String>,
}

impl SkillIndex {
    pub fn discover(root: &Path) -> Result<Self> {
        let mut index = Self::default();
        if root.is_dir() {
            index.visit(root, root, &mut BTreeSet::new())?;
        }
        Ok(index)
    }

    fn visit(&mut self, root: &Path, dir: &Path, ancestors: &mut BTreeSet<PathBuf>) -> Result<()> {
        let canonical = fs::canonicalize(dir)?;
        if !ancestors.insert(canonical.clone()) {
            return Ok(());
        }
        for entry in fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
            let path = entry?.path();
            if !path.is_dir()
                || path
                    .file_name()
                    .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
            {
                continue;
            }
            if path.join("SKILL.md").is_file()
                || HARNESSES
                    .iter()
                    .any(|variant| path.join(variant).join("SKILL.md").is_file())
            {
                let relative = path
                    .strip_prefix(root)?
                    .to_str()
                    .context("skill path is not UTF-8")?;
                self.paths.insert(relative.to_owned());
            } else {
                self.visit(root, &path, ancestors)?;
            }
        }
        ancestors.remove(&canonical);
        Ok(())
    }

    pub fn named(&self, name: &str) -> impl Iterator<Item = &String> {
        self.paths
            .iter()
            .filter(move |p| p.rsplit('/').next() == Some(name))
    }

    pub fn resolve(&self, selector: &str) -> Result<Vec<&String>> {
        let explicit = selector.starts_with("skill:");
        let text = selector.strip_prefix("skill:").unwrap_or(selector);
        let pattern = text.strip_prefix("./").unwrap_or(text);
        let glob = pattern.contains(['*', '?', '[']);
        if pattern
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
            || pattern.contains('\\')
        {
            bail!("invalid skill selector {selector:?}");
        }
        let by_path = glob || text.contains('/');
        if by_path && !explicit {
            bail!("use skill:{text} to select a skill path or pattern");
        }
        if glob {
            let matcher =
                Pattern::new(pattern).with_context(|| format!("invalid skill glob {selector}"))?;
            let options = MatchOptions {
                require_literal_separator: true,
                ..MatchOptions::new()
            };
            let hits: Vec<_> = self
                .paths
                .iter()
                .filter(|p| matcher.matches_with(p, options))
                .collect();
            if hits.is_empty() {
                bail!("no skills match {selector}");
            }
            return Ok(hits);
        }
        if by_path {
            return Ok(vec![
                self.paths
                    .get(pattern)
                    .with_context(|| format!("skill path {selector} not found"))?,
            ]);
        }
        let hits: Vec<_> = self.named(pattern).collect();
        if hits.len() > 1 {
            let choices: Vec<_> = hits
                .iter()
                .map(|p| {
                    if p.contains('/') {
                        format!("skill:{p}")
                    } else {
                        format!("skill:./{p}")
                    }
                })
                .collect();
            bail!("ambiguous skill {pattern}: choose {}", choices.join(" or "));
        }
        Ok(hits)
    }
}
