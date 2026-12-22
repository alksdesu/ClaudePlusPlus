use std::path::Path;

use anyhow::{ensure, Context, Result};

use crate::computer_use::{asar, assets::Resources, native::Selection, rules};

const MAIN: &str = "Contents/Resources/app.asar";
pub(super) const PACKED: &str = "Contents/Resources/ion-dist.asar";

pub(super) fn native_fast(version: &str) -> bool {
    version.split('.').next().and_then(|v| v.parse::<u32>().ok()).is_some_and(|v| v >= 18)
}

fn platform(app: &Path) -> Result<rules::Platform> {
    let info = super::plist_at(app)?;
    let version = info.as_dictionary()
        .and_then(|d| d.get("CFBundleShortVersionString"))
        .and_then(plist::Value::as_string).context("缺少 Desktop 版本")?;
    if native_fast(version) {
        bounded(app, &app.join(PACKED))?;
        Ok(rules::Platform::MacosNative)
    } else {
        Ok(rules::Platform::Macos)
    }
}

fn bounded(root: &Path, path: &Path) -> Result<()> {
    ensure!(
        !path.is_symlink() && path.canonicalize()?.starts_with(root.canonicalize()?),
        "原生资源路径越界"
    );
    Ok(())
}

pub(super) fn selection(app: &Path) -> Result<Selection> {
    let main = app.join(MAIN);
    bounded(app, &main)?;
    let platform = platform(app)?;
    let mut selected = asar::rules_selection(&main, platform)?;
    asar::validate_rules(&main, platform)?;
    let mut renderer = Resources::at(app.join("Contents/Resources"))?;
    let (_, fast) = renderer.fast_state()?.context("未找到 Fast 状态入口")?;
    ensure!(
        rules::fast_state_installed(&fast)? == selected.fast_mode_status,
        "Fast 原生开关与主进程映射不一致"
    );
    if !selected.fast_mode_status {
        rules::patch_fast_state(&fast)?;
    }
    let (_, lookup) = renderer.fast_model_lookup()?.context("未找到 Fast 模型查找入口")?;
    let lookup_installed = rules::fast_model_lookup_installed(&lookup)?;
    ensure!(!lookup_installed || selected.fast_mode_status, "Fast 模型查找与主进程状态不一致");
    if !lookup_installed {
        rules::patch_fast_model_lookup(&lookup)?;
    }
    let (_, language) = renderer.language()?.context("未找到语言入口")?;
    selected.chinese = rules::language_installed(&language)?;
    if !selected.chinese {
        rules::patch_language(&language)?;
    }
    ensure!(
        selected.chinese == renderer.catalogs_present()?,
        "中文词典与语言入口状态不一致"
    );
    Ok(selected)
}

pub(super) fn fast_needs_upgrade(app: &Path) -> Result<bool> {
    if asar::fast_upgrade_needed(&app.join(MAIN), platform(app)?)? { return Ok(true); }
    let (_, lookup) = Resources::at(app.join("Contents/Resources"))?
        .fast_model_lookup()?.context("未找到 Fast 模型查找入口")?;
    Ok(!rules::fast_model_lookup_installed(&lookup)?)
}

pub(super) fn needs_upgrade(app: &Path, selected: Selection) -> Result<bool> {
    Ok(selected.fast_mode_status && fast_needs_upgrade(app)?
        || selected.chinese && Resources::at(app.join("Contents/Resources"))?.catalogs_need_upgrade()?)
}

pub(super) fn patch(app: &Path, selected: Selection) -> Result<()> {
    ensure!(selection(app)?.is_empty(), "必须从官方基线组合原生补丁");
    asar::patch_with_rules(&app.join(MAIN), platform(app)?, selected)?;
    Resources::at(app.join("Contents/Resources"))?.apply(selected, app)?;
    ensure!(selection(app)? == selected, "原生功能组合回读验证失败");
    ensure!(!needs_upgrade(app, selected)?, "未能完整更新原生补丁");
    Ok(())
}
