//! 【版本更新】【进程交接】请求当前安装的托盘正常退出，等待旧进程释放程序和运行库

use std::{
    ffi::OsString,
    fs, io,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    },
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
};

/// 【版本更新】【进程定位】按 pid 取得可等待的进程句柄，进程已经退出时返回空值
fn open(pid: u32) -> io::Result<Option<OwnedHandle>> {
    let handle = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            return Ok(None);
        }
        return Err(error);
    }
    Ok(Some(unsafe { OwnedHandle::from_raw_handle(handle) }))
}

/// 【版本更新】【路径核对】按 handle 读取程序完整路径，返回是否与 target 属于同一安装
fn matches(handle: &OwnedHandle, target: &Path) -> bool {
    let mut buffer = vec![0u16; 32768];
    let mut length = buffer.len() as u32;
    if unsafe {
        QueryFullProcessImageNameW(handle.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut length)
    } == 0
    {
        return false;
    }
    let path = OsString::from_wide(&buffer[..length as usize]);
    path.eq_ignore_ascii_case(target.as_os_str())
}

/// 【版本更新】【父进程核对】在发起程序退出前核对 pid 和 target，返回固定句柄防止进程号复用
pub(super) fn parent(pid: u32, target: &Path) -> Result<OwnedHandle, String> {
    open(pid)
        .map_err(|error| error.to_string())?
        .filter(|handle| matches(handle, target))
        .ok_or_else(|| "无法确认更新发起程序".into())
}

/// 【版本更新】【等待退出】等待 handle 对应进程结束，超时则返回错误并保留运行中的任务
pub(super) fn wait(handle: &OwnedHandle) -> Result<(), String> {
    if unsafe { WaitForSingleObject(handle.as_raw_handle(), 30_000) } == WAIT_OBJECT_0 {
        Ok(())
    } else {
        Err("等待 Mark Shot 退出超时，更新已取消".into())
    }
}

/// 【版本更新】【清理等待】按 pid 等待临时助手退出，若已结束则允许直接清理
pub(super) fn wait_helper(pid: u32) -> Result<(), String> {
    if let Some(handle) = open(pid).map_err(|error| error.to_string())? {
        wait(&handle)?;
    }
    Ok(())
}

/// 【版本更新】【占用检查】枚举与 target 同名的进程并核对完整路径，返回是否仍有活动实例
fn in_use(target: &Path) -> io::Result<bool> {
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut valid = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    while valid != 0 {
        let len = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        if OsString::from_wide(&entry.szExeFile[..len])
            .eq_ignore_ascii_case(target.file_name().unwrap_or_default())
            && let Ok(Some(handle)) = open(entry.th32ProcessID)
            && matches(&handle, target)
        {
            return Ok(true);
        }
        valid = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    let error = io::Error::last_os_error();
    if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
        Ok(false)
    } else {
        Err(error)
    }
}

/// 【版本更新】【退出请求】按 root 和 target 生成当前安装专用的服务退出信号路径
pub(crate) fn quit_path(root: &Path, target: &Path) -> PathBuf {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    target.as_os_str().to_ascii_lowercase().hash(&mut hash);
    root.join(format!("update-quit-{:016x}", hash.finish()))
}

/// 【版本更新】【托盘退出】按 target 通知同一配置下的托盘并等待所有占用消失，返回交接结果
pub(super) fn release(target: &Path) -> Result<(), String> {
    let config = crate::config::preferences::path().map_err(|error| error.to_string())?;
    let root =
        crate::features::desktop::status::directory(&config).map_err(|error| error.to_string())?;
    let path = quit_path(&root, target);
    let deadline = Instant::now() + Duration::from_secs(20);
    while in_use(target).map_err(|error| format!("检查程序占用失败: {error}"))? {
        // 1. 【版本更新】【通知重试】只唤醒对应托盘，编辑、贴图和录制窗口由用户自行关闭
        if Instant::now() >= deadline {
            return Err("仍有 Mark Shot 窗口占用文件，请保存并关闭后重试".into());
        }
        if let Err(error) = fs::File::create_new(&path)
            && error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(format!("请求托盘退出失败: {error}"));
        }
        std::thread::sleep(Duration::from_millis(300));
        let _ = fs::remove_file(&path);
    }
    Ok(())
}
