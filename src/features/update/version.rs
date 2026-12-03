//! 【版本更新】【版本解析】解析并比较语义化版本号，统一去除 v 前缀并区分稳定版与预发布版

use std::{cmp::Ordering, fmt};

/// 【版本更新】【语义版本】保存主次修订号与可选预发布后缀，支持严格序比较
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Option<String>,
}

impl Version {
    /// 【版本更新】【当前版本】无参数，返回编译期写入的应用版本
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("CARGO_PKG_VERSION must be valid SemVer")
    }

    /// 【版本更新】【解析文本】按 text 解析形如 v0.2.6 或 0.2.7-rc.1 的版本字符串，无效格式返回空值
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        let without_prefix = trimmed
            .strip_prefix('v')
            .or_else(|| trimmed.strip_prefix('V'))
            .unwrap_or(trimmed);
        // 1. 【版本更新】【剥离构建元数据】忽略 +build 元数据后再拆分预发布标签
        let core_and_pre = without_prefix.split('+').next()?;
        let (core, pre) = match core_and_pre.split_once('-') {
            Some((left, right)) if !right.is_empty() => (left, Some(right.to_owned())),
            Some(_) => return None,
            None => (core_and_pre, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    /// 【版本更新】【稳定版判定】无参数，返回当前版本是否不包含预发布后缀
    pub fn is_stable(&self) -> bool {
        self.pre.is_none()
    }

    /// 【版本更新】【规范比较】按 skipped 判断两段版本文本是否指向同一版本号，返回布尔结果
    pub fn matches_text(&self, skipped: &str) -> bool {
        Self::parse(skipped).is_some_and(|other| other == *self)
    }
}

impl fmt::Display for Version {
    /// 【版本更新】【版本格式化】将语义化版本格式化为不含 v 前缀的规范文本，返回写入结果
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.pre {
            Some(pre) => write!(f, "{}.{}.{}-{pre}", self.major, self.minor, self.patch),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl Ord for Version {
    /// 【版本更新】【版本排序】按主次修订号升序比较，同号时稳定版高于预发布版，返回排序关系
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.pre, &other.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(left), Some(right)) => left.cmp(right),
            })
    }
}

impl PartialOrd for Version {
    /// 【版本更新】【偏序代理】按 Ord 实现返回全序结果
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
