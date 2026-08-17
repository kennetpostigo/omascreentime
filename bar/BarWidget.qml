import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Ui
import "Model.js" as Model
import "../overlay" as Time

Panel {
  id: root
  moduleName: "postman.omascreentime"
  ipcTarget: "postman.omascreentime"

  property var status: null

  function trackerPath() {
    var url = String(Qt.resolvedUrl("../target/release/omascreentime-track"))
    return url.replace(/^file:\/\//, "")
  }

  function stateDir() {
    var xdg = Quickshell.env("XDG_STATE_HOME")
    if (xdg) return xdg + "/omascreentime"
    return (Quickshell.env("HOME") || "/home") + "/.local/state/omascreentime"
  }

  function trackerArgs(command) {
    return [
      trackerPath(),
      command,
      "--idle-sec", String(Math.max(0, Number(setting("idleTimeoutSec", 60)) || 0)),
      "--keep-days", String(Math.max(7, Number(setting("keepDays", 31)) || 31)),
      "--goal-min", String(Math.max(0, Number(setting("dailyGoalMin", 480)) || 0))
    ]
  }

  function applyStatus(ev) {
    if (!ev || ev.v !== 1) return
    if (ev.type === "status" || ev.type === "view")
      root.status = ev
  }

  function refresh() {
    statusProc.command = trackerArgs("status")
    statusProc.running = true
  }

  function ensure() {
    ensureProc.command = trackerArgs("ensure")
    ensureProc.running = true
  }

  readonly property bool iconOnly: {
    var v = setting("iconOnly", false)
    return v === true || v === "true"
  }
  readonly property bool vertical: bar ? bar.vertical : false
  readonly property string glyph: Model.glyph()
  readonly property var verticalLines: Model.verticalLines(status, iconOnly)
  readonly property real openPanelIndicatorWidth: {
    if (root.iconOnly && !root.vertical && iconGlyph)
      return Math.max(1, Math.round(iconGlyph.tightWidth))
    return button.labelWidth
  }
  readonly property real openPanelIndicatorHeight: Math.max(Style.space(10), Math.round(Style.bar.iconSlot * 0.55))

  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  function setGoalMin(mins) {
    var next = Math.max(0, Number(mins) || 0)
    var entry = { id: root.moduleName }
    for (var key in root.settings) if (key !== "id") entry[key] = root.settings[key]
    entry.dailyGoalMin = next
    root.settings = entry
    if (root.bar && root.bar.shell && typeof root.bar.shell.updateEntryInline === "function")
      root.bar.shell.updateEntryInline(root.moduleName, entry)
    if (explorer && typeof explorer.applyGoalMin === "function")
      explorer.applyGoalMin(next)
  }

  function toggleIconOnly() {
    var next = !root.iconOnly
    var entry = { id: root.moduleName }
    for (var key in root.settings) if (key !== "id") entry[key] = root.settings[key]
    entry.iconOnly = next
    root.settings = entry
    if (root.bar && root.bar.shell && typeof root.bar.shell.updateEntryInline === "function")
      root.bar.shell.updateEntryInline(root.moduleName, entry)
  }

  Component.onCompleted: {
    ensure()
    refresh()
  }

  onOpenedChanged: {
    if (opened)
      explorer.startSession()
    else
      explorer.persistSession()
  }

  Timer {
    interval: 45000
    running: true
    repeat: true
    onTriggered: {
      if (!root.status)
        root.refresh()
    }
  }

  Process {
    id: ensureProc
    stdout: SplitParser {
      onRead: function(line) {
        var ev = Model.parseLine(line)
        if (ev) root.applyStatus(ev)
      }
    }
  }

  Process {
    id: statusProc
    stdout: SplitParser {
      onRead: function(line) {
        var ev = Model.parseLine(line)
        if (ev) root.applyStatus(ev)
      }
    }
  }

  FileView {
    id: snapshotFile
    path: root.stateDir() + "/snapshot.json"
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      var ev = Model.parseLine(text())
      if (ev) root.applyStatus(ev)
    }
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: root.vertical
      ? ""
      : Model.chipText(root.status, root.iconOnly, false)
    labelVisible: !root.vertical && !root.iconOnly
    hasVisualContent: root.vertical ? root.verticalLines.length > 0 : text !== ""
    fixedHeight: root.vertical ? root.verticalLines.length * Style.bar.iconSlot : -1
    horizontalMargin: 8.5
    tooltipText: Model.chipTooltip(root.status)
    onPressed: function(b) {
      if (b === Qt.RightButton) root.toggleIconOnly()
      else if (b === Qt.MiddleButton) root.refresh()
      else if (root.opened) root.close()
      else root.open()
    }

    OpticalGlyph {
      id: iconGlyph
      visible: !root.vertical && root.iconOnly
      anchors.fill: parent
      text: root.glyph
      fontFamily: button.fontFamily
      fontSize: button.fontSize
      color: button.foreground
    }

    Column {
      visible: root.vertical
      anchors.fill: parent

      Repeater {
        model: root.verticalLines

        OpticalGlyph {
          required property string modelData
          width: button.width
          height: Style.bar.iconSlot
          text: modelData
          fontFamily: button.fontFamily
          fontSize: modelData === root.glyph
            ? Style.font.icon
            : (modelData.length > 3 ? button.fontSize * 0.9 : button.fontSize)
          color: button.foreground
        }
      }
    }
  }

  KeyboardPanel {
    id: panel
    anchorItem: button
    owner: root
    bar: root.bar
    open: root.opened
    focusTarget: keyCatcher
    contentWidth: panel.fittedContentWidth(Style.space(420))
    contentHeight: panel.fittedContentHeight(explorer.contentHeight, Style.space(560))

    PanelKeyCatcher {
      id: keyCatcher
      anchors.fill: parent
      blocked: explorer.pickerOpen
      onMoveRequested: function(dx, dy) {
        if (dy !== 0) explorer.scrollBy(-dy * Style.space(24))
      }
      onActivateRequested: explorer.setTab("goals")
      onCloseRequested: root.close()
      onTabRequested: function(direction) { root.switchPanel(direction) }
      onTextKey: function(t) {
        if (t === "1") explorer.setTab("today")
        else if (t === "2") explorer.setTab("week")
        else if (t === "3" || t === "p" || t === "P") explorer.setTab("goals")
        else if (t === "r" || t === "R") explorer.refreshView()
        else if (t === "g") explorer.scrollHome()
        else if (t === "G") explorer.scrollEnd()
        else if (t === "j") explorer.moveSelection(1)
        else if (t === "k") explorer.moveSelection(-1)
      }

      Time.Overlay {
        id: explorer
        width: parent.width
        height: Math.min(parent.height, contentHeight)
        opened: root.opened
        panelOwner: root
        bar: root.bar
      }
    }
  }
}
