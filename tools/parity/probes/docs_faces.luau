-- Faces as Roblox's reference states it (expected/docs_faces.txt names the page): each Enum.NormalId passed to Faces.new
-- turns its face on, every face not passed is false, table.unpack can pass a list, and values that are not a NormalId are
-- ignored silently
-- members: Faces.new, Faces.Top, Faces.Bottom, Faces.Left, Faces.Right, Faces.Back, Faces.Front
local function Show(Value)
	return string.format(
		"top=%s bottom=%s left=%s right=%s back=%s front=%s",
		tostring(Value.Top),
		tostring(Value.Bottom),
		tostring(Value.Left),
		tostring(Value.Right),
		tostring(Value.Back),
		tostring(Value.Front)
	)
end

print("none " .. Show(Faces.new()))
-- the page's example: Faces.new(Enum.NormalId.Front, Enum.NormalId.Left)
print("front-left " .. Show(Faces.new(Enum.NormalId.Front, Enum.NormalId.Left)))
for _, Name in { "Top", "Bottom", "Left", "Right", "Back", "Front" } do
	print("only-" .. string.lower(Name) .. " " .. Show(Faces.new(Enum.NormalId[Name])))
end
print("all " .. Show(Faces.new(table.unpack(Enum.NormalId:GetEnumItems()))))
-- "The table.unpack() function can be used to unpack a table of NormalId to be included"
print("unpack " .. Show(Faces.new(table.unpack({ Enum.NormalId.Top, Enum.NormalId.Back }))))
-- "Passing values that are not a Enum.NormalId will do nothing; they are ignored silently"
print("ignored " .. P.try(function()
	return Show(Faces.new(Enum.NormalId.Right, "Top", 3, true, Enum.Axis.Y))
end))
print("ignored-only " .. P.try(function()
	return Show(Faces.new("Front", 5))
end))
print("typeof " .. typeof(Faces.new()))
