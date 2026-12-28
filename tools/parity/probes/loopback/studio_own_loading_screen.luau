-- parity: loopback
-- ReplicatedFirst:RemoveDefaultLoadingScreen "immediately removes the default Roblox loading screen": Roblox's own, and nothing of the
-- game's. A game that shows a loading screen of its own calls it with that screen up, so: the ScreenGui the server left in
-- ReplicatedFirst and its copy in PlayerGui, what each holds and whether anything leaves either in the half second after the call, on a
-- client; a second call; what a call hands back; and the same call on a server, with a ScreenGui in StarterGui beside it.
-- members: ReplicatedFirst:RemoveDefaultLoadingScreen
local ReplicatedFirst = game:GetService("ReplicatedFirst")
local function Holds(Gui)
	local Label = Gui:FindFirstChild("Text")
	return `{Gui.Name} in {Gui.Parent}, Enabled {Gui.Enabled}, DisplayOrder {Gui.DisplayOrder}, {#Gui:GetDescendants()} inside, text {Label and Label.Text}, seen {Label and Label.Visible}`
end
-- what leaves or enters `Watched` in the half second after `Call`
local function After(Label, Watched, Call)
	local Out, In = {}, {}
	local Connections = {}
	for _, At in Watched do
		table.insert(Connections, At.DescendantRemoving:Connect(function(Gone)
			table.insert(Out, Gone.Name)
		end))
		table.insert(Connections, At.DescendantAdded:Connect(function(Came)
			table.insert(In, Came.Name)
		end))
	end
	print(Label, P.try(function()
		return select("#", Call())
	end))
	task.wait(0.5)
	print(Label, "left", #Out, table.concat(Out, ","), "came", #In, table.concat(In, ","))
	for _, Connection in Connections do
		Connection:Disconnect()
	end
end
local function Remove()
	return ReplicatedFirst:RemoveDefaultLoadingScreen()
end
--- server
local Screen = Instance.new("ScreenGui")
Screen.Name = "OwnScreen"
Screen.DisplayOrder = 7
Screen.IgnoreGuiInset = true
local Text = Instance.new("TextLabel")
Text.Name = "Text"
Text.Text = "Loading"
Text.Size = UDim2.fromScale(1, 1)
Text.Parent = Screen
Screen.Parent = ReplicatedFirst
local Starter = Screen:Clone()
Starter.Name = "StarterScreen"
Starter.Parent = game:GetService("StarterGui")
P.player()
After("server call", { ReplicatedFirst, game:GetService("StarterGui") }, Remove)
print("server screen", Holds(Screen))
print("server starter", Holds(Starter))
P.meet("done")
--- client
local Player = P.player()
local PlayerGui = Player:WaitForChild("PlayerGui")
local Left = ReplicatedFirst:WaitForChild("OwnScreen")
Left:WaitForChild("Text")
-- (StarterGui's screen comes when it comes: not in the middle of a call)
PlayerGui:WaitForChild("StarterScreen"):WaitForChild("Text")
local Own = Left:Clone()
Own.Name = "Shown"
Own.Parent = PlayerGui
task.wait()
local Loaded = game:IsLoaded()
After("client call", { ReplicatedFirst, PlayerGui }, Remove)
print("client shown", Holds(Own))
print("client left", Holds(Left))
print("client loaded as before", game:IsLoaded() == Loaded)
After("client call again", { ReplicatedFirst, PlayerGui }, Remove)
print("client shown again", Holds(Own))
print("client no self", P.try(function()
	return (ReplicatedFirst :: any).RemoveDefaultLoadingScreen()
end))
P.meet("done")
