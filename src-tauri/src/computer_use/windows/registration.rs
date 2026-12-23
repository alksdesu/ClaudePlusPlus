use super::{assets, plain, version_tuple, Installation, FILES, RENDERER};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use std::fs;
use std::path::PathBuf;

const QUERY: &str = r#"
$ErrorActionPreference = 'Stop'
$packages = @(Get-AppxPackage -Name Claude | Sort-Object Version -Descending)
if (!$packages.Count) { return }
$pkg = $packages[0]
$service = Get-CimInstance Win32_Service -Filter "Name='CoworkVMService' AND State!='Stopped'"
$exeVersion = $null
if ($pkg.InstallLocation) {
    $exe = Join-Path $pkg.InstallLocation 'app\claude.exe'
    if ([IO.File]::Exists($exe)) {
        $exeVersion = [Diagnostics.FileVersionInfo]::GetVersionInfo($exe).FileVersion
    }
}
[pscustomobject]@{
    root = [string]$pkg.InstallLocation
    version = [string]$pkg.Version
    fullName = [string]$pkg.PackageFullName
    status = [string]$pkg.Status
    partial = [bool]$pkg.IsPartiallyStaged
    multiple = $packages.Count -gt 1
    service = $service.PathName
    exeVersion = $exeVersion
} | ConvertTo-Json -Compress
"#;

#[derive(Debug)]
pub(crate) struct RegisteredPackage {
    pub(crate) version: String,
    pub(crate) root: PathBuf,
    pub(crate) issue: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    version: String,
    root: PathBuf,
    full_name: String,
    status: String,
    partial: bool,
    multiple: bool,
    service: Option<String>,
    exe_version: Option<String>,
}

impl Snapshot {
    fn check_registration(&self) -> Result<()> {
        ensure!(
            !self.partial && !self.multiple && self.status.eq_ignore_ascii_case("Ok"),
            "Claude Desktop 的 MSIX 部署尚未完成或包状态异常（{}），请等待应用更新完成后重新扫描",
            self.status
        );
        ensure!(
            self.root.is_absolute()
                && self
                    .root
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&self.full_name))
                && self.full_name.split('_').nth(1) == Some(self.version.as_str()),
            "Claude Desktop 注册版本与安装目录不一致，请完成 MSIX 更新后重新扫描"
        );
        // 同版服务可在 Desktop 退出后继续运行，只拦截仍指向另一版包的服务。
        if let Some(service) = &self.service {
            let full = self.full_name.to_ascii_lowercase();
            if let Some((_, publisher)) = full.rsplit_once('_') {
                let suffix = format!("_{publisher}");
                let path = service.to_ascii_lowercase();
                ensure!(
                    !path.split(['\\', '/']).any(|part| part.starts_with("claude_")
                        && part.ends_with(&suffix) && part != full),
                    "CoworkVMService 与 Claude Desktop 注册版本不一致，请完成更新或重启 Windows 后重新扫描"
                );
            }
        }
        Ok(())
    }

    fn check_files(&self, install: &Installation) -> Result<()> {
        install.check_resources()?;
        // 中断事务可能已把原文件移至 previous，恢复入口仍须可用。
        if install.app.join(FILES[0]).try_exists()? {
            ensure!(
                self.exe_version.as_deref().and_then(version_tuple)
                    == Some(version_tuple(&self.version).context("Desktop 注册版本格式异常")?),
                "Claude Desktop 注册版本 {} 与程序版本 {} 不一致，请完成 MSIX 更新后重新扫描",
                self.version,
                self.exe_version.as_deref().unwrap_or("未知")
            );
        }
        Ok(())
    }
}

impl Installation {
    pub(super) fn check_resources(&self) -> Result<()> {
        plain(&self.app.join("resources"), true)?;
        for relative in [FILES[0], FILES[1], assets::PACKED] {
            let path = self.app.join(relative);
            if !path.try_exists()? {
                if relative == assets::PACKED
                    && version_tuple(&self.version).is_some_and(|v| v[0] < 19)
                    && self.app.join(RENDERER).is_dir()
                {
                    continue;
                }
                if let Some(record) = self.record()? {
                    if matches!(record.phase.as_str(), "installing" | "restoring")
                        && record.entries().iter().any(|entry| entry.path == relative)
                        && self.sibling(&record, relative, "previous").try_exists()?
                        && self.owned(&record)?
                    {
                        continue;
                    }
                }
                bail!("Claude Desktop 缺少 {relative}，请先完成 MSIX 更新或修复官方应用");
            }
            plain(&path, false)?;
            ensure!(
                fs::metadata(&path)?.len() > 0,
                "Claude Desktop 的 {relative} 为 0 字节，更新未完成或资源已损坏，请先完成 MSIX 更新或修复官方应用"
            );
        }
        Ok(())
    }
}

