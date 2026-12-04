"""【一键安装测试】【脚本契约】验证 scripts/install.sh 语法、多发行版资产匹配、便携安装与 SHA-256 校验"""

import hashlib
import http.server
import io
import json
import os
import subprocess
import tarfile
import tempfile
import threading
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "install.sh"


def make_portable_tarball() -> bytes:
    """【一键安装测试】【构造归档】生成包含可执行 mark-shot 桩脚本的 tar.gz 字节"""
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as archive:
        payload = b"#!/usr/bin/env sh\necho mark-shot 0.2.7\n"
        info = tarfile.TarInfo("mark-shot-native-0.2.7-linux-x86_64/mark-shot")
        info.size = len(payload)
        info.mode = 0o755
        archive.addfile(info, io.BytesIO(payload))
    return buf.getvalue()


class InstallScriptTest(unittest.TestCase):
    """【一键安装测试】【用例集】校验脚本语法、check 匹配、portable 安装与摘要防篡改"""

    def test_bash_syntax_and_help(self) -> None:
        subprocess.run(["bash", "-n", str(SCRIPT)], check=True)
        out = subprocess.run(
            ["bash", str(SCRIPT), "--help"],
            check=True,
            capture_output=True,
            text=True,
        )
        self.assertIn("--method", out.stdout)
        self.assertIn("uninstall", out.stdout)

    def test_check_matches_fedora_ubuntu_and_arch_safely(self) -> None:
        tarball = make_portable_tarball()
        tar_sha = hashlib.sha256(tarball).hexdigest()
        release_payload = {
            "tag_name": "v0.2.7",
            "html_url": "https://github.com/jswysnemc/mark-shot/releases/tag/v0.2.7",
            "body": "## Highlights\n- One-click installer\n- Auto update checks",
            "draft": False,
            "prerelease": False,
            "assets": [
                {
                    "name": "mark-shot-0.2.7-1.fc43.x86_64.rpm",
                    "browser_download_url": "http://127.0.0.1:0/rpm",
                    "digest": f"sha256:{'a' * 64}",
                },
                {
                    "name": "mark-shot-0.2.7_fedora_x86_64.src.rpm",
                    "browser_download_url": "http://127.0.0.1:0/src.rpm",
                    "digest": f"sha256:{'b' * 64}",
                },
                {
                    "name": "mark-shot_0.2.7-1_amd64.ubuntu26.04.deb",
                    "browser_download_url": "http://127.0.0.1:0/deb",
                    "digest": f"sha256:{'c' * 64}",
                },
                {
                    "name": "mark-shot-native-0.2.7-linux-x86_64.tar.gz",
                    "browser_download_url": "PLACEHOLDER_TAR_URL",
                    "digest": f"sha256:{tar_sha}",
                },
            ],
        }

        class Handler(http.server.BaseHTTPRequestHandler):
            def do_GET(self) -> None:
                if self.path == "/release":
                    body = json.dumps(release_payload).encode("utf-8")
                    self.send_response(200)
                    self.send_header("Content-Type", "application/json")
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                elif self.path == "/tar":
                    self.send_response(200)
                    self.send_header("Content-Length", str(len(tarball)))
                    self.end_headers()
                    self.wfile.write(tarball)
                else:
                    self.send_response(404)
                    self.end_headers()

            def log_message(self, format: str, *args: object) -> None:
                return

        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        port = server.server_address[1]
        release_payload["assets"][3]["browser_download_url"] = (
            f"http://127.0.0.1:{port}/tar"
        )
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            with tempfile.TemporaryDirectory() as tmp:
                tmp_path = Path(tmp)
                fedora_os = tmp_path / "fedora-os-release"
                fedora_os.write_text("ID=fedora\nVERSION_ID=45\n", encoding="utf-8")
                env = os.environ.copy()
                env.update(
                    {
                        "MARK_SHOT_OS_RELEASE": str(fedora_os),
                        "MARK_SHOT_ARCH": "x86_64",
                        "MARK_SHOT_UPDATE_URL": f"http://127.0.0.1:{port}/release",
                    }
                )
                res = subprocess.run(
                    ["bash", str(SCRIPT), "check"],
                    check=True,
                    capture_output=True,
                    text=True,
                    env=env,
                )
                self.assertIn("mark-shot-0.2.7-1.fc43.x86_64.rpm", res.stdout)

                ubuntu_os = tmp_path / "ubuntu-os-release"
                ubuntu_os.write_text(
                    'ID=ubuntu\nID_LIKE=debian\nVERSION_ID="26.04"\n',
                    encoding="utf-8",
                )
                env["MARK_SHOT_OS_RELEASE"] = str(ubuntu_os)
                res = subprocess.run(
                    ["bash", str(SCRIPT), "check"],
                    check=True,
                    capture_output=True,
                    text=True,
                    env=env,
                )
                self.assertIn("mark-shot_0.2.7-1_amd64.ubuntu26.04.deb", res.stdout)

                prefix = tmp_path / "local"
                subprocess.run(
                    [
                        "bash",
                        str(SCRIPT),
                        "install",
                        "--method",
                        "portable",
                        "--prefix",
                        str(prefix),
                        "--yes",
                        "--force",
                    ],
                    check=True,
                    capture_output=True,
                    text=True,
                    env=env,
                )
                installed_bin = prefix / "bin" / "mark-shot"
                self.assertTrue(installed_bin.exists())
                ver = subprocess.run(
                    [str(installed_bin), "--version"],
                    check=True,
                    capture_output=True,
                    text=True,
                )
                self.assertIn("0.2.7", ver.stdout)

                # 1. 【一键安装测试】【摘要拒绝】篡改期望 SHA-256 时必须拒绝安装
                release_payload["assets"][3]["digest"] = f"sha256:{'0' * 64}"
                bad = subprocess.run(
                    [
                        "bash",
                        str(SCRIPT),
                        "install",
                        "--method",
                        "portable",
                        "--prefix",
                        str(tmp_path / "bad"),
                        "--yes",
                        "--force",
                    ],
                    capture_output=True,
                    text=True,
                    env=env,
                )
                self.assertNotEqual(bad.returncode, 0)
                self.assertIn("SHA-256 verification failed", bad.stderr)
        finally:
            server.shutdown()
            server.server_close()


if __name__ == "__main__":
    unittest.main()
