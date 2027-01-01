//! 【打开方式】【程序列表】优先使用指定的可执行文件，再补充系统图片应用

use super::Action;
use std::{collections::BTreeMap, path::PathBuf};

/// 【打开方式】【程序发现】按 configured 中的名称与路径生成操作，追加未被覆盖的系统应用并返回面板列表
pub fn discover(configured: &BTreeMap<String, PathBuf>) -> Vec<Action> {
    let mut actions = configured
        .iter()
        .filter_map(|(name, path)| {
            let name = name.trim();
            (!name.is_empty() && path.is_absolute()).then(|| Action::Program {
                name: name.to_owned(),
                path: path.clone(),
            })
        })
        .collect::<Vec<_>>();
    // 1. 【打开方式】【平台适配】Windows 不读取桌面入口，便携版可通过配置覆盖安装版
    #[cfg(windows)]
    {
        let roots = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .chain(dirs::data_local_dir().map(|root| root.join("Programs")));
        add_picpick(&mut actions, roots);
    }
    #[cfg(not(windows))]
    {
        use super::desktop_apps;
        #[cfg(target_os = "macos")]
        let apps = desktop_apps::registered();
        #[cfg(not(target_os = "macos"))]
        let apps = desktop_apps::discover(&desktop_apps::search_dirs());
        let custom = actions.len();
        for app in apps {
            if !actions[..custom]
                .iter()
                .any(|action| action.name().eq_ignore_ascii_case(&app.name))
            {
                actions.push(Action::Desktop(app));
            }
        }
    }
    actions
}

/// 【打开方式】【PicPick 探测】按 roots 顺序将首个安装版加入 actions，保留用户同名配置，无返回值
#[cfg(any(windows, test))]
fn add_picpick(actions: &mut Vec<Action>, roots: impl IntoIterator<Item = PathBuf>) {
    if !actions
        .iter()
        .any(|action| action.name().eq_ignore_ascii_case("PicPick"))
        && let Some(path) = roots
            .into_iter()
            .map(|root| root.join("PicPick/picpick.exe"))
            .find(|path| path.is_absolute() && path.is_file())
    {
        actions.push(Action::Program {
            name: "PicPick".into(),
            path,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【打开方式测试】【安装目录】无参数，验证缺失、存在、重复路径与用户覆盖，不启动外部程序，无返回值
    #[test]
    fn detects_one_picpick_and_respects_portable_override() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Program Files (x86)");
        let path = root.join("PicPick/picpick.exe");
        let mut actions = Vec::new();
        add_picpick(&mut actions, [root.clone()]);
        assert!(actions.is_empty());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, []).unwrap();
        add_picpick(&mut actions, [root.clone(), root.clone()]);
        assert_eq!(
            actions,
            [Action::Program {
                name: "PicPick".into(),
                path
            }]
        );
        let portable = Action::Program {
            name: "picpick".into(),
            path: tmp.path().join("portable.exe"),
        };
        actions[0] = portable.clone();
        add_picpick(&mut actions, [root]);
        assert_eq!(actions, [portable]);
    }
}
