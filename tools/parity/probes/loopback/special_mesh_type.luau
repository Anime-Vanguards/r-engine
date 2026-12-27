-- parity: loopback
-- parity-page: networking group="Replication"
-- members: SpecialMesh.MeshType, FileMesh.MeshId, FileMesh.TextureId
-- What a client has as the MeshType of a server's SpecialMesh whose MeshId or TextureId was written before its MeshType: meshes made
-- before the player joins (the join's copy) and after it, meshes the client has when the server writes both in one frame, with what
-- their copies hear, and those meshes taken to ServerStorage and back, with other values too (recorded in Studio's play test, by hand)
local Storage = game:GetService("ReplicatedStorage")
local Hidden = game:GetService("ServerStorage")
local Id, Other = "rbxassetid://1", "rbxassetid://2"
local Shape = Enum.MeshType
local CASES = {
	{ "mesh-id", function(Mesh) Mesh.MeshId = Id end },
	{ "mesh-id-then-shape", function(Mesh) Mesh.MeshId = Id Mesh.MeshType = Shape.Sphere end },
	{ "shape-then-mesh-id", function(Mesh) Mesh.MeshType = Shape.Sphere Mesh.MeshId = Id end },
	{ "texture-id-then-shape", function(Mesh) Mesh.TextureId = Id Mesh.MeshType = Shape.Brick end },
	{ "both-then-shape", function(Mesh) Mesh.MeshId = Id Mesh.TextureId = Id Mesh.MeshType = Shape.Sphere end },
	{ "shape-mesh-id-shape", function(Mesh) Mesh.MeshType = Shape.Sphere Mesh.MeshId = Id Mesh.MeshType = Shape.Brick end },
	{ "mesh-id-then-head", function(Mesh) Mesh.MeshId = Id Mesh.MeshType = Shape.Head end },
	{ "shape", function(Mesh) Mesh.MeshType = Shape.Sphere end },
}
local function Show(When, Root, Heard)
	for _, Case in CASES do
		local Mesh = Root:FindFirstChild(Case[1])
		local Line = `{When} {Case[1]}: {if Mesh then `{Mesh.MeshType.Name} [{Mesh.MeshId}] [{Mesh.TextureId}]` else "nil"}`
		print(if Heard then `{Line} heard {table.concat(Heard[Case[1]], " ")}` else Line)
	end
end
--- server
local function Folder(Name, Parent)
	local Made = Instance.new("Folder")
	Made.Name = Name
	Made.Parent = Parent
	return Made
end
local function Make(Name, Write)
	local Root = Folder(Name, Storage)
	for _, Case in CASES do
		local Mesh = Instance.new("SpecialMesh")
		Mesh.Name = Case[1]
		if Write then
			Case[2](Mesh)
		end
		Mesh.Parent = Root
	end
	return Root
end
local Joined, Live = Make("Joined", true), Make("Live", false)
P.player()
P.meet("joined")
Show("joined", Joined)
P.meet("joined seen")
local Later = Make("Later", true)
P.meet("later")
Show("later", Later)
P.meet("later seen")
for _, Case in CASES do
	Case[2](Live[Case[1]])
end
P.meet("written")
Show("written", Live)
P.meet("written seen")
local Away = Folder("Away", Hidden)
for _, Case in CASES do
	Live[Case[1]].Parent = Away
end
task.wait(0.5)
for _, Case in CASES do
	Away[Case[1]].Parent = Live
end
P.meet("back")
Show("back", Live)
P.meet("back seen")
for _, Case in CASES do
	Live[Case[1]].Parent = Away
end
task.wait(0.5)
for _, Case in CASES do
	local Mesh = Away[Case[1]]
	Mesh.MeshId = Other
	Mesh.MeshType = Shape.Wedge
	Mesh.Parent = Live
end
P.meet("back changed")
Show("back changed", Live)
P.meet("done")
--- client
local Heard = {}
local function Listen(Root)
	for _, Case in CASES do
		local Name = Case[1]
		local Mesh = Root:WaitForChild(Name)
		Heard[Name] = {}
		Mesh.Changed:Connect(function(Property)
			table.insert(Heard[Name], Property)
		end)
	end
end
local function Quiet()
	for Name in Heard do
		Heard[Name] = {}
	end
end
P.meet("joined")
task.wait(0.5)
Show("joined", Storage.Joined)
local Live = Storage.Live
Listen(Live)
P.meet("joined seen")
P.meet("later")
task.wait(0.5)
Show("later", Storage.Later)
P.meet("later seen")
P.meet("written")
task.wait(0.5)
Show("written", Live, Heard)
Quiet()
P.meet("written seen")
P.meet("back")
task.wait(0.5)
Show("back", Live, Heard)
Quiet()
P.meet("back seen")
P.meet("back changed")
task.wait(0.5)
Show("back changed", Live, Heard)
P.meet("done")
