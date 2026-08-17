.pragma library

var OTHER_FILL = "#64748B"
var ARC_GAP_DEG = 1.5
var GRAY_RAMP = [50, 70, 32, 82, 40, 62, 28, 76]

function parseLine(line) {
  var text = String(line || "").replace(/^\s+|\s+$/g, "")
  if (!text) return null
  var obj
  try {
    obj = JSON.parse(text)
  } catch (e) {
    return null
  }
  if (!obj || typeof obj !== "object") return null
  if (obj.v !== undefined && obj.v !== 1) return { __badVersion: true, raw: obj }
  return obj
}

function lerp(a, b, t) {
  return a + (b - a) * t
}

function hexRgb(hex) {
  var s = String(hex || "").replace("#", "")
  if (s.length === 8) s = s.substring(0, 6)
  return {
    r: parseInt(s.substring(0, 2), 16) || 0,
    g: parseInt(s.substring(2, 4), 16) || 0,
    b: parseInt(s.substring(4, 6), 16) || 0
  }
}

function rgbToHex(r, g, b) {
  return "#" + [r, g, b].map(function(n) {
    var v = Math.max(0, Math.min(255, Math.round(n)))
    var h = v.toString(16)
    return h.length === 1 ? "0" + h : h
  }).join("")
}

function mixHex(hex, toward, t) {
  var a = hexRgb(hex)
  var b = hexRgb(toward)
  return rgbToHex(lerp(a.r, b.r, t), lerp(a.g, b.g, t), lerp(a.b, b.b, t))
}

function colorToHex(c) {
  if (typeof c === "string") return c
  if (!c) return "#64748B"
  function h(n) {
    var v = Math.max(0, Math.min(255, Math.round(Number(n) * 255)))
    var s = v.toString(16)
    return s.length === 1 ? "0" + s : s
  }
  return "#" + h(c.r) + h(c.g) + h(c.b)
}

function hexToHsl(hex) {
  var m = /^#?([0-9a-fA-F]{6})$/.exec(String(hex || "").replace(/^\s+|\s+$/g, ""))
  if (!m) return { h: 0, s: 0, l: 60 }
  var n = parseInt(m[1], 16)
  var r = ((n >> 16) & 255) / 255
  var g = ((n >> 8) & 255) / 255
  var b = (n & 255) / 255
  var max = Math.max(r, g, b)
  var min = Math.min(r, g, b)
  var h = 0
  var s = 0
  var l = (max + min) / 2
  if (max !== min) {
    var d = max - min
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0)
    else if (max === g) h = (b - r) / d + 2
    else h = (r - g) / d + 4
    h *= 60
  }
  return { h: h, s: s * 100, l: l * 100 }
}

function hslToHex(h, s, l) {
  h = ((h % 360) + 360) % 360
  s /= 100
  l /= 100
  var c = (1 - Math.abs(2 * l - 1)) * s
  var x = c * (1 - Math.abs((h / 60) % 2 - 1))
  var m = l - c / 2
  var r = 0
  var g = 0
  var b = 0
  if (h < 60) { r = c; g = x }
  else if (h < 120) { r = x; g = c }
  else if (h < 180) { g = c; b = x }
  else if (h < 240) { g = x; b = c }
  else if (h < 300) { r = x; b = c }
  else { r = c; b = x }
  function ch(v) {
    var t = Math.max(0, Math.min(255, Math.round((v + m) * 255)))
    return (t < 16 ? "0" : "") + t.toString(16)
  }
  return "#" + ch(r) + ch(g) + ch(b)
}

function sliceColors(count, accentHex) {
  var base = hexToHsl(accentHex)
  var out = []
  for (var i = 0; i < count; i++) {
    var h = base.h + i * 38
    var l = base.l
    if (base.s < 12) {
      l = GRAY_RAMP[i % GRAY_RAMP.length]
    } else if (i % 2 === 1) {
      l = Math.max(32, Math.min(80, base.l - 14))
    }
    out.push(hslToHex(h, base.s, l))
  }
  return out
}

function groupedApps(apps, maxSlices) {
  var list = apps || []
  var cap = typeof maxSlices === "number" && maxSlices > 0 ? maxSlices : 6
  if (list.length <= cap) return list.slice()
  var keep = cap - 1
  var head = []
  var tailMs = 0
  var total = 0
  var i
  for (i = 0; i < list.length; i++) {
    var ms = Number(list[i].ms) || 0
    total += ms
    if (i < keep) head.push(list[i])
    else tailMs += ms
  }
  head.push({
    id: "other",
    name: "Other",
    ms: tailMs,
    pct: total > 0 ? Math.round(tailMs * 100 / total) : 0,
    kind: "other"
  })
  return head
}