pub(crate) fn registered_package() -> Result<Option<RegisteredPackage>> {
    let text = super::powershell(QUERY)?;
    if text.is_empty() {
        return Ok(None);
    }
    let snapshot: Snapshot = serde_json::from_str(&text).context("读取 Claude Desktop 注册状态")?;
    let check = snapshot.check_registration().and_then(|()| {
        let install = Installation::registered(&snapshot.root, &snapshot.version)?;
        snapshot.check_files(&install)
    });
    Ok(Some(RegisteredPackage {
        root: snapshot.root,
        version: snapshot.version,
        issue: check.err().map(|e| format!("{e:#}")),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computer_use::windows::Record;
    use uuid::Uuid;

    fn snapshot() -> Snapshot {
        let full_name = "Claude_19.56994.1.0_x64__pzs8sxrjxfjjc";
        let root = PathBuf::from(r"C:\Program Files\WindowsApps").join(full_name);
        Snapshot {
            version: "19.56994.1.0".into(),
            service: Some(format!(
                r#""{}\app\resources\cowork-svc.exe""#,
                root.display()
            )),
            root,
            full_name: full_name.into(),
            status: "Ok".into(),
            partial: false,
            multiple: false,
            exe_version: Some("19.56994.1".into()),
        }
    }

    fn fixture() -> (tempfile::TempDir, Installation) {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        fs::create_dir_all(app.join("resources")).unwrap();
        for file in [FILES[0], FILES[1], assets::PACKED] {
            fs::write(app.join(file), b"fixture").unwrap();
        }
        let install = Installation {
            app,
            store: dir.path().join("store"),
            version: "19.56994.1".into(),
            elevated: false,
        };
        (dir, install)
    }

    #[test]
    fn same_package_service_is_allowed_but_a_stale_service_is_not() {
        let mut current = snapshot();
        current.check_registration().unwrap();
        let image = current.service.take().unwrap().to_uppercase();
        current.check_registration().unwrap();
        current.service = Some(image.replace("C:", "D:"));
        current.check_registration().unwrap();
        current.service = Some(image.replace("19.56994.1.0", "19.9903.1.0"));
        let error = current.check_registration().unwrap_err();
        assert!(error.to_string().contains("CoworkVMService"));
    }

    #[test]
    fn rejects_unstable_or_inconsistent_package_registration() {
        for invalid in [
            Snapshot {
                multiple: true,
                ..snapshot()
            },
            Snapshot {
                partial: true,
                ..snapshot()
            },
            Snapshot {
                status: "Modified".into(),
                ..snapshot()
            },
            Snapshot {
                version: "19.9903.1.0".into(),
                ..snapshot()
            },
            Snapshot {
                root: PathBuf::new(),
                ..snapshot()
            },
        ] {
            assert!(invalid.check_registration().is_err());
        }
    }

    #[test]
    fn compares_three_part_executable_to_registered_version() {
        let (_dir, install) = fixture();
        let mut current = snapshot();
        current.check_files(&install).unwrap();
        current.exe_version = Some(current.version.clone());
        current.check_files(&install).unwrap();
        for value in [None, Some("19.9903.1".into()), Some("19.56994.1.2".into())] {
            current.exe_version = value;
            assert!(current.check_files(&install).is_err());
        }
    }

    #[test]
    fn zero_length_and_missing_files_block_writes_without_touching_the_store() {
        for file in [FILES[0], FILES[1], assets::PACKED] {
            let (_dir, install) = fixture();
            let path = install.app.join(file);
            fs::write(&path, []).unwrap();
            let error = install.ensure_current().unwrap_err().to_string();
            assert!(error.contains(file) && error.contains("0 字节"));
            fs::remove_file(path).unwrap();
            assert!(install.ensure_current().is_err());
            assert!(!install.store.exists());
        }
    }

    #[test]
    fn interrupted_replacement_requires_a_known_previous_file() {
        let (_dir, install) = fixture();
        let record = journal(&install);
        let previous = install.sibling(&record, FILES[1], "previous");
        fs::rename(install.app.join(FILES[1]), &previous).unwrap();
        install.ensure_current().unwrap();
        fs::write(previous, b"unrecognized").unwrap();
        assert!(install.ensure_current().is_err());
    }

    fn journal(install: &Installation) -> Record {
        let hashes = super::super::hashes(&install.app).unwrap();
        let record = Record {
            schema: 1,
            id: Uuid::new_v4(),
            target: install.app.clone(),
            version: install.version.clone(),
            baseline: hashes.clone(),
            modified: hashes,
            phase: "installing".into(),
            selection: None,
            files: None,
        };
        fs::create_dir_all(install.transaction(&record)).unwrap();
        install.save(&record).unwrap();
        record
    }

    #[test]
    fn official_update_is_independent_of_previous_backup_and_never_restores_it() {
        let (_dir, old) = fixture();
        let record = journal(&old);
        let (_new_dir, mut current) = fixture();
        current.store = old.store.clone();
        current.version = "20.1.0".into();
        assert!(current.is_package_update(&record));
        assert!(!old.baseline(&record).exists());
        assert!(current.restore_record().is_err());
        assert!(!current.owned(&record).unwrap());
        assert_eq!(old.restore_record().unwrap().id, record.id);
        current.version = old.version.clone();
        assert!(!current.is_package_update(&record));
        assert!(current.restore_record().is_err());
        assert_eq!(fs::read(current.app.join(FILES[1])).unwrap(), b"fixture");
    }

    #[test]
    fn keeps_unpacked_legacy_desktop_and_binds_elevation_to_each_install() {
        let (_dir, mut install) = fixture();
        let expected = install.target_id();
        install.version = "1.49585.0".into();
        fs::remove_file(install.app.join(assets::PACKED)).unwrap();
        assert!(install.check_resources().is_err());
        fs::create_dir_all(install.app.join(RENDERER)).unwrap();
        install.check_resources().unwrap();
        assert_ne!(install.target_id(), expected);
        install.version = "19.56994.1".into();
        install.app = install.app.with_file_name("other");
        assert_ne!(install.target_id(), expected);
    }
}
