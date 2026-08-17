import QtQuick
import qs.Commons
import "OverlayModel.js" as Model

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  property real ringSize: Style.space(116)
  property real ringBaseWidth: Style.space(14)
  property real ringHoverWidth: Style.space(19)

  implicitWidth: ringSize
  implicitHeight: ringSize

  readonly property real size: Math.min(width, height)
  readonly property real cx: width / 2
  readonly property real cy: height / 2
  readonly property real ringRadius: size / 2 - ringHoverWidth / 2
  readonly property real hubR: Math.max(8, ringRadius - ringHoverWidth / 2)

  function paint() { canvas.requestPaint() }

  onWidthChanged: paint()
  onHeightChanged: paint()

  Connections {
    target: overlay
    function onHoverTickChanged() { canvas.requestPaint() }
    function onHoverIdChanged() { canvas.requestPaint() }
    function onFocusIdChanged() { canvas.requestPaint() }
    function onSlicesChanged() { canvas.requestPaint() }
    function onViewChanged() { canvas.requestPaint() }
  }

  function sliceColor(hex, alpha) {
    var s = String(hex || "#64748B").replace(/[#\s]/g, "")
    if (s.length === 8) s = s.substring(0, 6)
    var r = parseInt(s.substring(0, 2), 16) / 255
    var g = parseInt(s.substring(2, 4), 16) / 255
    var b = parseInt(s.substring(4, 6), 16) / 255
    return Qt.rgba(r, g, b, alpha)
  }

  Canvas {
    id: canvas
    anchors.fill: parent
    renderTarget: Canvas.FramebufferObject
    antialiasing: true
    onPaint: {
      var ctx = getContext("2d")
      ctx.reset()
      ctx.clearRect(0, 0, width, height)
      if (!overlay) return
      var slices = overlay.slices || []
      if (!slices.length) return
      var hovered = overlay.hoverId || overlay.focusId || ""
      var anyHovered = hovered !== ""
      var toRad = Math.PI / 180
      var i
      for (i = 0; i < slices.length; i++) {
        var slice = slices[i]
        var sweep = Number(slice.sweepDeg) || 0
        if (sweep <= 0) continue
        var active = slice.id === hovered
        ctx.lineWidth = active ? root.ringHoverWidth : root.ringBaseWidth
        ctx.strokeStyle = root.sliceColor(slice.fill || "#64748B", anyHovered && !active ? 0.45 : 1.0)
        ctx.beginPath()
        ctx.arc(root.cx, root.cy, root.ringRadius, (Number(slice.startDeg) || 0) * toRad, ((Number(slice.startDeg) || 0) + sweep) * toRad, false)
        ctx.stroke()
      }
    }
  }

  HubLabel {
    width: root.hubR * 2
    height: root.hubR * 2
    anchors.centerIn: parent
    overlay: root.overlay
    foreground: root.foreground
  }

  EmptyState {
    anchors.fill: parent
    overlay: root.overlay
    foreground: root.foreground
  }

  MouseArea {
    anchors.fill: parent
    hoverEnabled: true
    preventStealing: true
    enabled: overlay && overlay.slices && overlay.slices.length > 0
    cursorShape: Qt.ArrowCursor
    onPositionChanged: function(mouse) {
      if (!overlay) return
      var hit = Model.hitTestSlices(mouse.x, mouse.y, root.cx, root.cy, overlay.slices, root.hubR)
      if (hit.kind === "slice") {
        overlay.syncSelection(hit.slice.id)
        cursorShape = Qt.PointingHandCursor
      } else {
        cursorShape = Qt.ArrowCursor
      }
    }
    onClicked: function(mouse) {
      if (!overlay) return
      var hit = Model.hitTestSlices(mouse.x, mouse.y, root.cx, root.cy, overlay.slices, root.hubR)
      if (hit.kind === "slice") overlay.pinApp(hit.slice.id)
    }
  }
}
