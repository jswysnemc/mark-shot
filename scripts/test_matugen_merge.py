"""【主题合并测试】【命令行】在临时配置目录验证主题更新和失败时的文件保护"""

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
        self.legacy = self.target.with_name("config.json")
        self.backup = self.target.with_name("config.json.bak-before-mark-shot-toml")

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
        original = b'["theme"] # palette\r\n  "accent"  = "#000000"  # keep\r\nother = "a#b"\r\n\r\n'
        self.target.write_bytes(original)
        self.target.chmod(0o600)
        self.merge()
        self.merge()
        self.assertEqual(self.target.read_bytes(), original.replace(b'#000000', b'#123456'))
        self.assertEqual(self.target.stat().st_mode & 0o777, 0o600)

    def test_ignores_lookalikes_in_multiline_strings_and_table_arrays(self):
        """【主题合并测试】【作用域】即使字符串或表数组内出现相同键也只改目标主题"""
        original = 'notes = """\n[theme]\naccent = "fake"\n"""\n[theme]\n[[items]]\naccent = "other"\n'
        self.target.write_text(original, encoding="utf-8")
        self.merge()
        expected = tomllib.loads(original)
        expected['theme']['accent'] = '#123456'
        self.assertEqual(tomllib.loads(self.target.read_text()), expected)

    def test_dotted_keys_and_nested_tables(self):
        """【主题合并测试】【嵌套覆盖】保留点号键、字符串转义与其他字段，按需创建新表"""
        self.target.write_text("ui.theme='light' # keep\n[annotations]\nhandles.color='old'\n")
        snippet = '[ui]\ntheme="dark"\n[annotations.handles]\ncolor="#ffeedd"\n[theme]\n"a.b"="x#y"\n'
        self.merge(snippet)
        self.assertEqual(tomllib.loads(self.target.read_text()), tomllib.loads(snippet))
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

    def test_legacy_backup_is_private_and_never_overwritten(self):
        """【主题合并测试】【旧版备份】首次生成私有备份，后续操作保留原备份和源文件"""
        self.legacy.write_bytes(b'{"language":"en"}')
        self.merge()
        self.assertEqual(self.backup.read_bytes(), self.legacy.read_bytes())
        self.assertEqual(self.backup.stat().st_mode & 0o077, 0)
        self.target.unlink()
        self.legacy.write_bytes(b'{}')
        self.merge()
        self.assertEqual(self.backup.read_bytes(), b'{"language":"en"}')
        self.assertEqual(self.legacy.read_bytes(), b'{}')

    def test_backup_failure_prevents_new_config(self):
        """【主题合并测试】【备份失败】备份路径被目录占用时禁止切换到新配置"""
        self.legacy.write_bytes(b'{}')
        self.backup.mkdir()
        self.merge(success=False)
        self.assertFalse(self.target.exists())
        self.assertEqual(self.legacy.read_bytes(), b'{}')


if __name__ == '__main__':
    unittest.main()
