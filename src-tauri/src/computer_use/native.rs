use serde::{Deserialize, Serialize};

use super::Status;
use anyhow::Result;
// Windows 的非测试构建只走 windows.rs 的校验，这里用不到
#[cfg(any(test, not(windows)))]
use anyhow::ensure;

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Selection {
    pub computer_use: bool,
    pub chinese: bool,
    pub simulators: bool,
    pub prewarm: bool,
    pub fast_mode_status: bool,
}

impl Selection {
    pub fn mask(self) -> u8 {
        u8::from(self.computer_use)
            | (u8::from(self.simulators) << 1)
            | (u8::from(self.prewarm) << 2)
            | (u8::from(self.fast_mode_status) << 3)
    }

    pub fn is_empty(self) -> bool {
        self.mask() == 0 && !self.chinese
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeStatus {
    pub installation: Status,
    pub selection: Selection,
    pub supported_features: Vec<String>,
    pub builtin_prewarm: bool,
    pub update: super::updates::Status,
    pub platform: &'static str,
}

#[cfg(any(windows, target_os = "macos"))]
const EXTENDED: [&str; 4] = ["chinese", "simulators", "prewarm", "fastModeStatus"];

pub fn status() -> Result<NativeStatus> {
    let installation = super::status()?;
    let mut selection = Selection::default();
    #[cfg(target_os = "macos")]
    if installation.state == "installed" || installation.state == "upgradeAvailable" {
        selection = super::macos::selection_at(std::path::Path::new(&installation.app_path))?;
    }
    #[cfg(windows)]
    if matches!(installation.state.as_str(), "installed" | "available" | "upgradeAvailable") {
        selection = super::windows::selection_at()?;
    }
    let mut supported = Vec::new();
    #[cfg(target_os = "macos")]
    let mut builtin_prewarm = false;
    #[cfg(not(target_os = "macos"))]
    let builtin_prewarm = false;
    if installation.supported
        && !matches!(
            installation.state.as_str(),
            "notFound" | "unsupported" | "unmanaged" | "changed" | "recovery"
        )
    {
        supported.push("computerUse".into());
        #[cfg(target_os = "macos")]
        {
            let available = super::macos::supported_selection_at(std::path::Path::new(&installation.app_path))?;
            builtin_prewarm = available.builtin_prewarm;
            if available.patches.fast_mode_status {
                supported.extend(EXTENDED.into_iter().filter(|k| *k != "prewarm" || available.patches.prewarm).map(String::from));
            }
        }
        // Windows 不靠逐版本记录，结构认不出时上面的状态就已经是 unsupported
        #[cfg(windows)]
        supported.extend(EXTENDED.map(String::from));
    }
    Ok(NativeStatus {
        installation,
        selection,
        supported_features: supported,
        builtin_prewarm,
        update: super::updates::status(),
        platform: std::env::consts::OS,
    })
}

pub fn apply(identity: &str, selection: Selection) -> Result<String> {
    #[cfg(target_os = "macos")]
    {
        super::macos::apply(identity, selection)
    }
    #[cfg(windows)]
    {
        super::windows::apply(identity, selection)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = identity;
        ensure!(selection.is_empty(), "当前平台未验证这些原生功能补丁");
        super::restore()
    }
}

#[cfg(any(test, target_os = "macos"))]
pub(crate) fn supports_extended(version: &str) -> bool {
    version == "3.1623.4" || super::macos_recipe::get(version).is_some()
}

#[cfg(any(test, target_os = "macos"))]
pub(super) fn check_selection(version: &str, selection: Selection) -> Result<()> {
    ensure!(
        supports_extended(version)
            || (!selection.chinese && !selection.simulators && !selection.prewarm && !selection.fast_mode_status),
        "当前 Desktop 尚未验证所选原生功能，不会猜测入口"
    );
    Ok(())
}

/// 官方中文词典，两端共用：renderer 资源逐字节相同，缺的只是这几个文件
#[cfg(any(test, windows, target_os = "macos"))]
pub(super) mod catalogs {
    use super::super::asar::hash;
    use anyhow::{ensure, Context, Result};
    use std::fs;
    use std::path::Path;

    pub(in crate::computer_use) const RESOURCES: &[(&str, &[u8], &str)] = &[
        (
            "zh-Hans.json",
            include_bytes!("resources/zh-Hans.json"),
            "02b84fb6f459b94003d470a8a6036fe03bca438d03e01bd370974ca00c3e1426",
        ),
        (
            "zh-Hant.json",
            include_bytes!("resources/zh-Hant.json"),
            "2c0f72d9561a1c6bddae7c15114047f76dfbeed0832778134afd1df353d2a0f9",
        ),
        (
            "dynamic/zh-Hans.json",
            include_bytes!("resources/dynamic-zh-Hans.json"),
            "d63d052b24166fddb72f4d6fbcc613b7cf3c386a6baa25b42fb4496c9e05f02e",
        ),
        (
            "dynamic/zh-Hant.json",
            include_bytes!("resources/dynamic-zh-Hant.json"),
            "a462f778986552b9bd3e9709c6794fc2dff10a07671d8e4da6bedbf279a0bd85",
        ),
    ];

    const PREVIOUS: [&str; 4] = [
        "007a0c928759f2a0c7b53154d8b22bbbb36288079182b99fba6a0ac57ce159c0",
        "39e36d0c11bd2a8c430c3a9def80abe58e1c526c32733cc32a599aa83708392f",
        "8121dfdeb01237ec4b46a9d252d777da2ee2c5edcf35b885a76fc82810c09fb4",
        "761fe8c8c0bdf03c1aeb1c8c8eca17f8323bdb7dbd45a18dd22479ae4fd8ea5b",
    ];

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(in crate::computer_use) enum State { Absent, Current, Legacy }

    pub(in crate::computer_use) fn classify(hashes: &[Option<String>]) -> Result<State> {
        ensure!(hashes.len() == RESOURCES.len(), "中文词典数量不符");
        let count = hashes.iter().filter(|hash| hash.is_some()).count();
        if count == 0 { return Ok(State::Absent); }
        ensure!(count == RESOURCES.len(), "中文词典只安装了一部分");
        if hashes.iter().zip(RESOURCES).all(|(digest, (_, _, expected))| digest.as_deref() == Some(*expected)) {
            return Ok(State::Current);
        }
        ensure!(hashes.iter().zip(PREVIOUS).all(|(digest, expected)| digest.as_deref() == Some(expected)), "中文词典版本混合或校验失败");
        Ok(State::Legacy)
    }

    pub(in crate::computer_use) fn state(root: &Path) -> Result<State> {
        let mut hashes = Vec::new();
        for (relative, _, _) in RESOURCES {
            let path = root.join(relative);
            if !path.try_exists()? {
                hashes.push(None);
                continue;
            }
            ensure!(!fs::symlink_metadata(&path)?.is_symlink(), "语言包不允许是符号链接");
            hashes.push(Some(hash(&fs::read(path)?)));
        }
        classify(&hashes)
    }

    pub(in crate::computer_use) fn present(root: &Path) -> Result<bool> {
        Ok(state(root)? != State::Absent)
    }

    pub(in crate::computer_use) fn install(root: &Path, boundary: &Path) -> Result<()> {
        for (relative, bytes, expected) in RESOURCES {
            ensure!(hash(bytes) == *expected, "内置官方语言包校验失败");
            let path = root.join(relative);
            ensure!(!path.try_exists()? && !path.is_symlink(), "中文资源已存在，拒绝覆盖");
            let parent = path.parent().context("资源缺少父目录")?;
            fs::create_dir_all(parent)?;
            ensure!(
                parent.canonicalize()?.starts_with(boundary.canonicalize()?),
                "中文资源目录越界"
            );
            fs::write(path, bytes)?;
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn complete_catalog_generations_are_upgradeable_but_mixed_or_unknown_files_are_rejected() {
            let current: Vec<_> = RESOURCES.iter().map(|(_, bytes, expected)| {
                assert_eq!(hash(bytes), *expected);
                Some(expected.to_string())
            }).collect();
            let legacy: Vec<_> = PREVIOUS.iter().map(|digest| Some(digest.to_string())).collect();
            assert_eq!(classify(&current).unwrap(), State::Current);
            assert_eq!(classify(&legacy).unwrap(), State::Legacy);
            assert_eq!(classify(&vec![None; 4]).unwrap(), State::Absent);
            for i in 0..4 {
                for replacement in [None, Some("unknown".into()), legacy[i].clone()] {
                    let mut broken = current.clone();broken[i] = replacement;
                    assert!(classify(&broken).is_err());
                }
            }
        }
    }
}

#[cfg(any(test, target_os = "macos"))]
pub(super) mod language {
    use super::super::asar::hash;
    use anyhow::{ensure, Context, Result};
    use std::fs;
    use std::path::{Path, PathBuf};

    const ORIGINAL: &str = "c73bdcdea4f25a67315e2c25da403a410f1fcbe4b31edc1ccba149a9e59c8f54";
    const MODIFIED: &str = "c22da6602d1295ae78666765b478a0988296a76349fc68af1a4cc6ca6b5f7615";
    const LIST: &str = r#"["en-US","de-DE","fr-FR","ko-KR","ja-JP","es-419","es-ES","it-IT","hi-IN","pt-BR","id-ID"]"#;
    use super::catalogs::RESOURCES;

    fn locate(app: &Path) -> Result<(PathBuf, String)> {
        let root = app.join("Contents/Resources/ion-dist/assets/v1");
        ensure!(
            root.canonicalize()?.starts_with(app.canonicalize()?),
            "语言资源目录越界"
        );
        let mut found = None;
        for item in fs::read_dir(root)? {
            let path = item?.path();
            if path.extension().and_then(|x| x.to_str()) != Some("js") {
                continue;
            }
            let metadata = fs::symlink_metadata(&path)?;
            ensure!(
                metadata.is_file() && !metadata.is_symlink() && metadata.len() <= 64 * 1024 * 1024,
                "语言入口不是安全的普通文件"
            );
            let text = fs::read_to_string(&path)?;
            if !text.contains("function Wv(e,t=jv)") || !text.contains("i18n-catalogs") {
                continue;
            }
            ensure!(found.is_none(), "语言入口不唯一");
            found = Some((path, text));
        }
        found.context("没有找到已验证的原生语言入口")
    }

    pub fn installed(app: &Path, version: &str) -> Result<bool> {
        let active = if let Some(recipe) = super::super::macos_recipe::get(version) {
            recipe.language.installed(app)?
        } else if version == "3.1623.4" {
            let (_, text) = locate(app)?;
            let digest = hash(text.as_bytes());
            ensure!(digest == ORIGINAL || digest == MODIFIED, "语言入口内容已变化，拒绝覆盖");
            digest == MODIFIED
        } else { false };
        if !active { return Ok(false); }
        let root = app.join("Contents/Resources/ion-dist/i18n");
        for (relative, _, _) in RESOURCES {
            let path = root.join(relative);
            ensure!(
                path.canonicalize()?.starts_with(app.canonicalize()?)
                    && !fs::symlink_metadata(&path)?.is_symlink(),
                "语言包路径越界"
            );
        }
        ensure!(super::catalogs::present(&root)?, "中文词典缺失");
        Ok(true)
    }

    fn patch_text(text: &str) -> Result<String> {
        ensure!(
            hash(text.as_bytes()) == ORIGINAL && text.matches(LIST).count() == 2,
            "语言白名单内容未适配"
        );
        let list = format!("{},\"zh-Hans\",\"zh-Hant\"]", &LIST[..LIST.len() - 1]);
        let mut output = text.replace(LIST, &list);
        let start = output.find("function qv(").context("缺少语言回退函数")?;
        let end = output[start..]
            .find("function Jv()")
            .context("缺少语言资源入口")?
            + start;
        output.replace_range(start..end, "function qv(e,t=Kv){return Wv(e,t)}");
        ensure!(hash(output.as_bytes()) == MODIFIED, "语言补丁输出校验失败");
        Ok(output)
    }

    pub fn patch(app: &Path, version: &str) -> Result<()> {
        let recipe = super::super::macos_recipe::get(version);
        let legacy = if recipe.is_none() {
            ensure!(version == "3.1623.4", "当前版本没有语言适配记录");
            let (path, text) = locate(app)?;
            Some((path, patch_text(&text)?))
        } else { None };
        let root = app.join("Contents/Resources/ion-dist/i18n");
        for (relative, bytes, expected) in RESOURCES {
            ensure!(hash(bytes) == *expected, "内置官方语言包校验失败");
            let path = root.join(relative);
            ensure!(
                !path.try_exists()? && !path.is_symlink(),
                "中文资源已存在，拒绝覆盖"
            );
            let parent = path.parent().context("资源缺少父目录")?;
            fs::create_dir_all(parent)?;
            ensure!(
                parent.canonicalize()?.starts_with(app.canonicalize()?),
                "中文资源目录越界"
            );
            fs::write(path, bytes)?;
        }
        if let Some(recipe) = recipe { recipe.language.apply(app)?; }
        if let Some((path, modified)) = legacy { fs::write(path, modified)?; }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn catalogs_are_original_parseable_json() {
            for (_, bytes, expected) in RESOURCES {
                assert_eq!(hash(bytes), *expected);
                assert!(serde_json::from_slice::<serde_json::Value>(bytes)
                    .unwrap()
                    .is_object());
            }
        }
        #[test]
        fn unknown_language_code_is_never_rewritten() {
            assert!(patch_text("function qv(e){return e}").is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selections_roundtrip_and_reject_unknown_fields() {
        for mask in 0..16 {
            let s = Selection {
                computer_use: mask & 1 != 0,
                simulators: mask & 2 != 0,
                prewarm: mask & 4 != 0,
                chinese: true,
                fast_mode_status: mask & 8 != 0,
            };
            assert_eq!(s.mask(), mask);
            assert_eq!(
                serde_json::from_value::<Selection>(serde_json::to_value(s).unwrap()).unwrap(),
                s
            );
        }
        assert!(serde_json::from_str::<Selection>(r#"{"disablePermissions":true}"#).is_err());
        assert!(!serde_json::from_str::<Selection>(r#"{"computerUse":true}"#).unwrap().fast_mode_status);
        assert!(!Selection { fast_mode_status: true, ..Default::default() }.is_empty());
    }
    #[test]
    fn older_builds_do_not_receive_unverified_features() {
        assert!(check_selection(
            "3.1623.1",
            Selection {
                computer_use: true,
                ..Default::default()
            }
        )
        .is_ok());
        assert!(check_selection(
            "3.1623.1",
            Selection {
                simulators: true,
                ..Default::default()
            }
        )
        .is_err());
    }
}
