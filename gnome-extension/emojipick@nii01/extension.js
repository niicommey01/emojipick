import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const IFACE = `<node>
  <interface name="org.gnome.Shell.Extensions.Emojipick">
    <method name="GetFocusedWindow">
      <arg type="s" direction="out" name="json"/>
    </method>
    <method name="ActivateWindow">
      <arg type="u" direction="in" name="id"/>
      <arg type="b" direction="out" name="ok"/>
    </method>
  </interface>
</node>`;

const OBJECT_PATH = '/org/gnome/Shell/Extensions/Emojipick';

export default class EmojipickExtension extends Extension {
    enable() {
        this._settings = this.getSettings();
        this._dbus = Gio.DBusExportedObject.wrapJSObject(IFACE, this);
        this._dbus.export(Gio.DBus.session, OBJECT_PATH);

        Main.wm.addKeybinding(
            'open-picker',
            this._settings,
            Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
            Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW,
            () => this._open('grid'));

        this._quickBound = this._settings.get_boolean('enable-quick');
        if (this._quickBound) {
            Main.wm.addKeybinding(
                'open-quick',
                this._settings,
                Meta.KeyBindingFlags.IGNORE_AUTOREPEAT,
                Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW,
                () => this._open('quick'));
        }
    }

    disable() {
        Main.wm.removeKeybinding('open-picker');
        if (this._quickBound) {
            Main.wm.removeKeybinding('open-quick');
            this._quickBound = false;
        }
        if (this._dbus) {
            this._dbus.unexport();
            this._dbus = null;
        }
        this._settings = null;
    }

    _open(mode) {
        const command = GLib.find_program_in_path('emojipick')
            ?? `${GLib.get_home_dir()}/.local/bin/emojipick`;
        try {
            GLib.spawn_command_line_async(
                `${GLib.shell_quote(command)} ${mode}`);
        } catch (error) {
            Main.notify('Emojipick', `Could not launch emojipick: ${error.message}`);
        }
    }

    GetFocusedWindow() {
        const window = global.display.focus_window;
        if (!window)
            return 'null';

        return JSON.stringify({
            id: window.get_id(),
            app_id: window.get_wm_class() || window.get_wm_class_instance() || '',
            title: window.get_title() || '',
            pid: window.get_pid(),
        });
    }

    ActivateWindow(id) {
        const window = global.display
            .get_tab_list(Meta.TabList.NORMAL_ALL, null)
            .find(candidate => candidate.get_id() === id);
        if (!window)
            return false;

        window.activate(global.get_current_time());
        return true;
    }
}