function sliceFill(index, kind, accentHex, count) {
  if (kind === "other") return OTHER_FILL
  var colors = sliceColors(typeof count === "number" ? count : index + 1, accentHex)
  return colors[index] || colors[0] || OTHER_FILL
}

function layoutSlices(apps, startAtDeg, geom) {
  var list = apps || []
  var total = 0
  var i
  for (i = 0; i < list.length; i++) total += Number(list[i].ms) || 0
  if (total <= 0 || !list.length) return []
  var gap = list.length > 1 ? (geom && geom.sliceGapDeg !== undefined ? geom.sliceGapDeg : ARC_GAP_DEG) : 0
  var innerR = geom && geom.innerR ? geom.innerR : 36
  var outerR = geom && geom.outerR ? geom.outerR : 58
  var angle = startAtDeg !== undefined ? startAtDeg : -90
  var out = []
  for (i = 0; i < list.length; i++) {
    var frac = (Number(list[i].ms) || 0) / total
    var sweep = frac * 360
    var usable = list.length > 1 ? Math.max(0, sweep - gap) : sweep
    out.push({
      id: list[i].id,
      name: list[i].name,
      ms: list[i].ms,
      pct: list[i].pct,
      kind: list[i].kind || "app",
      startDeg: angle + (list.length > 1 ? gap / 2 : 0),
      sweepDeg: usable,
      innerR: innerR,
      outerR: outerR,
      fill: list[i].fill || ""
    })
    angle += sweep
  }
  return out
}

function hitTestSlices(x, y, cx, cy, slices, hubR) {
  var dx = x - cx
  var dy = y - cy
  var dist = Math.sqrt(dx * dx + dy * dy)
  if (dist <= hubR) return { kind: "hub" }
  if (!slices || !slices.length) return { kind: "none" }
  var deg = Math.atan2(dy, dx) * 180 / Math.PI
  var i
  for (i = 0; i < slices.length; i++) {
    var s = slices[i]
    if (dist < (Number(s.innerR) || 0) || dist > (Number(s.outerR) || 0)) continue
    if (angleInSweep(deg, Number(s.startDeg) || 0, Number(s.sweepDeg) || 0))
      return { kind: "slice", slice: s }
  }
  return { kind: "none" }
}

function angleInSweep(deg, start, sweep) {
  if (sweep <= 0) return false
  var a = normalizeDeg(deg)
  var s = normalizeDeg(start)
  var d = normalizeDeg(a - s)
  return d >= 0 && d <= sweep
}

function normalizeDeg(deg) {
  var d = deg % 360
  if (d < 0) d += 360
  return d
}

function fillForId(slices, id) {
  if (!slices) return ""
  for (var i = 0; i < slices.length; i++) {
    if (slices[i].id === id) return slices[i].fill || ""
  }
  return ""
}

function sliceById(slices, id) {
  if (!slices || !id) return null
  for (var i = 0; i < slices.length; i++) {
    if (slices[i].id === id) return slices[i]
  }
  return null
}

function namedAppIds(apps) {
  var out = []
  var list = apps || []
  for (var i = 0; i < list.length; i++) {
    if (list[i] && list[i].kind !== "other" && list[i].id)
      out.push(String(list[i].id))
  }
  return out
}

function dayAppMs(day, appId, namedIds) {
  if (!day) return 0
  if (appId && appId !== "other")
    return Number((day.apps && day.apps[appId]) || 0)
  var named = namedIds || []
  var used = 0
  var i
  for (i = 0; i < named.length; i++)
    used += Number((day.apps && day.apps[named[i]]) || 0)
  return Math.max(0, (Number(day.total) || 0) - used)
}

function appSeries(history, appId, namedIds) {
  var days = history || []
  var out = []
  var max = 0
  var i
  for (i = 0; i < days.length; i++) {
    var ms = dayAppMs(days[i], appId, namedIds)
    if (ms > max) max = ms
    out.push({
      key: days[i].key,
      label: days[i].label,
      isToday: days[i].isToday === true,
      isWeekend: days[i].isWeekend === true,
      ms: ms
    })
  }
  return { points: out, max: max }
}

function weekMax(week) {
  var max = 0
  var rows = week || []
  for (var i = 0; i < rows.length; i++) {
    var ms = Number(rows[i].ms) || 0
    if (ms > max) max = ms
  }
  return max
}

if (typeof module !== "undefined" && module && module.exports) {
  module.exports = {
    parseLine: parseLine,
    layoutSlices: layoutSlices,
    hitTestSlices: hitTestSlices,
    sliceFill: sliceFill,
    sliceColors: sliceColors,
    groupedApps: groupedApps,
    hexToHsl: hexToHsl,
    hslToHex: hslToHex,
    weekMax: weekMax,
    appSeries: appSeries,
    namedAppIds: namedAppIds
  }
}
