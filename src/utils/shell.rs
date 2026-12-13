//! 【外部命令】【跨平台解释器】Windows 使用 cmd.exe，POSIX 保持 /bin/sh 的单参数引用

/// 【外部命令】【解释器】无参数，返回运行命令模板的程序与执行开关
pub(crate) fn interpreter() -> (String, &'static str) {
    #[cfg(windows)]
    {
        let program = std::env::var("COMSPEC")
            .ok()
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "cmd.exe".into());
        (program, "/C")
    }
    #[cfg(not(windows))]
    {
        ("/bin/sh".into(), "-c")
    }
}

/// 【外部命令】【默认程序】无参数，返回未读取环境时的解释器路径，供配置默认值使用
pub(crate) fn program() -> String {
    #[cfg(windows)]
    {
        "cmd.exe".into()
    }
    #[cfg(not(windows))]
    {
        "/bin/sh".into()
    }
}

/// 【外部命令】【执行开关】无参数，返回解释器接收整条命令时使用的参数
pub(crate) fn flag() -> &'static str {
    if cfg!(windows) { "/C" } else { "-c" }
}

/// 【外部命令】【命令行】Windows 按 cmd.exe 的 /S /C 规则包裹整条命令，POSIX 原样返回
#[cfg(windows)]
pub(crate) fn command_line(command: &str) -> String {
    // 1. 【外部命令】【cmd /S】外层引号由 cmd 移除，内部的空格与元字符保持给用户命令解析
    format!("/S /C \"{command}\"")
}

/// 【外部命令】【标准命令】按 flag 与 line 配置标准进程 Command，Windows 直接追加完整命令行
pub(crate) fn apply_std(command: &mut std::process::Command, flag: &str, line: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = flag;
        command.raw_arg(command_line(line));
    }
    #[cfg(not(windows))]
    {
        command.arg(flag).arg(line);
    }
}

/// 【外部命令】【异步命令】按 flag 与 line 配置 tokio 进程 Command，Windows 直接追加完整命令行
pub(crate) fn apply_tokio(command: &mut tokio::process::Command, flag: &str, line: &str) {
    #[cfg(windows)]
    {
        let _ = flag;
        command.raw_arg(command_line(line));
    }
    #[cfg(not(windows))]
    {
        command.arg(flag).arg(line);
    }
}

/// 【外部命令】【参数引用】按 value 返回解释器可安全拆分的单参数，不触发额外命令或变量展开
pub(crate) fn quote(value: &str) -> String {
    #[cfg(windows)]
    {
        // 1. 【外部命令】【cmd引用】双引号内保持空格与 &|<> 字面；引号会结束引用段，% 和 ! 仍会展开，
        //    三者都临时闭合引号后用 ^ 转义再重新打开，值不能逃出单个参数
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for character in value.chars() {
            match character {
                '"' => out.push_str("\"^\"\""),
                '%' => out.push_str("\"^%\""),
                '!' => out.push_str("\"^!\""),
                _ => out.push(character),
            }
        }
        out.push('"');
        out
    }
    #[cfg(not(windows))]
    {
        format!("'{}'", value.replace('\'', "'\"'\"'"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 【外部命令测试】【引用边界】无参数，空格、引号与 shell 元字符都不能逃出单个参数
    #[test]
    fn quoting_keeps_metacharacters_inside_one_argument() {
        let quoted = quote("a b & | < > ( ) '");
        #[cfg(windows)]
        {
            assert_eq!(quoted, "\"a b & | < > ( ) '\"");
        }
        #[cfg(not(windows))]
        {
            assert!(quoted.starts_with('\'') && quoted.ends_with('\''));
            assert!(quoted.contains("'\"'\"'"));
        }
    }

    /// 【外部命令测试】【cmd变量】无参数，Windows 路径中的百分号和感叹号在引号外转义，避免被 cmd 展开
    #[cfg(windows)]
    #[test]
    fn windows_quoting_escapes_cmd_variables() {
        assert_eq!(
            quote(r"C:\shots\100%done.png"),
            "\"C:\\shots\\100\"^%\"done.png\""
        );
        assert_eq!(quote("a!b"), "\"a\"^!\"b\"");
        assert_eq!(quote("plain path"), "\"plain path\"");
    }

    /// 【外部命令测试】【cmd引号】无参数，值内的双引号不能闭合外层引用或拼接额外命令
    #[cfg(windows)]
    #[test]
    fn windows_quoting_escapes_embedded_quotes() {
        assert_eq!(quote("a\"b"), "\"a\"^\"\"b\"");
        assert_eq!(quote("\" & calc & \""), "\"\"^\"\" & calc & \"\"^\"\"\"");
    }

    /// 【外部命令测试】【命令行】无参数，Windows 使用 /S /C 包裹整条命令
    #[cfg(windows)]
    #[test]
    fn windows_command_line_uses_strip_quotes_mode() {
        assert_eq!(command_line("echo hi"), "/S /C \"echo hi\"");
    }
}
