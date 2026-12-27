-- Which Changed events an Attachment fires when one of its names turns it, by the turn it had and the turn it is given: a write of
-- the CFrame that leaves its Y column where it was, or where the new Axis takes it, need not name SecondaryAxis.
local Turns = {
	{ "none", CFrame.identity },
	{ "about X", CFrame.Angles(0.5, 0, 0) },
	{ "about Y", CFrame.Angles(0, 0.7, 0) },
	{ "about Z", CFrame.Angles(0, 0, 0.9) },
	{ "about all", CFrame.Angles(0.3, 1.1, -0.6) },
}
local Letters = {
	Axis = "A", WorldAxis = "a", SecondaryAxis = "S", WorldSecondaryAxis = "s", Orientation = "O", WorldOrientation = "o",
	Position = "P", WorldPosition = "p", CFrame = "C", WorldCFrame = "c",
}
local function degrees(Turn)
	local X, Y, Z = Turn:ToOrientation()
	return Vector3.new(math.deg(X), math.deg(Y), math.deg(Z))
end
local Values = {
	{ "CFrame", function(Turn) return Turn end },
	{ "Orientation", degrees },
	{ "Rotation", degrees },
	{ "WorldCFrame", function(Turn) return Turn end },
	{ "WorldOrientation", degrees },
	{ "Axis", function(Turn) return Turn.XVector end },
	{ "WorldAxis", function(Turn) return Turn.XVector end },
	{ "SecondaryAxis", function(Turn) return Turn.YVector end },
	{ "WorldSecondaryAxis", function(Turn) return Turn.YVector end },
}
print(`A Axis, a WorldAxis, S SecondaryAxis, s WorldSecondaryAxis, O Orientation, o WorldOrientation, P Position, p WorldPosition, C CFrame, c WorldCFrame`)
local Rows = {}
for _, Where in { "in no part", "in a part", "in a turned part" } do
	for _, From in Turns do
		for _, To in Turns do
			local Row = { Label = `{Where}, {From[1]} to {To[1]}`, Runs = {} }
			table.insert(Rows, Row)
			for _, Name in Values do
				local Point, Part = Instance.new("Attachment"), nil
				if Where ~= "in no part" then
					-- (kept in Runs: a part nothing holds is collected, and its attachment is then in none)
					Part = Instance.new("Part")
					Part.CFrame = if Where == "in a part" then CFrame.new(10, 4, 0) else CFrame.new(10, 4, 0) * CFrame.Angles(0.2, 0.4, 0.8)
					Point.Parent = Part
				end
				Point.CFrame = From[2] :: CFrame
				table.insert(Row.Runs, { Point = Point, Part = Part, Name = Name[1], Value = (Name[2] :: any)(To[2]), Heard = {} } :: any)
			end
		end
	end
end
task.wait()
task.wait()
for _, Row in Rows do
	for _, Run in Row.Runs do
		Run.Point.Changed:Connect(function(Name) table.insert(Run.Heard, Letters[Name] or Name) end)
		Run.Point[Run.Name] = Run.Value
	end
end
task.wait()
task.wait()
for _, Row in Rows do
	local Line = {}
	for _, Run in Row.Runs do
		table.insert(Line, `{Run.Name} {if #Run.Heard == 0 then "none" else table.concat(Run.Heard)}`)
	end
	print(`{Row.Label}: {table.concat(Line, ", ")}`)
end
