import QtQuick
import qs.Commons
import "Format.js" as Format
import "OverlayModel.js" as Model

Item {
  id: root

  property var overlay: null
  property color foreground: Color.popups.text
  visible: overlay && overlay.tab === "today" && overlay.focusId
  implicitHeight: visible ? column.implicitHeight : 0

  readonly property string appId: overlay ? String(overlay.focusId || "") : ""
  readonly property var series: {
    if (!overlay || !overlay.view || !appId) return { points: [], max: 0 }
    return Model.appSeries(overlay.view.history || [], appId, Model.namedAppIds(overlay.slices))
  }
  readonly property string appLabel: {
    if (appId === "other") return "Other"
    var rows = overlay ? (overlay.apps || []) : []
    for (var i = 0; i < rows.length; i++)
      if (rows[i].id === appId) return rows[i].name || rows[i].id || appId
    return appId
  }
  readonly property string lineColor: overlay ? (Model.fillForId(overlay.slices, appId) || Color.accent) : Color.accent
  readonly property int hoverIndex: _hoverIndex
  property int _hoverIndex: -1

  Column {
    id: column
    width: parent.width
    spacing: Style.space(6)

  Text {
    id: header
    width: parent.width
    text: appLabel + "  ·  last 14 days"
    color: root.foreground
    opacity: 0.55
    font.family: Style.font.family
    font.pixelSize: Style.font.caption
    font.bold: true
    font.letterSpacing: 0.4
  }

  Canvas {
    id: plot
    width: parent.width
    height: Style.space(84)
    renderTarget: Canvas.FramebufferObject
    antialiasing: true

    onWidthChanged: requestPaint()
    onHeightChanged: requestPaint()

    Connections {
      target: root
      function onSeriesChanged() { plot.requestPaint() }
      function onLineColorChanged() { plot.requestPaint() }
      function onHoverIndexChanged() { plot.requestPaint() }
    }

    onPaint: {
      var ctx = getContext("2d")
      ctx.reset()
      ctx.clearRect(0, 0, width, height)
      var pack = root.series || {}
      var pts = pack.points || []
      if (pts.length < 1) return
      var max = Number(pack.max) || 0
      var padL = 2
      var padR = 2
      var padT = 8
      var padB = 16
      var w = Math.max(1, width - padL - padR)
      var h = Math.max(1, height - padT - padB)
      var n = pts.length
      var gap = n > 1 ? w / (n - 1) : 0

      function xAt(i) { return padL + (n === 1 ? w / 2 : i * gap) }
      function yAt(ms) {
        if (max <= 0) return padT + h
        return padT + h - (Math.max(0, Number(ms) || 0) / max) * h
      }

      ctx.strokeStyle = Qt.rgba(foreground.r, foreground.g, foreground.b, 0.08)
      ctx.lineWidth = 1
      ctx.beginPath()
      ctx.moveTo(padL, padT + h)
      ctx.lineTo(padL + w, padT + h)
      ctx.stroke()

      var coords = []
      var i
      for (i = 0; i < n; i++)
        coords.push({ x: xAt(i), y: yAt(pts[i].ms) })

      ctx.beginPath()
      ctx.moveTo(coords[0].x, padT + h)
      for (i = 0; i < n; i++) ctx.lineTo(coords[i].x, coords[i].y)
      ctx.lineTo(coords[n - 1].x, padT + h)
      ctx.closePath()
      var fill = String(root.lineColor || "#64748B")
      ctx.fillStyle = root.hexAlpha(fill, 0.16)
      ctx.fill()

      ctx.beginPath()
      ctx.moveTo(coords[0].x, coords[0].y)
      for (i = 1; i < n; i++) ctx.lineTo(coords[i].x, coords[i].y)
      ctx.strokeStyle = fill
      ctx.lineWidth = 1.8
      ctx.lineJoin = "round"
      ctx.lineCap = "round"
      ctx.stroke()

      for (i = 0; i < n; i++) {
        var hot = root.hoverIndex === i || pts[i].isToday
        var r = hot ? 3.2 : 2.1
        ctx.beginPath()
        ctx.arc(coords[i].x, coords[i].y, r, 0, Math.PI * 2)
        ctx.fillStyle = fill
        ctx.globalAlpha = hot ? 1 : (pts[i].ms > 0 ? 0.85 : 0.35)
        ctx.fill()
        ctx.globalAlpha = 1
      }
    }

    MouseArea {
      anchors.fill: parent
      hoverEnabled: true
      onExited: root._hoverIndex = -1
      onPositionChanged: function(mouse) {
        var pts = (root.series && root.series.points) || []
        if (!pts.length) { root._hoverIndex = -1; return }
        var padL = 2
        var padR = 2
        var w = Math.max(1, plot.width - padL - padR)
        var n = pts.length
        var gap = n > 1 ? w / (n - 1) : 0
        var i = n === 1 ? 0 : Math.round((mouse.x - padL) / gap)
        if (i < 0) i = 0
        if (i >= n) i = n - 1
        root._hoverIndex = i
      }
    }
  }

  Text {
    id: hint
    width: parent.width
    wrapMode: Text.WordWrap
    topPadding: Math.ceil(font.pixelSize * 0.15)
    bottomPadding: Math.ceil(font.pixelSize * 0.25)
    text: {
      var pts = (root.series && root.series.points) || []
      if (root.hoverIndex >= 0 && root.hoverIndex < pts.length) {
        var p = pts[root.hoverIndex]
        return (p.isToday ? "Today" : (p.label || "")) + "  ·  " + Format.fmt(p.ms)
      }
      if (!pts.length) return "No history yet"
      return "Click another app to compare  ·  hover a point for a day"
    }
    color: root.foreground
    opacity: 0.4
    font.family: Style.font.family
    font.pixelSize: Style.font.caption
  }

  }

  function hexAlpha(hex, a) {
    var s = String(hex || "").replace(/[#\s]/g, "")
    if (s.length === 8) s = s.substring(0, 6)
    var r = parseInt(s.substring(0, 2), 16) / 255
    var g = parseInt(s.substring(2, 4), 16) / 255
    var b = parseInt(s.substring(4, 6), 16) / 255
    return Qt.rgba(r || 0, g || 0, b || 0, a)
  }
}
