-- parity: loopback
-- Members Roblox's reference tags NotReplicated, as a recording of a server and its client shows them (expected/loopback/
-- world_not_replicated.txt names it): a Decal's ColorMap and ColorMapContent and Workspace.InsertPoint written on the server,
-- read on the client once the Decal has arrived, beside the Decal's Texture and a Part's Color, which replicate; then a second
-- write on the server after the client has the Decal.
-- members: Decal.ColorMap, Decal.ColorMapContent, Workspace.InsertPoint
local function Show(Value)
	return `{Value.SourceType.Name} {tostring(Value.Uri)}`
end
--- server
P.player()
local Part = Instance.new("Part")
Part.Name = "NotReplicatedPart"
Part.Anchored = true
Part.Position = Vector3.new(0, 40, 0)
Part.Color = Color3.new(1, 0, 0)
local Decal = Instance.new("Decal")
Decal.Name = "NotReplicatedDecal"
Decal.ColorMap = "rbxassetid://123"
Decal.Texture = "rbxassetid://5"
Decal.Parent = Part
workspace.InsertPoint = Vector3.new(1, 2, 3)
Part.Parent = workspace
print(`server first: colormap {Decal.ColorMap} content {Show(Decal.ColorMapContent)} texture {Decal.Texture} insertpoint {workspace.InsertPoint}`)
P.meet("first")
P.meet("read")
Decal.ColorMapContent = Content.fromUri("rbxassetid://456")
Part.Color = Color3.new(0, 1, 0)
workspace.InsertPoint = Vector3.new(4, 5, 6)
print(`server second: colormap {Decal.ColorMap} content {Show(Decal.ColorMapContent)} insertpoint {workspace.InsertPoint}`)
P.meet("second")
P.meet("done")
workspace.InsertPoint = Vector3.zero
--- client
local Part = workspace:WaitForChild("NotReplicatedPart")
local Decal = Part:WaitForChild("NotReplicatedDecal")
P.meet("first")
print(`client first: colormap {Decal.ColorMap} content {Show(Decal.ColorMapContent)} texture {Decal.Texture} color {Part.Color} insertpoint {workspace.InsertPoint}`)
P.meet("read")
P.meet("second")
task.wait(0.5)
print(`client second: colormap {Decal.ColorMap} content {Show(Decal.ColorMapContent)} color {Part.Color} insertpoint {workspace.InsertPoint}`)
P.meet("done")
