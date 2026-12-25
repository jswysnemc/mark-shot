"""【GNOME虚拟机】【贴图回归】验证定位、截图像素和层级恢复"""

import base64
from io import BytesIO

from PIL import Image

from annotations import config
from session import DESKTOP_APP_ID


def run(session, binary, overrides):
    """【GNOME虚拟机】【贴图流程】按 session、binary 和 overrides 运行定位及二次截图，返回测试结果"""
    session.key("esc")
    session.setup(config(session) + """[pinned]
always_on_top=true
border_enabled=false
[capture]
hide_own_windows=false
""")
    position = (41, 153)
    color = (200, 20, 120)
    source = session.remote + "/source.png"
    png = BytesIO()
    Image.new("RGB", (230, 130), color).save(png, format="PNG")
    session.guest("""
import base64
Path(values[0]).write_bytes(base64.b64decode(values[1]))
""", [source, base64.b64encode(png.getvalue()).decode()])
    pin = session.launch(binary, ["--pin", "--position", "41,153", source], name="pin", overrides=overrides)

    def pin_window():
        """【GNOME虚拟机】【贴图识别】返回本次进程窗口状态，未出现时返回空"""
        return next((w for w in session.windows("mark-shot-pin") if w["pid"] == pin), None)

    def positioned_pin():
        """【GNOME虚拟机】【贴图位置】返回在原选区且已置顶的窗口，否则返回空"""
        window = pin_window()
        if window and window["above"] and window["mapped"] and (window["x"], window["y"]) == position:
            return window
        return None

    before = session.wait(positioned_pin, "贴图未在原选区置顶")
    assert before["app"] == DESKTOP_APP_ID, before
    settings = session.launch(binary, ["--settings"], name="settings", overrides=overrides)
    shown = session.wait(lambda: session.windows("mark-shot-settings"), "设置未打开")[0]
    assert shown["app"] == DESKTOP_APP_ID, shown
    session.stop(settings)
    capture = session.launch(binary, ["--speed"], name="secondary-capture", overrides=overrides)

    def editor_window():
        """【GNOME虚拟机】【屏幕授权】返回本次截图编辑器，等待期间确认门户授权"""
        shown = next((w for w in session.windows("mark-shot") if w["pid"] == capture and w["fullscreen"]), None)
        if not shown:
            session.authorize()
        return shown

    editor = session.wait(editor_window, "截图编辑器未出现", timeout=25)
    assert editor["app"] == DESKTOP_APP_ID, editor
    session.wait(lambda: (w := pin_window()) and not w["above"], "贴图遮挡截图编辑器")
    with Image.open(session.screenshot("capture-with-pin")) as screenshot:
        assert screenshot.convert("RGB").getpixel((80, 175)) == color, "冻结画面遗漏旧贴图"
    session.stop(capture)
    session.wait(lambda: not any(w["id"] == editor["id"] for w in session.windows()), "截图窗口未关闭")
    assert session.wait(positioned_pin, "截图结束后贴图未恢复")["id"] == before["id"]
    return {"desktop_identity": DESKTOP_APP_ID, "position": position,
            "pin_pixels_preserved": True, "pin_window_preserved": True}
