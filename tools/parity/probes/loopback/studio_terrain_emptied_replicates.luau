-- parity: loopback
-- Which of a client's own terrain cells go when its server empties cells near them: by writing Air over its one cell, by filling
-- Air or a material where it holds nothing or the same already, and by Clear. Around each of the server's cells the client holds
-- own cells at 1 to 70 cells along each axis both ways; what is left is printed as ranges of distances. The scenes are 4,096 studs
-- apart.
-- parity-page: networking group="Replication"
local Terrain = workspace.Terrain :: any

local Reach = 70
local Axes = { { "+X", Vector3.xAxis }, { "-X", -Vector3.xAxis }, { "+Y", Vector3.yAxis }, { "-Y", -Vector3.yAxis }, { "+Z", Vector3.zAxis }, { "-Z", -Vector3.zAxis } }
-- The cell in a scene's middle: on a multiple of 256 cells, or `Shift` cells off it on every axis
local function Middle(Scene: number, Shift: number?): Vector3
	return Vector3.new(Scene * 1024, 0, 0) + Vector3.one * (Shift or 0)
end
local function Region(Cell: Vector3): Region3
	return Region3.new(Cell * 4, Cell * 4 + Vector3.one * 4)
end
local function Write(Cell: Vector3, Material: Enum.Material)
	Terrain:WriteVoxels(Region(Cell), 4, { { { Material } } }, { { { if Material == Enum.Material.Air then 0 else 1 } } })
end
local function Name(Cell: Vector3): string
	local Materials = Terrain:ReadVoxels(Region(Cell), 4)
	return Materials[1][1][1].Name
end
local function Arrives(Cell: Vector3, Material: string): boolean
	local Until = os.clock() + 10
	while Name(Cell) ~= Material do
		if os.clock() > Until then
			return false
		end
		task.wait()
	end
	return true
end
-- The client's own cells about a middle
local function Surround(At: Vector3)
	for _, Axis in Axes do
		for Distance = 1, Reach do
			Write(At + (Axis[2] :: Vector3) * Distance, Enum.Material.Snow)
		end
	end
end
-- Which distances along an axis still hold the client's Snow, as ranges
local function Left(At: Vector3, Direction: Vector3): string
	local Ranges: { string } = {}
	local First: number? = nil
	for Distance = 1, Reach + 1 do
		local Held = Distance <= Reach and Name(At + Direction * Distance) == "Snow"
		if Held and not First then
			First = Distance
		elseif First and not Held then
			table.insert(Ranges, if First == Distance - 1 then `{First}` else `{First} to {Distance - 1}`)
			First = nil
		end
	end
	return if #Ranges == 0 then "none" else table.concat(Ranges, ", ")
end
local function Report(What: string, At: Vector3)
	print(`{What}, its middle: {Name(At)}`)
	for _, Axis in Axes do
		print(`{What}, left along {Axis[1]}: {Left(At, Axis[2] :: Vector3)}`)
	end
end
-- Half a box of `Cells` cells about a middle, in studs
local function Fill(At: Vector3, Cells: number, Material: Enum.Material)
	Terrain:FillBlock(CFrame.new(At * 4 + Vector3.one * 2), Vector3.one * Cells * 4, Material)
end
--- server
-- 0 and 1: one cell, on the grid and off it. 2: nothing. 3: a box of 9 cells a side. 4 to 6: for Clear
for _, At in { Middle(0), Middle(1, 5), Middle(4), Middle(5, 5) } do
	Write(At, Enum.Material.Rock)
end
Fill(Middle(3), 9, Enum.Material.Rock)
P.meet("filled")
P.meet("surrounded")
task.wait(1)
Write(Middle(0), Enum.Material.Air)
Write(Middle(1, 5), Enum.Material.Air)
Fill(Middle(2), 41, Enum.Material.Air)
Fill(Middle(3), 9, Enum.Material.Rock)
task.wait(2)
P.meet("emptied")
P.meet("emptied read")
Terrain:Clear()
task.wait(2)
P.meet("cleared")
P.meet("cleared read")
print("cells counted after Clear: " .. Terrain:CountCells())
-- 7: a slot set after the last cell is gone, and one fill more
Terrain:SetMaterialSlot(31, Enum.Material.Slate, "", Color3.fromRGB(40, 50, 60))
Write(Middle(7), Enum.Material.Rock)
P.meet("after")
P.meet("done")
--- client
P.meet("filled")
for _, At in { Middle(0), Middle(1, 5), Middle(3), Middle(4), Middle(5, 5) } do
	print(`the server's cell arrives: {Arrives(At, "Rock")}`)
end
for _, At in { Middle(0), Middle(1, 5), Middle(2), Middle(4), Middle(5, 5), Middle(6) } do
	Surround(At)
end
-- (in and around the server's box, one cell of it turned and one beside it)
Write(Middle(3) + Vector3.xAxis * 2, Enum.Material.Snow)
Write(Middle(3) + Vector3.xAxis * 6, Enum.Material.Snow)
P.meet("surrounded")
P.meet("emptied")
Report("one cell emptied", Middle(0))
Report("one cell emptied off the grid", Middle(1, 5))
Report("Air filled where the server held nothing", Middle(2))
print(`the box filled again as it was, the client's cell in it: {Name(Middle(3) + Vector3.xAxis * 2)}`)
print(`the box filled again as it was, the client's cell beside it: {Name(Middle(3) + Vector3.xAxis * 6)}`)
P.meet("emptied read")
P.meet("cleared")
Report("Clear, about a server's cell", Middle(4))
Report("Clear, about a server's cell off the grid", Middle(5, 5))
Report("Clear, where the server held nothing", Middle(6))
print("cells counted after Clear: " .. Terrain:CountCells())
P.meet("cleared read")
P.meet("after")
print(`a fill after Clear arrives: {Arrives(Middle(7), "Rock")}`)
local HasSlot, Base, _, Tint = pcall(Terrain.GetMaterialSlot, Terrain, 31)
print("a slot set after Clear: " .. (if HasSlot and Base then `{Base} {math.round(Tint.R * 255)}, {math.round(Tint.G * 255)}, {math.round(Tint.B * 255)}` else `{HasSlot} none`))
P.meet("done")
