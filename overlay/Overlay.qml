import Quickshell
import Quickshell.Io
import QtQuick
import qs.Commons
import qs.Ui
import "OverlayModel.js" as Model

Item {
  id: root

  property var panelOwner: null
  property var bar: null
  property var manifest: null
  property bool opened: false

  property var view: null
  property var apps: []
  property var slices: []
  property string hoverId: ""
  property string focusId: ""
  property int hoverTick: 0
  property int selectedIndex: 0
  property bool patternsOpen: false
  property string tab: "today"
  property bool protoReady: false
  property bool daemon: false
  property bool tracking: false
  property bool idle: false
  property bool locked: false
  property bool loading: false
  property bool missingBinary: false
  property string error: ""
  property string activeLabel: ""
  property string weekHint: ""
  property string snapshotPath: ""

  readonly property color foreground: bar ? bar.foreground : Color.popups.text
  readonly property var hoverSlice: Model.sliceById(slices, hoverId)
  readonly property real ringSize: Style.space(116)
  readonly property int contentHeight: Math.ceil(hero.implicitHeight + Style.space(12) + body.implicitHeight)

  implicitWidth: Style.space(420)
  readonly property bool pickerOpen: goalsPanel.pickerOpen
  implicitHeight: contentHeight

  function homeDir() {
    return Quickshell.env("HOME") || "/home"
  }

  function stateDir() {
    var xdg = Quickshell.env("XDG_STATE_HOME")
    if (xdg) return xdg + "/omascreentime"
    return homeDir() + "/.local/state/omascreentime"
  }

  function trackerPath() {
    var dir = (root.manifest && root.manifest.__sourceDir) || ""
    if (dir)
      return String(dir).replace(/\/$/, "") + "/target/release/omascreentime-track"
    var url = String(Qt.resolvedUrl("../target/release/omascreentime-track"))
    return url.replace(/^file:\/\//, "")
  }

  function idleSec() {
    if (root.panelOwner && typeof root.panelOwner.setting === "function")
      return Math.max(0, Number(root.panelOwner.setting("idleTimeoutSec", 60)) || 0)
    return 60
  }

  function keepDays() {
    if (root.panelOwner && typeof root.panelOwner.setting === "function")
      return Math.max(7, Number(root.panelOwner.setting("keepDays", 31)) || 31)
    return 31
  }

  function goalMin() {
    if (root.panelOwner && typeof root.panelOwner.setting === "function")
      return Math.max(0, Number(root.panelOwner.setting("dailyGoalMin", 480)) || 0)
    return 480
  }

  function geom() {
    var hoverW = Style.space(19)
    var rad = root.ringSize / 2 - hoverW / 2
    return {
      sliceGapDeg: 1.5,
      innerR: Math.max(4, rad - hoverW / 2),
      outerR: rad + hoverW / 2
    }
  }

  function accentHex() {
    return Model.colorToHex(Color.accent)
  }

  function relayout() {
    var rows = Model.groupedApps(root.apps, 6)
    var fills = Model.sliceColors(rows.length, accentHex())
    var next = []
    var i
    for (i = 0; i < rows.length; i++) {
      var row = rows[i]
      next.push({
        id: row.id,
        name: row.name,
        ms: row.ms,
        pct: row.pct,
        kind: row.kind || "app",
        fill: Model.sliceFill(i, row.kind, accentHex(), rows.length) || fills[i]
      })
    }
    root.slices = Model.layoutSlices(next, -90, geom())
  }

  function applyView(ev) {
    if (!ev || ev.v !== 1 || ev.type !== "view") return
    if (ev.__badVersion) {
      root.error = "Unsupported tracker protocol"
      return
    }
    root.view = ev
    root.apps = ev.apps || []
    root.daemon = ev.daemon === true
    root.tracking = ev.tracking === true
    root.idle = ev.idle === true
    root.locked = ev.locked === true
    root.activeLabel = ev.activeLabel || ""
    root.error = ""
    root.missingBinary = false
    if (root.selectedIndex >= root.apps.length)
      root.selectedIndex = Math.max(0, root.apps.length - 1)
    relayout()
    if (root.hoverId)
      syncSelection(root.hoverId)
  }

  function applyStatus(ev) {
    if (!ev || ev.type !== "status") return
    root.daemon = ev.daemon === true
    root.tracking = ev.tracking === true
    root.idle = ev.idle === true
    root.locked = ev.locked === true
    root.activeLabel = ev.activeLabel || ""
    if (root.panelOwner && typeof root.panelOwner.applyStatus === "function")
      root.panelOwner.applyStatus(ev)
  }

  function applyLine(line) {
    var ev = Model.parseLine(line)
    if (!ev) return
    if (ev.__badVersion) {
      root.error = "Unsupported tracker protocol"
      return
    }
    if (ev.type === "view") applyView(ev)
    else if (ev.type === "status") applyStatus(ev)
    else if (ev.type === "error") root.error = ev.message || "Tracker error"
    else if (ev.type === "proto") root.protoReady = true
  }

  function syncSelection(id) {
    root.hoverId = id || ""
    root.hoverTick += 1
    if (!id) return
    for (var i = 0; i < root.apps.length; i++) {
      if (root.apps[i].id === id) {
        root.selectedIndex = i
        return
      }
    }
  }

  function pinApp(id) {
    var next = String(id || "")
    if (next && next === root.focusId)
      root.focusId = ""
    else
      root.focusId = next
    if (next) syncSelection(next)
  }

  function moveSelection(delta) {
    if (!root.apps.length) return
    var next = root.selectedIndex + delta
    if (next < 0) next = 0
    if (next >= root.apps.length) next = root.apps.length - 1
    syncSelection(root.apps[next].id)
  }

  function setTab(name) {
    var next = String(name || "today")
    if (next !== "today" && next !== "week" && next !== "goals") next = "today"
    root.tab = next
    root.patternsOpen = next !== "today"
    panelScroll.contentY = 0
  }

  function togglePatterns() {
    setTab(root.tab === "goals" ? "today" : "goals")
  }

  function cycleGoal() {
    var ring = [240, 360, 480, 600, 0]
    var cur = goalMin()
    var idx = ring.indexOf(cur)
    var next = ring[(idx + 1) % ring.length]
    if (idx < 0) next = 480
    setDailyGoal(next)
  }

  function setDailyGoal(mins) {
    if (root.panelOwner && typeof root.panelOwner.setGoalMin === "function")
      root.panelOwner.setGoalMin(mins)
    else
      applyGoalMin(mins)
  }

  function applyGoalMin(mins) {
    goalProc.command = [trackerPath(), "goal", String(Math.max(0, Number(mins) || 0))]
    goalProc.running = true
  }

  function setAppGoal(id, mins) {
    var app = String(id || "").trim()
    if (!app) return
    goalProc.command = [trackerPath(), "app-goal", "set", app, String(Math.max(0, Number(mins) || 0))]
    goalProc.running = true
  }

  function deleteAppGoal(id) {
    var app = String(id || "").trim()
    if (!app) return
    goalProc.command = [trackerPath(), "app-goal", "del", app]
    goalProc.running = true
  }

  function scrollBy(dy) {
    var flick = panelScroll
    if (!flick || flick.contentHeight <= flick.height) return
    flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, flick.contentY + dy))
  }

  function scrollHome() {
    panelScroll.contentY = 0
  }

  function scrollEnd() {
    panelScroll.contentY = Math.max(0, panelScroll.contentHeight - panelScroll.height)
  }

  function trackerArgs(command) {
    return [
      trackerPath(),
      command,
      "--idle-sec", String(idleSec()),
      "--keep-days", String(keepDays()),
      "--goal-min", String(goalMin())
    ]
  }

  function startSession() {
    root.error = ""
    root.weekHint = ""
    root.snapshotPath = stateDir() + "/snapshot.json"
    snapshotFile.reload()
    ensureTracker()
    refreshView()
  }

  function persistSession() {
    root.weekHint = ""
  }

  function ensureTracker() {
    ensureProc.command = trackerArgs("ensure")
    ensureProc.running = true
  }

  function refreshView() {
    if (!root.view)
      root.loading = true
    viewProc.command = trackerArgs("view")
    viewProc.running = true
  }

  function dismiss() {
    if (root.panelOwner && typeof root.panelOwner.close === "function")
      root.panelOwner.close()
  }

  Component.onCompleted: {
    protoProc.command = [trackerPath(), "proto"]
    protoProc.running = true
  }

  onOpenedChanged: {
    if (opened) startSession()
    else persistSession()
  }

  Timer {
    interval: 8000
    running: root.opened
    repeat: true
    onTriggered: {
      if (!snapshotFile.path)
        root.refreshView()
    }
  }

  Process {
    id: protoProc
    stdout: SplitParser {
      onRead: function(line) { root.applyLine(line) }
    }
    onExited: function(code) {
      if (code === 0) root.protoReady = true
      else root.missingBinary = true
    }
  }

  Process {
    id: ensureProc
    stdout: SplitParser {
      onRead: function(line) { root.applyLine(line) }
    }
    onExited: function(code) {
      if (code !== 0 && code !== 130)
        root.missingBinary = true
    }
  }

  Process {
    id: viewProc
    stdout: SplitParser {
      onRead: function(line) { root.applyLine(line) }
    }
    onExited: function() { root.loading = false }
  }

  Process {
    id: goalProc
    stdout: SplitParser {
      onRead: function(line) { root.applyLine(line) }
    }
  }

  FileView {
    id: snapshotFile
    path: root.opened ? root.snapshotPath : ""
    watchChanges: true
    printErrors: false
    onFileChanged: reload()
    onLoaded: {
      if (root.pickerOpen) return
      var ev = Model.parseLine(text())
      if (ev && ev.type === "view") root.applyView(ev)
    }
  }

  Hero {
    id: hero
    width: parent.width
    overlay: root
    foreground: root.foreground
  }

  Flickable {
    id: panelScroll
    anchors.top: hero.bottom
    anchors.topMargin: Style.space(12)
    anchors.left: parent.left
    anchors.right: parent.right
    anchors.bottom: parent.bottom
    contentWidth: width
    contentHeight: body.implicitHeight
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    interactive: contentHeight > height

    Column {
      id: body
      width: panelScroll.width
      spacing: Style.space(12)

      Meter {
        width: parent.width
        visible: root.tab === "today" && root.view && root.view.goals && Number(root.view.goals.dailyMin) > 0
        implicitHeight: visible ? Style.space(5) : 0
        value: root.view && root.view.goals ? Number(root.view.goals.todayMs) : 0
        total: root.view && root.view.goals ? Number(root.view.goals.dailyMs) : 1
        foreground: root.foreground
        fill: Color.accent
      }

      EmptyState {
        width: parent.width
        visible: root.tab === "today" && !root.apps.length && !root.missingBinary && !root.error
        implicitHeight: visible ? Style.space(132) : 0
        overlay: root
        foreground: root.foreground
      }

      Item {
        width: parent.width
        visible: root.tab === "today" && (root.apps.length > 0 || root.missingBinary || root.error)
        implicitHeight: {
          if (root.missingBinary || (root.error && !root.apps.length))
            return root.ringSize
          return Math.max(root.ringSize, legend.implicitHeight)
        }

        MouseArea {
          anchors.fill: parent
          hoverEnabled: true
          z: -1
          onExited: root.syncSelection("")
        }

        DonutCanvas {
          id: donut
          width: root.ringSize
          height: root.ringSize
          anchors.left: parent.left
          anchors.verticalCenter: parent.verticalCenter
          overlay: root
          foreground: root.foreground
        }

        AppList {
          id: legend
          anchors.left: donut.right
          anchors.leftMargin: Style.space(16)
          anchors.right: parent.right
          anchors.verticalCenter: parent.verticalCenter
          overlay: root
          foreground: root.foreground
        }
      }

      TrendChart {
        width: parent.width
        overlay: root
        foreground: root.foreground
      }

      WeekPanel {
        width: parent.width
        overlay: root
        foreground: root.foreground
      }

      GoalsPanel {
        id: goalsPanel
        width: parent.width
        overlay: root
        foreground: root.foreground
      }
    }
  }
}
