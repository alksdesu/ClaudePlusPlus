use std::collections::BTreeMap;

use anyhow::{ensure, Result};
use sha2::{Digest, Sha256};

use super::{plan_edits, Action, Needle, PlannedEdit, NEEDLES};

pub(super) struct Build {
    pub(super) version: &'static str,
    length: usize,
    digest: &'static str,
    revised_prompts: bool,
    refresh_snapshot: bool,
}

#[cfg(target_os = "macos")]
const BUILDS: &[Build] = &[
    Build {
        version: "2.1.345",
        length: 317_745_840,
        digest: "69b805f0e9f18b43f5b53f8aec70954e0d9c73e4bfd91693ec018996bbbf23bc",
        revised_prompts: false,
        refresh_snapshot: true,
    },
    Build {
        version: "2.1.354",
        length: 339_628_400,
        digest: "288bf481ba4bbe151347ef4810cc6c9b64529193197d7c0bb55c1ad9651600be",
        revised_prompts: true,
        refresh_snapshot: true,
    },
];

#[cfg(not(target_os = "macos"))]
const BUILDS: &[Build] = &[
    Build {
        version: "2.1.345",
        length: 307_703_968,
        digest: "80e6fb7edc7adc550fb0845e47e0b260ab1b94bd7a32c12e501966723a0da6e2",
        revised_prompts: false,
        // 旧版迁移会重建原文件并复核全部 15 条记录。
        refresh_snapshot: false,
    },
    Build {
        version: "2.1.355",
        length: 328_425_120,
        digest: "c00fd28083c4f6156959eab0e4fa419bd8d4a66604368fdec09aad74e8c653e0",
        revised_prompts: true,
        refresh_snapshot: true,
    },
];

const RND_SUFFIX: &str = " included measures to limit advances in a narrow set of capabilities that could most directly accelerate AI development, like accelerator kernel optimization. When working in these areas, Claude should probably look up documentation more often than it otherwise would. Claude can otherwise help in these areas as usual. These training changes do not affect traditional ML. These changes are not, on their own, a reason to suggest a different model.";
const FABLE_IDENTITY: &str = "This iteration of Claude is Claude Fable 5.2, the newest model in Anthropic's Claude 5 family and part of the Mythos-class model tier that sits above Claude Opus in capability. Claude Fable 5.2 and Claude Mythos 5.2 share the same underlying model. Claude Fable 5.2 is our most intelligent generally available model, and includes additional safety measures for dual-use capabilities, while Claude Mythos 5.2 is available without the dual-use safety measures to only approved organizations. Fable 5.2 is the most advanced generally available Claude model. If the person asks about the differences between the two, Claude can direct them to https://www.anthropic.com/claude/fable for more information.";

pub(super) fn known_length(length: usize) -> bool {
    BUILDS.iter().any(|build| build.length == length)
}

pub(super) fn identify(data: &[u8]) -> Option<&'static Build> {
    if !known_length(data.len()) {
        return None;
    }
    let digest = format!("{:x}", Sha256::digest(data));
    BUILDS
        .iter()
        .find(|build| build.length == data.len() && build.digest == digest)
}

impl Build {
    fn needles(&self) -> Vec<Needle> {
        let mut needles: Vec<_> = NEEDLES
            .iter()
            .map(|needle| {
                let text = if self.revised_prompts && needle.segment == "llm_rnd" {
                    RND_SUFFIX
                } else if self.revised_prompts
                    && needle
                        .text
                        .starts_with("This iteration of Claude is Claude Fable 5.2,")
                {
                    FABLE_IDENTITY
                } else {
                    needle.text
                };
                Needle {
                    text,
                    min_hits: if needle.text == "tengu_heron_brook" {
                        2
                    } else {
                        1
                    },
                    ..*needle
                }
            })
            .collect();
        if self.revised_prompts {
            needles.push(Needle {
                segment: "llm_rnd",
                label: "AI 研发声明前缀",
                text: "The training of ",
                action: Action::Blank,
                min_hits: 1,
            });
        }
        needles
    }

    pub(super) fn plan(&self, data: &[u8]) -> Result<(Vec<PlannedEdit>, BTreeMap<String, usize>)> {
        let needles = self.needles();
        let expected: usize = needles.iter().map(|needle| needle.min_hits).sum();
        let (mut edits, hits) = plan_edits(data, &needles)?;
        ensure!(
            edits.len() == expected && hits.len() == 9,
            "AOT 提示词数量与已验证版本不符"
        );
        if !self.refresh_snapshot {
            return Ok((edits, hits));
        }
        // AOT 将快照类型与 has_prompt_snapshot 共享字符串池后缀。
        let original = b"has_prompt_snapshot";
        let positions: Vec<_> = memchr::memmem::find_iter(data, original).collect();
        ensure!(positions.len() == 1, "AOT 提示词快照结构不唯一");
        edits.push(PlannedEdit {
            offset: positions[0],
            original: original.to_vec(),
            patched: b"has_cpp_snapshot_v1".to_vec(),
        });
        edits.sort_by_key(|edit| edit.offset);
        for pair in edits.windows(2) {
            ensure!(
                pair[0].offset + pair[0].original.len() <= pair[1].offset,
                "AOT 补丁区间重叠"
            );
        }
        Ok((edits, hits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(build: &Build) -> Vec<u8> {
        let mut data = Vec::new();
        for needle in build.needles() {
            for _ in 0..needle.min_hits {
                data.extend_from_slice(needle.text.as_bytes());
                data.push(0);
            }
        }
        data.extend_from_slice(b"has_prompt_snapshot");
        data.extend_from_slice(b"prompt_snapshot_refresh \"type\":\"prompt_snapshot\"");
        data
    }

    #[test]
    fn aot_profiles_preserve_unrelated_snapshot_names_and_restore_exactly() {
        for build in BUILDS {
            let original = fixture(build);
            let (edits, hits) = build.plan(&original).unwrap();
            assert_eq!(hits.len(), 9);
            let mut modified = original.clone();
            super::super::write_edits(&mut modified, &edits, false);
            assert_eq!(modified.len(), original.len());
            assert!(modified.ends_with(b"prompt_snapshot_refresh \"type\":\"prompt_snapshot\""));
            assert_eq!(memchr::memmem::find(&modified, b"has_prompt_snapshot").is_none(), build.refresh_snapshot);
            assert_eq!(memchr::memmem::find(&modified, b"has_cpp_snapshot_v1").is_some(), build.refresh_snapshot);
            assert_eq!(edits.len(), 15 + usize::from(build.revised_prompts) + usize::from(build.refresh_snapshot));
            assert!(!modified
                .windows(RND_SUFFIX.len())
                .any(|part| part == RND_SUFFIX.as_bytes()));
            super::super::write_edits(&mut modified, &edits, true);
            assert_eq!(modified, original);
        }
    }

    #[test]
    fn aot_profiles_reject_missing_duplicate_or_unverified_content() {
        for build in BUILDS {
            let data = fixture(build);
            assert!(identify(&data).is_none());
            let mut duplicate = data.clone();
            duplicate.extend_from_slice(NEEDLES[5].text.as_bytes());
            assert!(build.plan(&duplicate).is_err());
            let mut missing = data.clone();
            missing[0] ^= 1;
            assert!(build.plan(&missing).is_err());
            let mut missing_snapshot = data.clone();
            let at = memchr::memmem::find(&missing_snapshot, b"has_prompt_snapshot").unwrap();
            missing_snapshot[at] = 0;
            assert_eq!(build.plan(&missing_snapshot).is_err(), build.refresh_snapshot);
        }
    }
}
