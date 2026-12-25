import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

const PATH = '/org/gnome/Shell/Extensions/MarkShotPin';
const INTERFACE = [
    '<node><interface name="org.gnome.Shell.Extensions.MarkShotPin">',
    '<method name="ApiVersion"><arg type="u" direction="out"/></method>',
    '<method name="PointerPosition"><arg type="i" direction="out"/><arg type="i" direction="out"/></method>',
    '<method name="ConfigurePin">',
    '<arg type="b" direction="in" name="position"/>',
    '<arg type="i" direction="in" name="x"/>',
    '<arg type="i" direction="in" name="y"/>',
    '<arg type="b" direction="in" name="top"/>',
    '<arg type="b" direction="out"/>',
    '</method>',
    '<method name="SetPinHidden"><arg type="b" direction="in"/><arg type="b" direction="out"/></method>',
    '</interface></node>',
].join('');

export class PinBus {
    /** 【GNOME贴图】【总线导出】按 windows 建立 Shell 会话接口，仅供本地应用使用，无返回值 */
    constructor(windows) {
        this._windows = windows;
        this._pending = new Gio.Cancellable();
        this._dbus = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this);
        this._dbus.export(Gio.DBus.session, PATH);
    }

    /** 【GNOME贴图】【总线撤销】无参数，取消未完成的请求并撤下接口，无返回值 */
    destroy() {
        this._pending.cancel();
        this._dbus.unexport();
        this._dbus = null;
        this._pending = null;
        this._windows = null;
    }

    /** 【GNOME贴图】【接口版本】无参数，返回当前坐标与置顶接口版本 */
    ApiVersion() {
        return 1;
    }

    /** 【GNOME多屏】【指针坐标】无参数，返回全局逻辑坐标供多屏定位 */
    PointerPosition() {
        const [x, y] = global.get_pointer();
        return [Math.floor(x), Math.floor(y)];
    }

    /** 【GNOME贴图】【窗口配置】按 params 设置调用者贴图的位置与置顶，invocation 返回是否匹配 */
    ConfigurePinAsync([position, x, y, top], invocation) {
        this._withCaller(invocation, pid => this._windows.configure(pid, position ? [x, y] : null, top));
    }

    /** 【GNOME贴图】【窗口显隐】按 hidden 修改调用者自己的贴图，invocation 返回是否处理 */
    SetPinHiddenAsync([hidden], invocation) {
        this._withCaller(invocation, pid => this._windows.setHidden(pid, hidden));
    }

    /** 【GNOME贴图】【调用者校验】按 invocation 查询总线认证的进程编号，apply 返回操作结果，无直接返回值 */
    _withCaller(invocation, apply) {
        Gio.DBus.session.call('org.freedesktop.DBus', '/org/freedesktop/DBus',
            'org.freedesktop.DBus', 'GetConnectionUnixProcessID',
            new GLib.Variant('(s)', [invocation.get_sender()]), new GLib.VariantType('(u)'),
            Gio.DBusCallFlags.NONE, 200, this._pending, (connection, result) => {
                try {
                    const [pid] = connection.call_finish(result).deepUnpack();
                    invocation.return_value(new GLib.Variant('(b)', [!!this._windows && apply(pid)]));
                } catch (error) {
                    if (this._windows)
                        console.error('【GNOME贴图】【调用者校验】' + error);
                    invocation.return_value(new GLib.Variant('(b)', [false]));
                }
            });
    }
}
