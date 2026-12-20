-- parity: loopback project=not-replicated
-- parity-page: networking group="Replication"
-- What of a Camera reaches a client, and of what is in one: Cameras the place saves (places/not-replicated), Cameras a server
-- script makes before the player joins (the join's copy) and after it (the live changes), under a Part, a Folder, the Workspace,
-- ReplicatedStorage and a ViewportFrame; values that name what the client lacks; and the other classes Roblox's reference tags
-- NotReplicated that a script can make, beside a Folder. Each side prints the same trees, so what both print reached the client.
-- What moves in and out of a Camera: camera_moves.luau.
local Storage = game:GetService("ReplicatedStorage")
local Hidden = game:GetService("ServerStorage")
local StarterGui = game:GetService("StarterGui")
local CLASSES = {
	"Folder",
	"AudioSearchParams",
	"ExperienceInviteOptions",
	"DataStoreOptions",
	"DataStoreSetOptions",
	"DataStoreIncrementOptions",
	"DataStoreGetOptions",
	"CustomLog",
}
-- `Root` and all below it, each list by name: "Part:Part{Beside:Folder,Cam:Camera{...}}"
local function Tree(Root)
	if not Root then
		return "nil"
	end
	local Parts = {}
	for _, Child in Root:GetChildren() do
		table.insert(Parts, Tree(Child))
	end
	table.sort(Parts)
	return `{Root.Name}:{Root.ClassName}` .. (if #Parts > 0 then "{" .. table.concat(Parts, ",") .. "}" else "")
end
-- `Root`'s children in their order
local function Order(Root)
	local Names = {}
	for _, Child in Root:GetChildren() do
		table.insert(Names, Child.Name)
	end
	return table.concat(Names, ",")
end
local function Where(Object)
	return if Object == nil then "nil" else `{Object.ClassName} {Object:GetFullName()}`
end
-- What both sides print of the Cameras made at one time
local function Show(When)
	for _, Parent in { workspace, Storage } do
		print(`{When} {Parent.Name}: {Tree(Parent:FindFirstChild(When))}`)
		print(`{When} {Parent.Name} own child: {Tree(Parent:FindFirstChild(When .. "Cam"))}`)
	end
	local Root = Storage:FindFirstChild(When)
	for _, Name in { "ToCamera", "ToInner", "ToView" } do
		local Value = Root and Root:FindFirstChild(Name)
		if Value then
			print(`{When} {Name}: {Where(Value.Value)}`)
		end
	end
	local View = Root and Root:FindFirstChild("View")
	if View then
		print(`{When} View.CurrentCamera: {Where(View.CurrentCamera)}`)
	end
	local Gui = StarterGui:FindFirstChild(When .. "Gui")
	print(`{When} StarterGui: {Tree(Gui)} CurrentCamera {Where(Gui and Gui.View.CurrentCamera)}`)
end
local function ShowGui(PlayerGui, Name)
	local Gui = PlayerGui:WaitForChild(Name, 50)
	local View = Gui and Gui:WaitForChild("View", 20)
	task.wait(0.5)
	print(`PlayerGui {Name}: {Tree(Gui)} CurrentCamera {Where(View and View.CurrentCamera)}`)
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
-- A Camera with a Part, what is in that and a Folder, parented last
local function MakeCamera(Name, Parent)
	local Camera = Make("Camera", Name, nil)
	local Inner = Make("Part", "Inner", Camera)
	Make("StringValue", "Deeper", Make("Folder", "Deep", Inner))
	Make("Folder", "Side", Camera)
	Camera.Parent = Parent
	return Camera
end
local function MakeGui(Name, Parent)
	local Gui = Make("ScreenGui", Name, nil)
	local View = Make("ViewportFrame", "View", Gui)
	Make("Folder", "Beside", View)
	View.CurrentCamera = MakeCamera("Cam", View)
	Gui.Parent = Parent
end
-- Every place a script may put a Camera, named `When`
local function MakeAll(When)
	local World = Make("Folder", When, workspace)
	local Part = Make("Part", "Part", World)
	MakeCamera("Cam", Part)
	Make("Folder", "Beside", Part)
	MakeCamera("Cam", Make("Folder", "Folder", World))
	MakeCamera(When .. "Cam", workspace)
	-- a clone of a model that holds a Camera
	local Model = Make("Model", "Model", Hidden)
	Make("Part", "Body", Model)
	MakeCamera("Cam", Model)
	local Clone = Model:Clone()
	Clone.Name = "Clone"
	Clone.Parent = World
	-- a child put into a Camera that is there already, and one taken out of a Camera beside two that were there
	Make("Part", "PutIn", Part.Cam)
	local Listed = Make("Folder", "Listed", World)
	local Taken = Make("Folder", "Taken", MakeCamera("Source", World))
	Make("Folder", "First", Listed)
	Make("Folder", "Second", Listed)
	Taken.Parent = Listed

	local Root = Make("Folder", When, Storage)
	local Camera = MakeCamera("Cam", Make("Folder", "Folder", Root))
	MakeCamera(When .. "Cam", Storage)
	Make("ObjectValue", "ToCamera", Root).Value = Camera
	Make("ObjectValue", "ToInner", Root).Value = Camera.Inner
	local View = Make("ViewportFrame", "View", Root)
	View.CurrentCamera = MakeCamera("Cam", View)
	Make("ObjectValue", "ToView", Root).Value = View
	MakeGui(When .. "Gui", StarterGui)
	local Others = Make("Folder", "Others", Root)
	for _, Class in CLASSES do
		local Ok, Object = pcall(Instance.new, Class)
		if not Ok then
			print(`{When} {Class}: {P.err(Object)}`)
			continue
		end
		Object.Name = Class
		local Filled, Refusal = pcall(Make, "Folder", "In", Object)
		if not Filled then
			print(`{When} {Class} child: {P.err(Refusal)}`)
		end
		local Placed, Error = pcall(function()
			Object.Parent = Others
		end)
		if not Placed then
			print(`{When} {Class} parent: {P.err(Error)}`)
		end
	end
	local Path = game:GetService("PathfindingService"):CreatePath()
	local Placed, Error = pcall(function()
		Path.Parent = Others
	end)
	print(`{When} Path parent: {Placed} {if Placed then "" else P.err(Error)}`)
end
MakeAll("Joined")
local Player = P.player()
P.meet("joined")
Show("Saved")
Show("Joined")
print(`Joined Listed: {Order(workspace.Joined.Listed)}`)
P.meet("joined seen")
MakeAll("Later")
P.meet("later")
Show("Later")
print(`Later Listed: {Order(workspace.Later.Listed)}`)
P.meet("later seen")
for _, Name in { "SavedGui", "JoinedGui" } do
	ShowGui(Player:WaitForChild("PlayerGui"), Name)
end
P.meet("gui seen")
--- client
P.meet("joined")
task.wait(0.5)
Show("Saved")
Show("Joined")
print(`Joined Listed: {Order(workspace.Joined.Listed)}`)
P.meet("joined seen")
P.meet("later")
task.wait(0.5)
Show("Later")
print(`Later Listed: {Order(workspace.Later.Listed)}`)
P.meet("later seen")
for _, Name in { "SavedGui", "JoinedGui" } do
	ShowGui(P.player():WaitForChild("PlayerGui"), Name)
end
P.meet("gui seen")
