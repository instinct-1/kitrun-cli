use crate::model::HARNESSES;
use anyhow::{Context, Result, bail};
use glob::{MatchOptions, Pattern};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum ContentKind {
    Skill,
    Hook,
    Instruction,
}

impl ContentKind {
    fn label(self) -> &'static str {
        match self {
            Self::Skill => "skill",
            Self::Hook => "hook",
            Self::Instruction => "instruction",
        }
    }

    fn is_entry(self, path: &Path) -> bool {
        match self {
            Self::Skill => {
                path.is_dir()
                    && (path.join("SKILL.md").is_file()
                        || HARNESSES
                            .iter()
                            .any(|variant| path.join(variant).join("SKILL.md").is_file()))
            }
            Self::Hook => {
                path.is_dir() && HARNESSES.iter().any(|harness| path.join(harness).is_dir())
            }
            Self::Instruction => path.extension().is_some_and(|ext| ext == "md") && path.is_file(),
        }
    }
}

/// Selectable names relative to one configured content root, in expansion order.
pub(crate) struct ContentIndex {
    paths: BTreeSet<String>,
    kind: ContentKind,
}

impl ContentIndex {
    pub fn discover(root: &Path, kind: ContentKind) -> Result<Self> {
        let mut index = Self {
            paths: BTreeSet::new(),
            kind,
        };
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
            if path
                .file_name()
                .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
            {
                continue;
            }
            if self.kind.is_entry(&path) {
                let relative = path
                    .strip_prefix(root)?
                    .to_str()
                    .context("content path is not UTF-8")?;
                let name = if self.kind == ContentKind::Instruction {
                    relative.strip_suffix(".md").unwrap()
                } else {
                    relative
                };
                self.paths.insert(name.to_owned());
            } else if path.is_dir() {
                self.visit(root, &path, ancestors)?;
            }
        }
        ancestors.remove(&canonical);
        Ok(())
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.paths.iter().map(String::as_str)
    }

    pub fn named(&self, name: &str) -> impl Iterator<Item = &String> {
        self.paths
            .iter()
            .filter(move |p| p.rsplit('/').next() == Some(name))
    }

    pub fn resolve(&self, selector: &str) -> Result<Vec<&String>> {
        let kind = self.kind.label();
        let stripped = selector
            .strip_prefix(kind)
            .and_then(|rest| rest.strip_prefix(':'));
        let text = stripped.unwrap_or(selector);
        let pattern = text.strip_prefix("./").unwrap_or(text);
        let glob = pattern.contains(['*', '?', '[']);
        if pattern
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
            || pattern.contains('\\')
        {
            bail!("invalid {kind} selector {selector:?}");
        }
        let by_path = glob || text.contains('/');
        if by_path && self.kind == ContentKind::Skill && stripped.is_none() {
            bail!("use skill:{text} to select a skill path or pattern");
        }
        if glob {
            let matcher =
                Pattern::new(pattern).with_context(|| format!("invalid {kind} glob {selector}"))?;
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
                bail!("no {kind} entries match {selector}");
            }
            return Ok(hits);
        }
        if by_path {
            return Ok(vec![
                self.paths
                    .get(pattern)
                    .with_context(|| format!("{kind} path {selector} not found"))?,
            ]);
        }
        let hits: Vec<_> = self.named(pattern).collect();
        if hits.len() > 1 {
            let choices: Vec<_> = hits
                .iter()
                .map(|p| {
                    if p.contains('/') {
                        format!("{kind}:{p}")
                    } else {
                        format!("{kind}:./{p}")
                    }
                })
                .collect();
            bail!(
                "ambiguous {kind} {pattern}: choose {}",
                choices.join(" or ")
            );
        }
        Ok(hits)
    }
}
