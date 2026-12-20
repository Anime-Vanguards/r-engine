-- parity: loopback
-- parity-page: networking group="Replication"
-- Moves into and out of a Camera the server made (camera_not_replicated.luau: nothing of it reaches the client), and of the Camera
-- itself: what the client's copies do, in order; a value naming what the client lacks, as that arrives later, out of a Camera and out
-- of ServerStorage; and which destroys reach the copy of a Part the client had: in a Camera, with it, or out in ServerStorage.
local Storage = game:GetService("ReplicatedStorage")
local Hidden = game:GetService("ServerStorage")
local STEPS = {
	"point at Fresh in the Camera",
	"Fresh out of the Camera",
	"Fresh back into the Camera",
	"Fresh out again",
	"Known into the Camera",
	"Known deeper in the Camera",
	"Known out of the Camera",
	"Known in and out in one frame",
	"the Camera moved with Known in it",
	"the Camera out of the containers and back",
	"Known out to ReplicatedStorage",
	"a Folder that holds a Camera moved",
	"Early out of its Camera",
	"Stored out of ServerStorage",
	"Dropped out of the Camera, no longer pointed at",
	"Mine out of the Camera, the client's own value over it",
	"Direct into the Camera",
	"Direct destroyed in the Camera",
	"Nested into a Folder in the Camera",
	"Nested's Folder destroyed",
	"Held into a Folder's Camera",
	"Held's Folder destroyed",
	"Below into the Camera",
	"Below's Camera destroyed",
	"Quick into a Camera and that destroyed in one frame",
	"Gone into a Camera, that out to ServerStorage",
	"Gone's Camera destroyed in ServerStorage",
	"Control out to ServerStorage",
	"Control destroyed in ServerStorage",
	"Through out to ServerStorage",
	"Through on into a Camera",
	"Through destroyed in the Camera",
}
local KEPT = { "Known", "Direct", "Nested", "Held", "Below", "Quick", "Gone", "Control", "Through" }
local POINTED = { "Fresh", "Early", "Stored", "Dropped", "Mine" }
local function Tree(Root)
	local Parts = {}
	for _, Child in Root:GetChildren() do
		table.insert(Parts, Tree(Child))
	end
	table.sort(Parts)
	return Root.Name .. (if #Parts > 0 then "{" .. table.concat(Parts, ",") .. "}" else "")
end
local function Where(Object)
	return if Object == nil then "nil" else Object:GetFullName()
end
--- server
local function Make(Class, Name, Parent)
	local Object = Instance.new(Class)
	Object.Name = Name
	if Object:IsA("BasePart") then
		Object.Anchored = true
		Object.Position = Vector3.new(0, 50, 0)
	end
	Object.Parent = Parent
	return Object
end
local Away = Make("Folder", "Away", Storage)
local Moves = Make("Folder", "Moves", nil)
local Kept = Make("Folder", "Kept", Moves)
local Pointers = Make("Folder", "Pointers", Moves)
local Remote = Make("RemoteEvent", "Remote", Moves)
local Parts, Points = {}, {}
for _, Name in KEPT do
	Parts[Name] = Make("Part", Name, Kept)
	Make("Folder", "Child", Parts[Name])
end
for _, Name in POINTED do
	Parts[Name] = Make("Part", Name, nil)
	Make("Folder", "Child", Parts[Name])
	Points[Name] = Make("ObjectValue", "To" .. Name, Pointers)
end
Make("ObjectValue", "ToKnown", Pointers).Value = Parts.Known
-- (named before the player joins)
local EarlyCamera = Make("Camera", "EarlyCam", Moves)
Parts.Early.Parent = EarlyCamera
Points.Early.Value = Parts.Early
Moves.Parent = workspace
local Player = P.player()
P.meet("joined")

local Camera = Make("Camera", "Cam", Moves)
for _, Name in { "Fresh", "Dropped", "Mine" } do
	Parts[Name].Parent = Camera
end
Parts.Stored.Parent = Hidden
for _, Name in { "Stored", "Dropped", "Mine" } do
	Points[Name].Value = Parts[Name]
end
local Known, Fresh = Parts.Known, Parts.Fresh
Known:SetAttribute("Step", "start")
local GoneCamera = Make("Camera", "GoneCam", Moves)
local HeldFolder = Make("Folder", "HeldIn", Moves)
local HeldCamera = Make("Camera", "HeldCam", HeldFolder)
local Acts = {
	function()
		Points.Fresh.Value = Fresh
		Remote:FireClient(Player, "in", Camera, Fresh, Known)
	end,
	function()
		Fresh:SetAttribute("Step", "out")
		Fresh.Parent = Moves
		Remote:FireClient(Player, "out", Camera, Fresh, Known)
	end,
	function()
		Fresh.Parent = Camera
		Fresh:SetAttribute("Step", "in again")
	end,
	function()
		Fresh.Parent = Moves
	end,
	function()
		Known.Parent = Camera
		Known:SetAttribute("Step", "in")
		Known.Transparency = 0.5
		Known.Child.Name = "Renamed"
		Make("Folder", "Added", Known)
	end,
	function()
		Known.Parent = Make("Folder", "Deep", Camera)
	end,
	function()
		Known.Parent = Kept
	end,
	function()
		Known.Parent = Camera
		Known.Parent = Kept
	end,
	function()
		Known.Parent = Camera
		Camera.Parent = Away
	end,
	function()
		Camera.Parent = Hidden
		task.wait(0.2)
		Camera.Parent = Moves
	end,
	function()
		Known.Parent = Away
	end,
	function()
		local Folder = Make("Folder", "Holder", Moves)
		Make("Part", "Inner", Make("Camera", "Cam", Folder))
		Make("Folder", "Beside", Folder)
		task.wait(0.2)
		Folder.Parent = Away
	end,
	function()
		Parts.Early.Parent = Moves
	end,
	function()
		Parts.Stored.Parent = Moves
	end,
	function()
		Points.Dropped.Value = nil
		task.wait(0.2)
		Parts.Dropped.Parent = Moves
	end,
	function()
		Parts.Mine.Parent = Moves
	end,
	function()
		Parts.Direct.Parent = Camera
	end,
	function()
		Parts.Direct:Destroy()
	end,
	function()
		Parts.Nested.Parent = Make("Folder", "Nest", Camera)
	end,
	function()
		Camera.Nest:Destroy()
	end,
	function()
		Parts.Held.Parent = HeldCamera
	end,
	function()
		HeldFolder:Destroy()
	end,
	function()
		Parts.Below.Parent = Camera
	end,
	function()
		Camera:Destroy()
	end,
	function()
		local Other = Make("Camera", "Other", Moves)
		Parts.Quick.Parent = Other
		Other:Destroy()
	end,
	function()
		Parts.Gone.Parent = GoneCamera
		task.wait(0.2)
		GoneCamera.Parent = Hidden
	end,
	function()
		GoneCamera:Destroy()
	end,
	function()
		Parts.Control.Parent = Hidden
	end,
	function()
		Parts.Control:Destroy()
	end,
	function()
		Parts.Through.Parent = Hidden
	end,
	function()
		Parts.Through.Parent = Make("Camera", "Last", Moves)
	end,
	function()
		Parts.Through:Destroy()
	end,
}
assert(#Acts == #STEPS)
for Index, Step in STEPS do
	P.meet(Step .. " before")
	Acts[Index]()
	P.meet(Step)
	P.meet(Step .. " seen")
end
--- client
P.meet("joined")
local Away = Storage:WaitForChild("Away")
local Moves = workspace:WaitForChild("Moves")
local Kept, Pointers = Moves:WaitForChild("Kept"), Moves:WaitForChild("Pointers")
local Log = {}
local Copies, Firsts = {}, {}
local function Watch(Object)
	Object.AncestryChanged:Connect(function(Changed, Parent)
		if Changed == Object then
			table.insert(Log, `{Object.Name} to {if Parent then Parent.Name else "nil"}`)
		end
	end)
	Object.Destroying:Connect(function()
		table.insert(Log, `{Object.Name} destroying`)
	end)
end
for _, Name in KEPT do
	Copies[Name] = Kept:WaitForChild(Name)
	Watch(Copies[Name])
end
for _, Name in { "Known", table.unpack(POINTED) } do
	local Pointer = Pointers:WaitForChild("To" .. Name)
	Pointer.Changed:Connect(function(Value)
		table.insert(Log, `{Pointer.Name} changed to {Where(Value)}`)
	end)
end
Moves.ChildAdded:Connect(function(Child)
	table.insert(Log, `{Child.Name} added`)
end)
Moves:WaitForChild("Remote").OnClientEvent:Connect(function(Name, ...)
	local Parts = {}
	for Index = 1, 3 do
		table.insert(Parts, Where((select(Index, ...))))
	end
	table.insert(Log, `remote {Name}: {table.concat(Parts, "; ")}`)
end)
task.wait(0.5)
Pointers.ToMine.Value = Away
task.wait(0.2)
table.clear(Log)
for _, Step in STEPS do
	P.meet(Step .. " before")
	P.meet(Step)
	task.wait(0.7)
	for _, Name in POINTED do
		local Now = Moves:FindFirstChild(Name)
		if Now and Now ~= Copies[Name] then
			Firsts[Name] = Firsts[Name] or Now
			Copies[Name] = Now
			Watch(Now)
			if Now ~= Firsts[Name] then
				table.insert(Log, `{Name} is a new instance`)
			end
		end
	end
	print(`{Step}: {table.concat(Log, "; ")}`)
	print(`  {Tree(Moves)} {Tree(Away)}`)
	local Kinds = {}
	for _, Name in { "Known", "Fresh", "Direct", "Nested", "Held", "Below", "Quick", "Gone", "Control", "Through" } do
		local Copy = Copies[Name]
		table.insert(Kinds, if Copy then `{Tree(Copy)} in {if Copy.Parent then Copy.Parent.Name else "nil"}` else `no {Name}`)
	end
	print(`  {table.concat(Kinds, "; ")}`)
	local Known, Fresh = Copies.Known, Copies.Fresh
	print(`  Known step {Known:GetAttribute("Step")} transparency {Known.Transparency}, Fresh step {Fresh and Fresh:GetAttribute("Step")}`)
	local Values = {}
	for _, Name in { "Known", table.unpack(POINTED) } do
		table.insert(Values, `{Name} {Where(Pointers["To" .. Name].Value)}`)
	end
	print(`  values: {table.concat(Values, "; ")}`)
	table.clear(Log)
	P.meet(Step .. " seen")
end
