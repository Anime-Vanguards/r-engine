-- Selection as Roblox's reference states it (expected/docs_selection.txt names the page): SelectionThickness, a read-only
-- float whose default is 0.02
-- members: Selection.SelectionThickness
local Selection = game:GetService("Selection")
-- "This read-only property returns the current outline thickness as a float. The default value is 0.02."
print("thickness " .. typeof(Selection.SelectionThickness) .. " " .. string.format("%.5f", Selection.SelectionThickness))
print("thickness-read-only " .. tostring((pcall(function()
	Selection.SelectionThickness = 0.5
end))) .. " " .. string.format("%.5f", Selection.SelectionThickness))
