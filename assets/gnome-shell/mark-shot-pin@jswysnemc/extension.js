import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {PinBus} from './pinBus.js';
import {PinWindows} from './pinWindows.js';

export default class MarkShotPin extends Extension {
    /** 【GNOME贴图】【启用扩展】无参数，开始监听窗口并导出接口，无返回值 */
    enable() {
        this._windows = new PinWindows();
        this._bus = new PinBus(this._windows);
    }

    /** 【GNOME贴图】【停用扩展】无参数，撤销总线接口和临时窗口状态，无返回值 */
    disable() {
        this._bus?.destroy();
        this._bus = null;
        this._windows?.destroy();
        this._windows = null;
    }
}
