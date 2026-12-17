-- Highlight.FillTransparency "between the default value of 0 (opaque) and 1 (invisible)", as Roblox's reference states it
-- (expected/docs_highlight_conflict.txt names the page), kept apart because r-engine keeps an older default that disagrees, until
-- Studio is recorded
-- members: Highlight.FillTransparency
local Highlight = Instance.new("Highlight")
print("default-FillTransparency " .. string.format("%.5f", Highlight.FillTransparency))
