import GLib from 'gi://GLib';

const APP_ID = 'io.github.jswysnemc.MarkShot';
const LEGACY_PIN_ID = 'mark-shot-pin';
const PIN_TITLE = 'Pinned Mark Shot';
const CAPTURE_TITLE = 'mark-shot';

/** 【GNOME贴图】【窗口识别】按 window 的应用标识和标题返回是否为贴图 */
function isPin(window) {
    const id = window.get_wm_class();
    return id === LEGACY_PIN_ID || (id === APP_ID && window.get_title() === PIN_TITLE);
}

/** 【GNOME截图】【编辑器识别】按 window 的标识、标题和全屏状态判断是否为冻结画面编辑器 */
function isCapture(window) {
    const id = window.get_wm_class();
    return (id === APP_ID || id === 'mark-shot') && window.get_title() === CAPTURE_TITLE && window.is_fullscreen();
}

export class PinWindows {
    /** 【GNOME贴图】【窗口监听】无参数，跟踪已映射与随后映射的窗口，无返回值 */
    constructor() {
        this._windows = new Map();
        this._pins = new Map();
        this._captures = new Set();
        this._map = global.window_manager.connect('map', (_manager, actor) => {
            this._watch(actor.meta_window);
            this._place(actor.meta_window);
        });
        this._unmap = global.window_manager.connect('destroy', (_manager, actor) => this._forget(actor.meta_window));
        this._settle = 0;
        for (const actor of global.get_window_actors()) {
            this._watch(actor.meta_window);
        }
    }

    /** 【GNOME贴图】【资源回收】无参数，断开窗口监听并恢复扩展操作前的状态，无返回值 */
    destroy() {
        global.window_manager.disconnect(this._map);
        global.window_manager.disconnect(this._unmap);
        if (this._settle)
            GLib.Source.remove(this._settle);
        this._settle = 0;
        for (const [window, signals] of this._windows) {
            for (const signal of signals)
                window.disconnect(signal);
        }
        this._windows.clear();
        this._captures.clear();
        for (const [window, pin] of this._pins) {
            if (pin.hidden)
                window.unminimize();
            if (pin.suspended !== null)
                this._above(window, pin.suspended);
            if (pin.originalAbove !== null)
                this._above(window, pin.originalAbove);
        }
        this._pins.clear();
    }

    /** 【GNOME贴图】【定位置顶】按 pid 找到该进程唯一贴图，应用 position 和 top，返回是否找到 */
    configure(pid, position, top) {
        const window = this._findPin(pid);
        if (!window)
            return false;
        const pin = this._pin(window);
        if (pin.originalAbove === null)
            pin.originalAbove = window.is_above();
        if (position) {
            pin.position = position;
            this._schedule();
        }
        if (this._captures.size > 0) {
            pin.suspended = top;
            this._above(window, false);
        } else {
            this._above(window, top);
        }
        return true;
    }

    /** 【GNOME贴图】【原位显隐】按 pid 尝试最小化或恢复本进程窗口，返回是否找到；保留用户原有最小化状态 */
    setHidden(pid, hidden) {
        const window = this._findPin(pid);
        if (!window)
            return false;
        const pin = this._pin(window);
        if (hidden && !window.minimized) {
            pin.hidden = true;
            window.minimize();
        } else if (!hidden && pin.hidden) {
            pin.hidden = false;
            window.unminimize();
        }
        return true;
    }

    /** 【GNOME贴图】【进程匹配】按 pid 检查进程编号、应用标识和窗口角色，返回唯一贴图或空 */
    _findPin(pid) {
        const found = global.display.list_all_windows().filter(window => window.get_pid() === pid && isPin(window));
        return found.length === 1 ? found[0] : null;
    }

    /** 【GNOME贴图】【窗口登记】按 window 返回状态记录，首次登记时保留合成器层级 */
    _pin(window) {
        if (!this._pins.has(window)) {
            this._pins.set(window, {hidden: false, originalAbove: null, suspended: null, position: null});
            this._watch(window);
        }
        return this._pins.get(window);
    }

    /** 【GNOME贴图】【窗口监听】按 window 登记映射、属性更新和退出，信号共享一轮状态同步，无返回值 */
    _watch(window) {
        if (!window)
            return;
        if (!this._windows.has(window)) {
            const sync = () => this._schedule();
            this._windows.set(window, [
                window.connect('notify::wm-class', sync),
                window.connect('notify::title', sync),
                window.connect('notify::fullscreen', sync),
                window.connect('notify::minimized', sync),
                window.connect('shown', () => this._place(window)),
                window.connect('unmanaged', () => this._forget(window)),
            ]);
        }
        this._schedule();
    }

    /** 【GNOME贴图】【窗口注销】按 window 释放监听和临时状态，无返回值 */
    _forget(window) {
        const signals = this._windows.get(window);
        if (!signals)
            return;
        this._windows.delete(window);
        this._pins.delete(window);
        for (const signal of signals)
            window.disconnect(signal);
        this._schedule();
    }

    /** 【GNOME贴图】【原生置顶】按 window 和 top 更新窗口状态，无变更时不触发合成器动作 */
    _above(window, top) {
        if (window.is_above() !== top) {
            if (top)
                window.make_above();
            else
                window.unmake_above();
        }
    }

    /** 【GNOME贴图】【首次定位】按 window 应用待处理坐标，保留尚未完成的请求供首次显示时重试 */
    _place(window) {
        const pin = this._pins.get(window);
        if (!pin?.position)
            return;
        const [x, y] = pin.position;
        window.move_frame(true, x, y);
        const frame = window.get_frame_rect();
        if (frame.x === x && frame.y === y)
            pin.position = null;
    }

    /** 【GNOME贴图】【事件合并】无参数，在本轮窗口变更处理后同步一次，避免中间状态闪动 */
    _schedule() {
        if (!this._settle) {
            this._settle = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                this._settle = 0;
                this._sync();
                return GLib.SOURCE_REMOVE;
            });
        }
    }

    /** 【GNOME截图】【层级恢复】无参数，冻结画面出现后降低贴图层级，最后一个截图窗口退出时恢复 */
    _sync() {
        // 1. 【GNOME截图】【冻结窗口】仅统计已进入窗口管理且未最小化的全屏截图编辑器
        this._captures.clear();
        for (const window of this._windows.keys()) {
            if (isCapture(window) && !window.minimized)
                this._captures.add(window);
            if (isPin(window)) {
                const first = !this._pins.has(window);
                const pin = this._pin(window);
                if (first && window.get_wm_class() === LEGACY_PIN_ID) {
                    pin.originalAbove = window.is_above();
                    this._above(window, true);
                }
                this._place(window);
            }
        }
        // 2. 【GNOME截图】【临时置顶】保留贴图本身和位置，仅在冻结画面存在时调整层级
        for (const [window, pin] of this._pins) {
            if (this._captures.size > 0) {
                pin.suspended ??= window.is_above();
                this._above(window, false);
            } else if (pin.suspended !== null) {
                this._above(window, pin.suspended);
                pin.suspended = null;
            }
        }
    }
}
