"""【原生源码】【MNN预编译】预先取得并校验离线构建所需的 Linux MNN 预编译归档"""

import argparse
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys


PREBUILT_TAG = "mnn-3.6.1-d407447e-r1"
BASE_URL = f"https://github.com/zibo-chen/mnn-native-prebuilds/releases/download/{PREBUILT_TAG}"
ARCHIVES = {
    "x86_64": (
        f"{PREBUILT_TAG}-linux-x86_64.tar.gz",
        "f1cf3e509deb82769db038f55af7eb63aeab1c5ffd8d4ba80efbf9af38b17474",
    ),
    "aarch64": (
        f"{PREBUILT_TAG}-linux-aarch64.tar.gz",
        "069967b5d83d90339c6a553ed2820051e53f5a7d45b6c741221e2e988f0f474d",
    ),
}


def _file_sha256(path):
    """【原生源码】【摘要计算】读取 path 对应文件内容并返回小写十六进制 SHA-256 摘要"""
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def prepare(destination, cache, repository, arches=("x86_64", "aarch64")):
    """【原生源码】【预编译准备】按目标目录、缓存目录、仓库根与架构列表下载并校验归档，返回输出路径列表"""
    destination, cache, repository = map(Path, (destination, cache, repository))
    destination.mkdir(parents=True, exist_ok=True)
    cache.mkdir(parents=True, exist_ok=True)
    copied = []
    for arch in arches:
        if arch not in ARCHIVES:
            raise ValueError(f"unsupported MNN prebuilt architecture: {arch}")
        filename, digest = ARCHIVES[arch]
        cached = cache / filename
        if not cached.is_file() or _file_sha256(cached) != digest:
            subprocess.run(
                [
                    sys.executable,
                    str(repository / "scripts/ci-download.py"),
                    f"{BASE_URL}/{filename}",
                    str(cached),
                    digest,
                ],
                check=True,
            )
        target = destination / filename
        shutil.copy2(cached, target)
        copied.append(target)
    return copied


def main():
    """【原生源码】【预编译入口】解析命令行参数并保存离线 MNN 预编译缓存目录，无返回值"""
    parser = argparse.ArgumentParser()
    parser.add_argument("--destination", type=Path, required=True)
    parser.add_argument("--cache", type=Path, default=Path("target/mnn-prebuilt-cache"))
    parser.add_argument("--root", type=Path, default=Path.cwd())
    parser.add_argument("--arch", choices=("all", "x86_64", "aarch64"), default="all")
    options = parser.parse_args()
    arches = tuple(ARCHIVES) if options.arch == "all" else (options.arch,)
    for path in prepare(options.destination, options.cache, options.root, arches):
        print(path)


if __name__ == "__main__":
    main()
