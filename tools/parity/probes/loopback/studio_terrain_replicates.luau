-- parity: loopback
-- What a client has of its server's terrain: cells filled before it joined, cells filled, changed and cleared while it plays, in which
-- order they arrive beside remote events and new instances, what becomes of cells the client wrote itself, and whether a material
-- slot follows. The scenes are 2,048 studs apart, so that none shares a block of cells with another, whatever the block's size.
-- parity-page: networking group="Replication"
local Terrain = workspace.Terrain :: any
local ReplicatedStorage = game:GetService("ReplicatedStorage")

local function Origin(Scene: number): Vector3
	return Vector3.new(Scene * 2048, -256, 0)
end
local function Region(Cell: Vector3): Region3
	return Region3.new(Cell * 4, Cell * 4 + Vector3.one * 4)
end
-- The cell `Offset` cells from a scene's origin, as ReadVoxels gives it
local function Read(Scene: number, Offset: Vector3): string
	local Materials, Occupancies = Terrain:ReadVoxels(Region(Origin(Scene) / 4 + Offset), 4)
	return `{Materials[1][1][1].Name} {P.num(Occupancies[1][1][1])}`
end
local function Write(Scene: number, Offset: Vector3, Material: Enum.Material, Occupancy: number)
	Terrain:WriteVoxels(Region(Origin(Scene) / 4 + Offset), 4, { { { Material } } }, { { { Occupancy } } })
end
-- Whether a cell holds the material before ten seconds pass
local function Arrives(Scene: number, Offset: Vector3, Material: string): boolean
	local Until = os.clock() + 10
	while not string.find(Read(Scene, Offset), Material, 1, true) do
		if os.clock() > Until then
			return false
		end
		task.wait()
	end
	return true
end
-- How far from the cell the server writes, in cells, the client's own cells lie
local Distances = { 1, 2, 3, 4, 7, 8, 15, 16, 31, 32, 63, 64 }
local X, Y = Vector3.xAxis, Vector3.yAxis
--- server
local Order = Instance.new("RemoteEvent")
Order.Name = "TerrainOrder"
Order.Parent = ReplicatedStorage
-- 0: before the client joins
Terrain:FillBlock(CFrame.new(Origin(0) + Vector3.new(8, 4, 8)), Vector3.new(16, 8, 16), Enum.Material.Grass)
Terrain:FillBall(Origin(0) + Vector3.new(64, 0, 0), 10, Enum.Material.Rock)
Write(0, X * 40, Enum.Material.Water, 0.5)
P.meet("joined")
-- 1: a fill, then an event
P.meet("order")
task.wait(1)
Terrain:FillBlock(CFrame.new(Origin(1) + Vector3.one * 2), Vector3.one * 4, Enum.Material.Slate)
Order:FireClient(P.player(), "after the fill")
P.meet("order seen")
-- 2: an event, then a fill
Order:FireClient(P.player(), "before the fill")
Terrain:FillBlock(CFrame.new(Origin(2) + Vector3.one * 2), Vector3.one * 4, Enum.Material.Slate)
P.meet("order seen again")
-- 3: a fill, then a new instance
Terrain:FillBlock(CFrame.new(Origin(3) + Vector3.one * 2), Vector3.one * 4, Enum.Material.Slate)
local Mark = Instance.new("Folder")
Mark.Name = "TerrainMark"
Mark.Parent = ReplicatedStorage
P.meet("instance seen")
-- 4: the cells the client wrote, and what the server's write of one cell beside them does to them
P.meet("client wrote")
task.wait(1)
print("the client's cell on the server: " .. Read(4, X))
Write(4, Vector3.zero, Enum.Material.Rock, 1)
P.meet("server wrote beside")
P.meet("read beside")
-- 5: the server's cells the client erased, when the server writes one of them again as it was, then as another
for _, Distance in Distances do
	Write(5, X * Distance, Enum.Material.Sand, 1)
end
Write(5, Vector3.zero, Enum.Material.Sand, 1)
P.meet("server filled")
P.meet("client erased")
Write(5, Vector3.zero, Enum.Material.Sand, 1)
task.wait(2)
P.meet("same again")
P.meet("same read")
Write(5, Vector3.zero, Enum.Material.Rock, 1)
P.meet("another")
P.meet("another read")
-- 6: an occupancy as it crosses
for Index = 0, 8 do
	Write(6, X * Index, Enum.Material.Mud, Index / 8)
end
for Index = 0, 8 do
	print(`occupancy {Index}/8: {Read(6, X * Index)}`)
