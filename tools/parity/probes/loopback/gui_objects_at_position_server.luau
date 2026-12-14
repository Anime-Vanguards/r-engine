-- parity: loopback
-- GetGuiObjectsAtPosition on a server, in the PlayerGui of the player who joined: what it lists of a ScreenGui made this frame and
-- after two frames, by the PlayerGui and by the ScreenGui itself (a server's screen has no top bar).
local function At(Holder, X, Y)
	local Ok, List = pcall(function()
		return Holder:GetGuiObjectsAtPosition(X, Y)
	end)
	if not Ok then
		return "E(" .. P.err(List) .. ")"
	end
	local Names = {}
	for _, Object in List do
		table.insert(Names, Object.Name)
	end
	return "[" .. table.concat(Names, ",") .. "]"
end
--- server
local RunService = game:GetService("RunService")
local PlayerGui = P.player():WaitForChild("PlayerGui")
P.sync()
local Gui = Instance.new("ScreenGui")
Gui.Name = "PlainGui"
Gui.ResetOnSpawn = false
local Frame = Instance.new("Frame")
Frame.Name = "PlainFrame"
Frame.Position = UDim2.fromOffset(10, 10)
Frame.Size = UDim2.fromOffset(100, 100)
Frame.Parent = Gui
local Kid = Instance.new("TextLabel")
Kid.Name = "PlainKid"
Kid.Size = UDim2.fromOffset(50, 50)
Kid.Parent = Frame
Gui.Parent = PlayerGui
print("now", At(PlayerGui, 20, 20), At(Gui, 20, 20))
RunService.Heartbeat:Wait()
RunService.Heartbeat:Wait()
P.sync()
print("later", At(PlayerGui, 20, 20), At(PlayerGui, 80, 80), At(PlayerGui, 200, 200), At(Gui, 20, 20))
local Size = Frame.AbsoluteSize
print("size", P.nums(Size.X, Size.Y), At(PlayerGui, 20, 20))
Gui:Destroy()
P.meet("done")
--- client
P.meet("done")
