"""【主题合并测试】【命令行】在临时配置目录验证主题更新和失败时的文件保护"""

import fcntl
import json
import os
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

SCRIPT = Path(__file__).with_name("mark-shot-matugen-merge.py")


class MatugenMergeTest(unittest.TestCase):
    def setUp(self):
        """【主题合并测试】【准备文件】创建独立目标和片段，在用例结束时清理"""
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.target = Path(directory.name) / "config.toml"
        self.snippet = self.target.with_name("theme.toml")

    def merge(self, snippet='[theme]\naccent = "#123456"\n', success=True):
        """【主题合并测试】【执行脚本】按 snippet 调用脚本并检查退出状态和错误输出"""
        self.snippet.write_text(snippet, encoding="utf-8")
        result = subprocess.run(
            [sys.executable, str(SCRIPT), str(self.snippet), str(self.target)],
            capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0 if success else 1, result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        self.assertFalse(list(self.target.parent.glob(".config-*")))

    def test_preserves_comments_and_quoted_keys(self):
        """【主题合并测试】【行尾注释】保留大小写、缩进、换行、权限、字符串内的井号以及不相关字段"""
        original = b'["theme"] # palette\r\n  "accent"  = "#000000"  # keep\r\nother = "a#b"\r\n'
        self.target.write_bytes(original)
        self.target.chmod(0o600)
        self.merge()
        first = self.target.read_bytes()
        self.merge()
        self.assertEqual(first, self.target.read_bytes())
        self.assertTrue(first.startswith(original))
        data = tomllib.loads(first.decode())
        self.assertEqual(data["theme"]["accent"], "#000000")
        self.assertEqual(data["matugen"]["theme"]["accent"], "#123456")
        self.assertEqual(self.target.stat().st_mode & 0o777, 0o600)

    def test_ignores_lookalikes_in_multiline_strings_and_table_arrays(self):
        """【主题合并测试】【作用域】字符串和表数组内的同名设置保持不变"""
        original = 'notes = """\n[matugen.theme]\naccent = "fake"\n"""\n[matugen.theme]\n[[items]]\naccent = "other"\n'
        self.target.write_text(original, encoding="utf-8")
        self.merge()
        expected = tomllib.loads(original)
        expected['matugen']['theme']['accent'] = '#123456'
        self.assertEqual(tomllib.loads(self.target.read_text()), expected)

    def test_preserves_manual_theme_and_switch(self):
        """【主题合并测试】【开关隔离】关闭时继续接收生成配色，保留开关和手动设置"""
        original = "ui.theme='light' # keep\nui.apply_matugen=false\n[annotations]\nhandles.color='#fedcba'\n"
        self.target.write_text(original, encoding="utf-8")
        snippet = '[ui]\ntheme="dark"\n[annotations.handles]\ncolor="#ffeedd"\n'
        self.merge(snippet)
        expected = tomllib.loads(original)
        expected['matugen'] = tomllib.loads(snippet)
        self.assertEqual(tomllib.loads(self.target.read_text()), expected)
        self.assertIn('# keep', self.target.read_text())

    def test_bad_destination_is_never_repaired_by_replacement(self):
        """【主题合并测试】【拒绝坏配置】无效的原始字段、重复键与无效编码均保持原字节"""
        for original in (b'[theme]\naccent="bad\n', b'[theme]\naccent=1\naccent=2\n', b'\xff'):
            self.target.write_bytes(original)
            self.merge(success=False)
            self.assertEqual(self.target.read_bytes(), original)

    def test_rejects_invalid_snippets_without_writing(self):
        """【主题合并测试】【片段校验】空表、语法错误和不支持的值应返回清晰错误"""
        for snippet in ('', '[empty]', 'bad =', '[theme]\naccent=2020-01-01'):
            self.merge(snippet, success=False)
            self.assertFalse(self.target.exists())

    def test_default_paths_preserve_active_legacy_config(self):
        """【主题合并测试】【旧版文件】只有 JSON 时写入原文件，避免创建优先级更高的 TOML"""
        parent = self.target.parent.joinpath("mark-shot")
        parent.mkdir()
        legacy = parent / "config.json"
        legacy.write_text('{"ui":{"theme":"light","apply_matugen":true},"history":{"limit":17}}')
        self.snippet.write_text('[ui]\ntheme="dark"\n[theme]\naccent="#123456"\n')
        env = dict(os.environ, XDG_CONFIG_HOME=str(self.target.parent))
        env.pop("MARK_SHOT_CONFIG_FILE", None)
        env.pop("MARK_SHOT_CONFIG_DIR", None)
        result = subprocess.run([sys.executable, str(SCRIPT), str(self.snippet)], env=env, capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((parent / "config.toml").exists())
        root = json.loads(legacy.read_text())
        self.assertEqual(root["history"]["limit"], 17)
        self.assertEqual(root["ui"], {"theme": "light", "apply_matugen": True})
        self.assertEqual(root["matugen"]["ui"]["theme"], "dark")

    def test_waits_for_the_same_config_lock_as_settings(self):
        """【主题合并测试】【并发保存】持锁更新开关后才允许脚本读取文件，验证最后保存的开关未丢失"""
        self.target.write_text('[ui]\napply_matugen=true\n')
        self.snippet.write_text('[theme]\naccent="#123456"\n')
        lock_path = self.target.with_suffix(".toml.history.lock")
        with lock_path.open("ab") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            with subprocess.Popen([sys.executable, str(SCRIPT), str(self.snippet), str(self.target)]) as process:
                with self.assertRaises(subprocess.TimeoutExpired):
                    process.wait(timeout=0.2)
                self.target.write_text('[ui]\napply_matugen=false\n')
                fcntl.flock(lock, fcntl.LOCK_UN)
                self.assertEqual(process.wait(timeout=3), 0)
        data = tomllib.loads(self.target.read_text())
        self.assertIs(data["ui"]["apply_matugen"], False)
        self.assertEqual(data["matugen"]["theme"]["accent"], "#123456")


if __name__ == '__main__':
    unittest.main()