end
P.meet("occupancies")
P.meet("occupancies read")
-- 7: a slot
print("SetMaterialSlot: " .. tostring(pcall(Terrain.SetMaterialSlot, Terrain, 30, Enum.Material.Brick, "", Color3.fromRGB(10, 20, 30))))
P.meet("slot")
P.meet("slot read")
-- 8: a large fill, then an event
Terrain:FillBlock(CFrame.new(Origin(8) + Vector3.new(256, 32, 256)), Vector3.new(512, 64, 512), Enum.Material.Ground)
Order:FireClient(P.player(), "after the large fill")
P.meet("large read")
-- 9: Clear
Terrain:Clear()
P.meet("cleared")
P.meet("cleared read")
print("cells counted after Clear: " .. Terrain:CountCells())
P.meet("done")
--- client
-- 0, at the script's first line, and once everything came
print("at the first line: " .. Read(0, Vector3.zero))
P.meet("joined")
print("the early fill arrives: " .. tostring(Arrives(0, Vector3.zero, "Grass")))
for _, Offset in { Vector3.zero, X * 3 + Y, X * 4, X * 14, X * 16, X * 17, X * 18, X * 40 } do
	print(`early cell {Offset.X}, {Offset.Y}: {Read(0, Offset)}`)
end
local Order = ReplicatedStorage:WaitForChild("TerrainOrder")
local Heard: { [string]: string } = {}
Order.OnClientEvent:Connect(function(Name)
	if Name == "after the fill" then
		Heard[Name] = Read(1, Vector3.zero)
	elseif Name == "before the fill" then
		Heard[Name] = Read(2, Vector3.zero)
	else
		local There = 0
		for Index = 0, 127, 8 do
			There += if string.find(Read(8, X * Index), "Ground", 1, true) then 1 else 0
		end
		Heard[Name] = if There == 0 then "none" elseif There == 16 then "all" else "some"
	end
end)
local function Hear(Name: string): string
	while not Heard[Name] do
		task.wait()
	end
	return Heard[Name]
end
P.meet("order")
print("a fill made before an event, at the event: " .. Hear("after the fill"))
print("it arrives: " .. tostring(Arrives(1, Vector3.zero, "Slate")))
P.meet("order seen")
print("a fill made after an event, at the event: " .. Hear("before the fill"))
print("it arrives: " .. tostring(Arrives(2, Vector3.zero, "Slate")))
P.meet("order seen again")
ReplicatedStorage:WaitForChild("TerrainMark")
print("a fill made before an instance, once the instance is there: " .. Read(3, Vector3.zero))
print("it arrives: " .. tostring(Arrives(3, Vector3.zero, "Slate")))
P.meet("instance seen")
for _, Distance in Distances do
	Write(4, X * Distance, Enum.Material.Snow, 1)
end
P.meet("client wrote")
P.meet("server wrote beside")
print("the server's cell arrives: " .. tostring(Arrives(4, Vector3.zero, "Rock")))
task.wait(1)
for _, Distance in Distances do
	print(`the client's own cell {Distance} from the server's: {Read(4, X * Distance)}`)
end
P.meet("read beside")
P.meet("server filled")
print("the server's row arrives: " .. tostring(Arrives(5, X * 64, "Sand") and Arrives(5, Vector3.zero, "Sand")))
Write(5, Vector3.zero, Enum.Material.Air, 0)
for _, Distance in Distances do
	Write(5, X * Distance, Enum.Material.Air, 0)
end
P.meet("client erased")
P.meet("same again")
print("an erased cell the server wrote as it was: " .. Read(5, Vector3.zero))
for _, Distance in Distances do
	print(`the erased cell {Distance} from it: {Read(5, X * Distance)}`)
end
P.meet("same read")
P.meet("another")
print("an erased cell the server changed arrives: " .. tostring(Arrives(5, Vector3.zero, "Rock")))
task.wait(1)
for _, Distance in Distances do
	print(`then the erased cell {Distance} from it: {Read(5, X * Distance)}`)
end
P.meet("another read")
P.meet("occupancies")
print("the occupancies arrive: " .. tostring(Arrives(6, X * 8, "Mud")))
task.wait(1)
for Index = 0, 8 do
	print(`occupancy {Index}/8: {Read(6, X * Index)}`)
end
P.meet("occupancies read")
P.meet("slot")
task.wait(1)
local HasSlot, Base, _, Tint = pcall(Terrain.GetMaterialSlot, Terrain, 30)
print("the server's slot: " .. (if HasSlot and Base then `{Base} {math.round(Tint.R * 255)}, {math.round(Tint.G * 255)}, {math.round(Tint.B * 255)}` else `{HasSlot} none`))
P.meet("slot read")
print("a large fill made before an event, at the event: " .. Hear("after the large fill"))
print("its far corner arrives: " .. tostring(Arrives(8, Vector3.new(127, 15, 127), "Ground")))
P.meet("large read")
P.meet("cleared")
task.wait(2)
print("after the server's Clear, its cell: " .. Read(0, Vector3.zero))
print("after the server's Clear, the client's own cell 64 from the server's: " .. Read(4, X * 64))
print("cells counted after Clear: " .. Terrain:CountCells())
P.meet("cleared read")
P.meet("done")
