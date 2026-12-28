-- parity: loopback project=material-modes
-- MaterialVariant.AlphaMode ("how the alpha channel of the ColorMap is used") and MaterialPattern ("texture tiling method"), which a game
-- script may write while the game runs, unlike a variant's maps: what a new variant starts with (a SurfaceAppearance's AlphaMode beside
-- it), what the server and a client that joins get of the variant a place saves (TintMask, Organic) and a part wears, each later write
-- of the server on that client (a write of what is held is none), and a client's own write, which stays on that client until the
-- server's next change.
-- members: MaterialVariant.AlphaMode, MaterialVariant.MaterialPattern
local Service = game:GetService("MaterialService")
local New = Instance.new("MaterialVariant")
print("a new variant", New.AlphaMode.Name, New.MaterialPattern.Name, "- a new SurfaceAppearance", Instance.new("SurfaceAppearance").AlphaMode.Name)
local Steps = {
	{ "AlphaMode", Enum.AlphaMode.Transparency },
	{ "AlphaMode", Enum.AlphaMode.Overlay },
	{ "MaterialPattern", Enum.MaterialPattern.Regular },
	{ "AlphaMode", Enum.AlphaMode.Overlay },
	{ "AlphaMode", Enum.AlphaMode.Opaque },
	{ "MaterialPattern", Enum.MaterialPattern.Organic },
	{ "AlphaMode", Enum.AlphaMode.TintMask },
}
local function Shown(Variant)
	return `{Variant.AlphaMode.Name} {Variant.MaterialPattern.Name}`
end
--- server
local Variant = Service:WaitForChild("Modes")
print("the place's variant", Shown(Variant))
local Wall = Instance.new("Part")
Wall.Name = "ModesWall"
Wall.Anchored = true
Wall.Material = Enum.Material.Brick
Wall.MaterialVariant = "Modes"
Wall.Parent = workspace
P.player()
P.meet("joined")
for Index, Step in Steps do
	(Variant :: any)[Step[1]] = Step[2]
	P.meet("written" .. Index)
	P.meet("read" .. Index)
end
P.meet("client wrote")
print("after the client's own write", Shown(Variant))
Variant.AlphaMode = Enum.AlphaMode.TintMask
P.meet("same")
P.meet("same read")
Variant.AlphaMode = Enum.AlphaMode.Transparency
P.meet("other")
P.meet("other read")
--- client
local Variant = Service:WaitForChild("Modes")
local Wall = workspace:WaitForChild("ModesWall")
local Changed = {}
Variant.Changed:Connect(function(Name)
	table.insert(Changed, Name)
end)
print("joined", Shown(Variant), "worn as", Wall.Material.Name, Wall.MaterialVariant)
P.meet("joined")
for Index, Step in Steps do
	P.meet("written" .. Index)
	task.wait(0.5)
	print("the server's", Step[1], Step[2].Name, "- held", Shown(Variant), "Changed", table.concat(Changed, ","))
	table.clear(Changed)
	P.meet("read" .. Index)
end
Variant.AlphaMode = Enum.AlphaMode.Opaque
task.wait(0.5)
print("its own write", Shown(Variant), "Changed", table.concat(Changed, ","))
table.clear(Changed)
P.meet("client wrote")
P.meet("same")
task.wait(0.5)
print("the server's write of what it held", Shown(Variant), "Changed", table.concat(Changed, ","))
P.meet("same read")
P.meet("other")
task.wait(0.5)
print("the server's next change", Shown(Variant), "Changed", table.concat(Changed, ","))
P.meet("other read")
