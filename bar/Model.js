.pragma library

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

function glyph() {
  return "󰔟"
}

function chipText(status, iconOnly, vertical) {
  if (iconOnly) return glyph()
  var label = status && status.label ? String(status.label) : "0m"
  if (vertical) return glyph()
  return glyph() + " " + label
}

function chipTooltip(status) {
  if (!status)
    return "Omascreentime · click to open"
  var label = status.label || "0m"
  if (status.tracking && status.activeLabel)
    return "Today " + label + " · " + status.activeLabel
  if (status.locked) return "Today " + label + " · locked"
  if (status.idle) return "Today " + label + " · idle"
  if (status.todayMs > 0) return "Today " + label + " · click to open"
  return "Omascreentime · no activity yet"
}

function verticalLines(status, iconOnly) {
  var lines = [glyph()]
  if (iconOnly) return lines
  var label = status && status.label ? String(status.label) : "0m"
  var parts = label.split(" ")
  for (var i = 0; i < parts.length; i++) if (parts[i]) lines.push(parts[i])
  return lines
}
