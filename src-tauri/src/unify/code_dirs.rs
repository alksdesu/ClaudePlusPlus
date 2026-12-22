//! Desktop rejects links at private Code paths on Windows and macOS.
//! A Code plan never enters the link-based merge or the background watcher.
use super::{mtime_ms, paths_equal, PoolCombo, PoolKind, UnifyPlan};
use crate::link;
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[cfg(windows)]
fn linked(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(target_os = "macos")]
fn linked(meta: &fs::Metadata) -> bool {
    meta.is_symlink()
}

fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !linked(&m))
}

// The profile, pool, account and organization must be real directories. Never copy
// from an arbitrary junction target, even if a .bak directory is present.
fn real_combo(combo: &PoolCombo) -> bool {
    combo.pool == PoolKind::Code
        && !combo.is_junction
        && combo.path.ancestors().take(4).all(plain_dir)
}

fn legacy_target<'a>(combo: &PoolCombo, combos: &'a [PoolCombo]) -> Option<&'a Path> {
    let parent = combo.path.parent()?;
    if !combo.is_junction || !parent.ancestors().take(3).all(plain_dir) {
        return None;
    }
    let target = link::target(&combo.path)?;
    if !paths_equal(&target, combo.junction_target.as_deref()?) {
        return None;
    }
    let real = combos
        .iter()
        .find(|c| paths_equal(&target, &c.path) && real_combo(c))?;
    let prefix = format!("{}.bak-", combo.org_id);
    let backed_up = fs::read_dir(parent).ok()?.flatten().any(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .strip_prefix(&prefix)
            .is_some_and(|stamp| stamp.parse::<u64>().is_ok())
            && plain_dir(&entry.path())
    });
    backed_up.then_some(real.path.as_path())
}

fn profile_priority(combo: &PoolCombo) -> (u64, bool) {
    let Some(root) = combo.path.ancestors().nth(3) else { return (0, false) };
    #[cfg(windows)]
    { (mtime_ms(&root.join("logs/main.log")), false) }
    #[cfg(target_os = "macos")]
    {
        let log = crate::discovery::profile_log(root);
        let config = root.join("config.json");
        let active = fs::symlink_metadata(&config).ok()
            .filter(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
            .and_then(|_| fs::read(&config).ok())
            .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
            .is_some_and(|v| {
                v["lastKnownAccountUuid"].as_str() == Some(combo.account_id.as_str())
                    && v["lastActiveOrgUuid"].as_str() == Some(combo.org_id.as_str())
            });
        (mtime_ms(&log), active)
    }
}

pub(super) fn plan(combos: &[PoolCombo]) -> Option<UnifyPlan> {
    // Prefer the profile Desktop last used over an inactive, larger store.
    let canonical = combos.iter().filter(|c| real_combo(c)).max_by_key(|c| {
        (
            profile_priority(c),
            mtime_ms(&c.path),
            c.session_count,
            c.tombstone_count,
            std::cmp::Reverse(&c.path),
        )
    })?;
    let (repairable, foreign_junctions) = combos
        .iter()
        .filter(|c| c.pool == PoolKind::Code && !real_combo(c))
        .cloned()
        .partition(|c| legacy_target(c, combos).is_some());
    Some(UnifyPlan {
        pool: PoolKind::Code,
        canonical: canonical.clone(),
        private_dirs: true,
        to_merge: Vec::new(),
        already_unified: Vec::new(),
        repairable,
        foreign_junctions,
    })
}

fn file_digest(path: &Path) -> Result<[u8; 32]> {
    let mut hash = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().into())
}

fn copy_private_tree(source: &Path, dest: &Path) -> Result<()> {
    ensure!(plain_dir(source) && plain_dir(dest), "会话目录不是普通目录");
    for item in fs::read_dir(source)? {
        let item = item?;
        let from = item.path();
        let to = dest.join(item.file_name());
        let meta = fs::symlink_metadata(&from)?;
        ensure!(
            !linked(&meta),
            "会话目录内含链接，已停止复制"
        );
        if meta.is_dir() {
            fs::create_dir(&to)?;
            copy_private_tree(&from, &to)?;
        } else {
            ensure!(meta.is_file(), "会话目录存在特殊文件");
            fs::copy(&from, &to)?;
            ensure!(
                file_digest(&from)? == file_digest(&to)?,
                "会话文件复制校验失败"
            );
        }
    }
    Ok(())
}

fn materialize(combo: &PoolCombo, combos: &[PoolCombo]) -> Result<()> {
    let source = legacy_target(combo, combos).context("链接目标或备份已变化，请重新扫描")?;
    let parent = combo.path.parent().context("缺少账号目录")?;
    let staged = tempfile::Builder::new()
        .prefix(".claudepp-stage-")
        .tempdir_in(parent)?;
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(staged.path(), fs::Permissions::from_mode(0o700))?;
    }
    copy_private_tree(source, staged.path())?;
    ensure!(
        legacy_target(combo, combos) == Some(source),
        "复制期间链接目标已变化"
    );
    replace_link(&combo.path, staged.path())
}

fn replace_link(path: &Path, staged: &Path) -> Result<()> {
    let parked = path.with_file_name(format!(".claudepp-link-{}", uuid::Uuid::new_v4()));
    fs::rename(path, &parked).context("暂存原目录联接")?;
    if let Err(err) = fs::rename(staged, path) {
        fs::rename(&parked, path)
            .with_context(|| format!("切换失败，原联接保留在 {}", parked.display()))?;
        bail!("切换普通目录失败，已恢复原联接：{err}");
    }
    // Only the old junction itself is removed. Its target and .bak-* stay intact.
    link::remove(&parked).context("普通目录已就位，但未能清理暂存联接")?;
    Ok(())
}

