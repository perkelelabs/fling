import Gio from 'gi://Gio';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const IFACE_XML = `
<node>
  <interface name="io.github.matti.Fling">
    <method name="FocusedWindow">
      <arg type="u" direction="out" name="pid"/>
      <arg type="s" direction="out" name="wm_class"/>
      <arg type="s" direction="out" name="title"/>
    </method>
    <method name="ActivateApp">
      <arg type="s" direction="in" name="desktop_id"/>
      <arg type="b" direction="out" name="activated"/>
    </method>
  </interface>
</node>
`;

const DBUS_PATH = '/io/github/matti/Fling';
const FLING_WM_CLASS = 'io.github.matti.Fling';

export default class FlingExtension extends Extension {
    enable() {
        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE_XML, this);
        this._dbus.export(Gio.DBus.session, DBUS_PATH);
        this._mapId = global.window_manager.connect('map', (_wm, actor) => {
            this._onMap(actor.meta_window);
        });
    }

    disable() {
        if (this._mapId) {
            global.window_manager.disconnect(this._mapId);
            this._mapId = 0;
        }
        if (this._dbus) {
            this._dbus.unexport();
            this._dbus = null;
        }
    }

    FocusedWindow() {
        const win = global.display.focus_window;
        if (!win)
            return [0, '', ''];
        const pid = win.get_pid();
        return [pid > 0 ? pid : 0, win.get_wm_class() ?? '', win.get_title() ?? ''];
    }

    ActivateApp(desktopId) {
        if (!desktopId)
            return false;
        const app = Shell.AppSystem.get_default().lookup_app(desktopId);
        if (!app)
            return false;
        const windows = app.get_windows();
        if (windows.length > 0) {
            Main.activateWindow(windows[0]);
            return true;
        }
        app.launch(0, -1, Shell.AppLaunchGpu.APP_PREF);
        return true;
    }

    _onMap(win) {
        if (!win || win.get_wm_class() !== FLING_WM_CLASS)
            return;
        const monitor = global.display.get_current_monitor();
        const area = win.get_work_area_for_monitor(monitor);
        const frame = win.get_frame_rect();
        const x = Math.round(area.x + (area.width - frame.width) / 2);
        const y = Math.round(area.y + (area.height - frame.height) * 0.34);
        win.move_frame(false, x, y);
        Main.activateWindow(win);
    }
}
