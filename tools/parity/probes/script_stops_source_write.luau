-- parity: identity=4
-- A script's Source written after it was parented, before its turn, and its restart after that (script_stops's other cases run at
-- a game script's identity): its start runs the source it was parented with, and a restart the Source as it is then. The scripts
-- run in the game's VM and log through attributes (a client's job runs in a VM of its own). Writing Source needs identity 4.
local RS = game:GetService("ReplicatedStorage")
local Players = game:GetService("Players")
local RunService = game:GetService("RunService")
local IS_SERVER = RunService:IsServer()
local CLASS = if IS_SERVER then "Script" else "LocalScript"
local Log = Instance.new("Folder")
Log.Name = "E3Log"
Log:SetAttribute("n", 0)
Log.Parent = RS
local function L(s)
	local n = Log:GetAttribute("n") + 1
	Log:SetAttribute("n", n)
	Log:SetAttribute("l" .. n, s)
end
local HELPER = 'local function L(s) local Log = game:GetService("ReplicatedStorage").E3Log local n = Log:GetAttribute("n") + 1 Log:SetAttribute("n", n) Log:SetAttribute("l" .. n, s) end\n'
-- (a playing session has a player with a character; r-engine's harness makes them where it has none)
local player = Players.LocalPlayer or Players:GetPlayers()[1]
if not player then
	-- (r-engine's server run has none: its harness lets one in, Context.Join; the real engine's job has no Context)
	player = Context.Join()
end
local since = time()
while not player.Character and time() - since < 5 do
	task.wait()
end
if not player.Character then
	local model = Instance.new("Model")
	model.Name = player.Name
	player.Character = model
	model.Parent = workspace
end
local CHARACTER = player.Character
local PG = if IS_SERVER then game:GetService("ServerScriptService") else player:FindFirstChildOfClass("PlayerGui")
local PACK = player:FindFirstChildOfClass("Backpack")
local OFF = RS
local function make(name, body)
	local s = Instance.new(CLASS)
	s.Name = name
	s.Source = HELPER .. body
	return s
end
local Window = 0
local beat = RunService.Heartbeat:Connect(function()
	if Window > 0 then
		L("HB")
		Window -= 1
	end
end)
local function frames(n)
	Window = n
	while Window > 0 do
		task.wait()
	end
end
local function dump(title)
	print("== " .. title)
	for i = 1, Log:GetAttribute("n") do
		print(Log:GetAttribute("l" .. i))
	end
	Log:SetAttribute("n", 0)
end
task.wait(0.1)

-- (as script_stops's section 4 has it, with the other scripts parented in the same stretch)
do
	local b = make("Bsrc", 'L("Bsrc start, first source")')
	b.Parent = PG
	b.Source = HELPER .. 'L("Bsrc start, second source")'
	local c = make("Btwice", 'L("Btwice start")')
	c.Parent = PG
	c.Parent = PACK
	c.Parent = PG
	frames(1)
	L("a restart runs the Source as it is then")
	b.Enabled = false
	b.Enabled = true
	frames(1)
	for _, x in { b, c } do
		x:Destroy()
	end
end
dump("restarts")
beat:Disconnect()
Log:Destroy()