pub(super) fn repair(combos: &[PoolCombo]) -> Result<usize> {
    let plan = plan(combos).context("未找到可信的 Code 会话目录")?;
    for combo in &plan.repairable {
        materialize(combo, combos)?;
    }
    Ok(plan.repairable.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::{list_combos, UserDataRoot, CODE_POOL};
    use std::path::PathBuf;

    const ACC: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    const ORG: &str = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

    fn location(base: &Path, label: &str) -> PathBuf {
        base.join(label).join(CODE_POOL).join(ACC).join(ORG)
    }

    fn scan(base: &Path) -> Vec<PoolCombo> {
        ["old", "current"]
            .into_iter()
            .flat_map(|label| {
                list_combos(&UserDataRoot {
                    label: label.into(),
                    path: base.join(label),
                    ant_did: None,
                })
            })
            .collect()
    }

    fn legacy(base: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let real = location(base, "old");
        let linked = location(base, "current");
        let backup = linked.with_file_name(format!("{ORG}.bak-123"));
        fs::create_dir_all(real.join("waiting-input")).unwrap();
        fs::write(real.join("local_a.json"), "latest").unwrap();
        fs::write(real.join("waiting-input/item"), "pending").unwrap();
        fs::create_dir_all(&backup).unwrap();
        fs::write(backup.join("local_a.json"), "older").unwrap();
        link::create(&real, &linked).unwrap();
        (real, linked, backup)
    }

    #[test]
    fn private_dirs_keep_current_entries_and_never_relink_after_repair() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let (real, linked, backup) = legacy(base);
        let combos = scan(base);
        let before = plan(&combos).unwrap();
        assert!(before.to_merge.is_empty() && before.already_unified.is_empty());
        assert_eq!(before.repairable.len(), 1);
        assert_eq!(repair(&combos).unwrap(), 1);
        assert!(plain_dir(&linked));
        assert_eq!(
            fs::read(linked.join("waiting-input/item")).unwrap(),
            b"pending"
        );
        assert_eq!(fs::read(linked.join("local_a.json")).unwrap(), b"latest");
        assert_eq!(fs::read(backup.join("local_a.json")).unwrap(), b"older");
        fs::write(linked.join("local_a.json"), "new turn").unwrap();
        assert_eq!(fs::read(real.join("local_a.json")).unwrap(), b"latest");
        fs::create_dir_all(base.join("current/logs")).unwrap();
        fs::write(base.join("current/logs/main.log"), "active").unwrap();
        fs::write(real.join("local_b.json"), "more").unwrap();
        let after = super::super::plan_unify(&scan(base), PoolKind::Code).unwrap();
        assert_eq!(after.canonical.path, linked);
        assert!(after.to_merge.is_empty() && after.repairable.is_empty());
        assert!(super::super::apply_unify(&after).is_err());
        assert_eq!(repair(&scan(base)).unwrap(), 0);
        assert!(plain_dir(&linked));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_profile_log_and_current_org_take_priority_over_larger_copies() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let support = temp.path().join("Library/Application Support");
        let log = temp.path().join("Library/Logs/current/main.log");
        let (old, linked, _) = legacy(&support);
        fs::create_dir_all(log.parent().unwrap()).unwrap();
        fs::write(log, "active").unwrap();
        fs::write(support.join("current/config.json"), format!(
            r#"{{"lastKnownAccountUuid":"{ACC}","lastActiveOrgUuid":"{ORG}"}}"#
        )).unwrap();
        assert_eq!(repair(&scan(&support)).unwrap(), 1);
        let inactive = linked.with_file_name("cccccccc-cccc-4ccc-8ccc-cccccccccccc");
        fs::create_dir(&inactive).unwrap();
        for dir in [&inactive, &old] {
            for name in ["local_other.json", "local_extra.json"] {
                fs::write(dir.join(name), "old").unwrap();
            }
        }
        let after = plan(&scan(&support)).unwrap();
        assert_eq!(after.canonical.path, linked);
        assert!(after.to_merge.is_empty());
        assert_eq!(fs::metadata(&linked).unwrap().permissions().mode() & 0o777, 0o700);
    }

    #[test]
    fn failed_install_restores_original_link_and_copy_rejects_nested_links() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let (real, linked, backup) = legacy(base);
        assert!(replace_link(&linked, &base.join("missing")).is_err());
        assert!(link::is_link(&linked));
        link::create(&backup, &real.join("unexpected")).unwrap();
        assert!(repair(&scan(base)).is_err());
        assert!(link::is_link(&linked));
        assert_eq!(fs::read(linked.join("local_a.json")).unwrap(), b"latest");
    }

    #[test]
    fn foreign_and_unbacked_links_are_not_converted() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let (_, linked, backup) = legacy(base);
        fs::rename(&backup, base.join("unrelated")).unwrap();
        assert_eq!(repair(&scan(base)).unwrap(), 0);
        fs::create_dir(&backup).unwrap();
        link::remove(&linked).unwrap();
        link::create(&base.join("unrelated"), &linked).unwrap();
        assert_eq!(repair(&scan(base)).unwrap(), 0);
        assert!(link::is_link(&linked));
    }
}
