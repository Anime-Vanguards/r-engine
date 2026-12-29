-- parity: loopback
-- parity-page: networking group="Replication"
-- A ViewportFrame's CurrentCamera is each side's own: what a server's frame reads on the client before and after a script there gives it
-- a camera, while the server moves its own camera, gives the frame another one, nil or the same again, or takes the frame away and brings it
-- back. And what Changed says of it on each side: a camera that moves changes what the frame draws through and fires nothing on the frame.
local Storage = game:GetService("ReplicatedStorage")
local CASES = { "moved", "another", "nil", "nil and back", "left alone", "away and back", "never given one, away and back" }
local function MakeCamera(Name)
	local Camera = Instance.new("Camera")
	Camera.Name, Camera.CFrame, Camera.FieldOfView = Name, CFrame.new(0, 0, 12), 40
	return Camera
end
-- What `Frame` reads, and the properties its Changed named since the last call
local function Watch(Frame)
	local Named = {}
	Frame.Changed:Connect(function(Property)
		table.insert(Named, Property)
	end)
	return function()
		task.wait(0.2)
		local Camera, Text = Frame.CurrentCamera, table.concat(Named, ", ")
		table.clear(Named)
		return `{if Camera then Camera.Name else "nil"} | Changed: {if Text == "" then "none" else Text}`
	end
end
--- server
local Views = Instance.new("Folder")
Views.Name = "ViewportCameras"
local Read = {}
for _, Case in CASES do
	local Frame = Instance.new("ViewportFrame")
	Frame.Name = Case
	Read[Case] = Watch(Frame)
	if Case ~= "never given one, away and back" then
		local Camera = MakeCamera("Server")
		Camera.Parent = Frame
		Frame.CurrentCamera = Camera
	end
	Frame.Parent = Views
	print(`{Case}, given | {Read[Case]()}`)
end
Views.Parent = Storage
P.player()
P.meet("given")
Views.moved.Server.CFrame = CFrame.new(6, 8, 16)
Views.moved.Server.FieldOfView = 60
Views.another.CurrentCamera = MakeCamera("Second")
Views["nil"].CurrentCamera = nil
Views["nil and back"].CurrentCamera = nil
local Away = { Views["away and back"], Views["never given one, away and back"] }
for _, Frame in Away do
	Frame.Parent = game:GetService("ServerStorage")
end
task.wait(0.2)
Away[1].Server.CFrame = CFrame.new(6, 8, 16)
for _, Frame in Away do
	Frame.Parent = Views
end
Views["nil and back"].CurrentCamera = Views["nil and back"].Server
for _, Case in CASES do
	print(`{Case}, written | {Read[Case]()}`)
end
P.meet("written")
P.meet("done")
Views:Destroy()
--- client
local Views = Storage:WaitForChild("ViewportCameras")
local Read, Own = {}, {}
for _, Case in CASES do
	local Frame = Views:WaitForChild(Case)
	Read[Case] = Watch(Frame)
	print(`{Case}, arrived | {Read[Case]()}`)
	Own[Case] = MakeCamera("Client")
	Frame.CurrentCamera = Own[Case]
	print(`{Case}, given | {Read[Case]()}`)
end
P.meet("given")
P.meet("written")
for _, Case in CASES do
	print(`{Case}, the server's written | {Read[Case]()}`)
	Own[Case].CFrame = CFrame.new(1, 2, 3)
	Own[Case].FieldOfView = 50
	print(`{Case}, its own moved | {Read[Case]()}`)
	Views[Case].CurrentCamera = nil
	print(`{Case}, nil | {Read[Case]()}`)
end
P.meet("done")
