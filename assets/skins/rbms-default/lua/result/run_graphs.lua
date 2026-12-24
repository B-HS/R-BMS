local theme = require("lua.theme")
local props = require("lua.props")
local ui = require("lua.ui")
local parts = require("lua.parts")
local layout = require("lua.result.layout")
local i18n = require("lua.i18n")

local run_graphs = {}

local CAPTION_GAP = 28
local PACE = { caption_top = 136, height = 320, name_width = 260, diff_width = 96, note_gap = 10, line_width = 2 }
local DOTS = { caption_top = 540, height = 340, legend_gap = 12, side_width = 64, side_gap = 8 }
local LEAN = { top = 934, width = 300, chip = 12, chip_gap = 10 }
local PACE_COLORS = {
    aheadColor = theme.tone.blue,
    behindColor = theme.tone.red,
    zeroColor = theme.color.sub,
    lostColor = theme.tone.yellow,
}
local JUDGES = parts.judge_graph_legend.beat
local JUDGE_FIELDS = { "PGColor", "GRColor", "GDColor", "BDColor", "PRColor" }
local HUNDREDTHS = 100
local LEANS = {
    { ref = props.extension_number.KEY_LEAN, text = i18n.template("result_key_lean"), h = 12 },
    { ref = props.extension_number.SCRATCH_LEAN, text = i18n.template("result_scratch_lean"), h = 4 },
}

local function appear(opts)
    return layout.on_page(props.extension.SECOND_RESULT_GRAPHS, opts)
end

local function pace(s, main_state, right)
    local size = theme.type.caption
    parts.caption(s, i18n.t("result_against_target"), { x = right.x, top = PACE.caption_top, w = right.w }, appear())
    local diff = {
        value = function()
            local value = main_state.number(props.number.DIFF_TARGETSCORE)
            return ui.has_value(value) and string.format("%+d", value) or ""
        end,
        size = size,
        align = "right",
    }
    local edge = right.x + right.w
    s:text(diff, { x = edge - PACE.diff_width, top = PACE.caption_top, w = PACE.diff_width }, appear({ color = theme.color.text }))
    local name = {
        value = function()
            return string.upper(main_state.text(props.text.TARGET_NAME))
        end,
        size = size,
        align = "right",
        overflow = props.text_overflow.SHRINK,
    }
    s:text(name, { x = edge - PACE.diff_width - PACE.name_width, top = PACE.caption_top, w = PACE.name_width }, appear({ color = theme.color.sub }))
    local box = { x = right.x, top = PACE.caption_top + CAPTION_GAP, w = right.w, h = PACE.height }
    parts.panel(s, box, appear())
    local colors = { lineWidth = PACE.line_width }
    for field, color in pairs(PACE_COLORS) do
        colors[field] = theme.hex(color)
    end
    s:object("pacegraph", colors, box, appear())
    local note = { x = right.x, top = box.top + box.h + PACE.note_gap, w = right.w }
    for _, paced in ipairs({
        { op = props.extension.PACED_EVENLY, label = "result_target_even" },
        { op = -props.extension.PACED_EVENLY, label = "result_target_by_note" },
    }) do
        local spec = { text = i18n.t(paced.label), size = size, overflow = props.text_overflow.SHRINK }
        s:text(spec, note, appear({ op = { paced.op }, color = theme.color.muted }))
    end
end

local function dots(s, right)
    parts.caption(s, i18n.t("result_timing_by_note"), { x = right.x, top = DOTS.caption_top, w = right.w }, appear())
    parts.legend(s, right.x + right.w, DOTS.caption_top, JUDGES, appear())
    local box = { x = right.x, top = DOTS.caption_top + CAPTION_GAP, w = right.w, h = DOTS.height }
    parts.panel(s, box, appear())
    local colors = { middleColor = theme.hex(theme.color.sub) }
    for judge, field in ipairs(JUDGE_FIELDS) do
        colors[field] = theme.hex(JUDGES[judge][3])
    end
    s:object("timingdots", colors, box, appear())
    local size = theme.type.caption
    local x = box.x + box.w - DOTS.side_width - DOTS.side_gap
    for _, side in ipairs({ { "FAST", box.top + DOTS.side_gap }, { "SLOW", box.top + box.h - DOTS.side_gap - size } }) do
        s:text({ text = side[1], size = size, align = "right" }, { x = x, top = side[2], w = DOTS.side_width }, appear({ color = theme.color.muted }))
    end
end

local function leans(s, main_state, right)
    local size = theme.type.caption
    for index, lean in ipairs(LEANS) do
        local x = right.x + (index - 1) * LEAN.width
        local value = function()
            local hundredths = main_state.number(lean.ref)
            if not ui.has_value(hundredths) then
                return ""
            end
            return lean.text(string.format("%.1f", math.abs(hundredths) / HUNDREDTHS), hundredths >= 0 and "FAST" or "SLOW")
        end
        local known = function()
            return ui.has_value(main_state.number(lean.ref))
        end
        local chip = { x = x, top = LEAN.top + (size - lean.h) / 2, w = LEAN.chip, h = lean.h }
        s:rect(chip, theme.color.sub, appear({ draw = known }))
        local text_x = x + LEAN.chip + LEAN.chip_gap
        s:text({ value = value, size = size, overflow = props.text_overflow.SHRINK }, { x = text_x, top = LEAN.top, w = LEAN.width - LEAN.chip - LEAN.chip_gap }, appear({ color = theme.color.text }))
    end
end

function run_graphs.build(s, main_state)
    local right = layout.right()
    pace(s, main_state, right)
    dots(s, right)
    leans(s, main_state, right)
end

return run_graphs
