-- parity: capture=hand
-- ViewportFrame.LightDirection written too short to be a direction: the least length kept, its events, a clone, a tween and a style.
-- Captured by hand in a play test of an unmodified Studio 0.751, on its client and on its server, through a Studio MCP server that calls
-- documented scripting APIs only: two takes of each agree.
local function text(Value)
	return `{P.f32(Value.X)} {P.f32(Value.Y)} {P.f32(Value.Z)}`
end
local Frame = Instance.new("ViewportFrame")
print("new", text(Frame.LightDirection), Frame:IsPropertyModified("LightDirection"))
local NaN, Inf = 0 / 0, math.huge
for _, Case in {
	{ 0, 0, 0 }, { 1e-30, 0, 0 }, { 0.001, 0, 0 }, { 0.003, 0, 0 }, { 0.0031, 0, 0 }, { 0.0032, 0, 0 }, { 0, -0.0031, 0 }, { 0, -0.0032, 0 },
	{ 0, 0, 0.0031 }, { 0, 0, 0.0032 }, { 0.0018, 0.0018, 0.0018 }, { 0.0019, 0.0019, 0.0019 }, { 0.002, 0.002, 0 }, { 0.003, 0.002, 0 }, { 1, 0, 0 },
	{ 5, -3, 2 }, { 1e30, 0, 0 }, { NaN, 0, 0 }, { 0, NaN, 1 }, { Inf, 0, 0 }, { -Inf, 0, Inf },
} do
	local Value = Vector3.new(table.unpack(Case))
	Frame.LightDirection = Vector3.new(0, 1, 0)
	Frame.LightDirection = Value
	print("write", text(Value), "->", text(Frame.LightDirection), Frame:IsPropertyModified("LightDirection"))
end
-- the least length kept, to the float32
for _, Way in { Vector3.xAxis, Vector3.yAxis, -Vector3.zAxis, Vector3.new(1, 1, 0), Vector3.one, Vector3.new(1, 2, 3) } do
	local Low, High = string.unpack("<I4", string.pack("<f", 0.0001)), string.unpack("<I4", string.pack("<f", 0.01))
	while High - Low > 1 do
		local Middle = (Low + High) // 2
		local Value = Way * string.unpack("<f", string.pack("<I4", Middle))
		Frame.LightDirection = Value
		if Frame.LightDirection == Value then
			High = Middle
		else
			Low = Middle
		end
	end
	local Value = Way * string.unpack("<f", string.pack("<I4", High))
	print("least along", text(Way), "is", text(Value), "squared", P.num(Value.X * Value.X + Value.Y * Value.Y + Value.Z * Value.Z))
end
-- its events, and the ways to write it
local Fired = {}
Frame.LightDirection = Vector3.new(0, 1, 0)
task.wait()
Frame.Changed:Connect(function(Name)
	table.insert(Fired, Name)
end)
Frame:GetPropertyChangedSignal("LightDirection"):Connect(function()
	table.insert(Fired, "signal")
end)
for _, Step in { Vector3.zero, Vector3.zero, Vector3.new(0.001, 0, 0), Vector3.new(-1, -1, -1), Vector3.new(0, 1, 0) } do
	table.clear(Fired)
	Frame.LightDirection = Step
	task.wait()
	print("fires", text(Step), "|", table.concat(Fired, " "))
end
local Copy = Frame:Clone()
Frame.LightDirection = Vector3.zero
print("clone", text(Copy.LightDirection), text(Frame:Clone().LightDirection))
Frame.LightDirection = Vector3.new(0, 1, 0)
local Tween = game:GetService("TweenService"):Create(Frame, TweenInfo.new(0.05, Enum.EasingStyle.Linear), { LightDirection = Vector3.zero })
Tween:Play()
Tween.Completed:Wait()
print("tween to zero", text(Frame.LightDirection))
Frame:ResetPropertyToDefault("LightDirection")
print("reset", text(Frame.LightDirection))
local Gui, Sheet, Rule, Link = Instance.new("ScreenGui"), Instance.new("StyleSheet"), Instance.new("StyleRule"), Instance.new("StyleLink")
Rule.Selector = "ViewportFrame"
Rule:SetProperty("LightDirection", Vector3.zero)
Rule.Parent, Sheet.Parent, Link.StyleSheet, Link.Parent = Sheet, Gui, Sheet, Gui
local Styled = Instance.new("ViewportFrame")
Styled.Parent = Gui
Gui.Parent = if game:GetService("RunService"):IsClient() and game:GetService("Players").LocalPlayer then game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui") else game:GetService("StarterGui")
for _ = 1, 5 do
	task.wait()
end
print("styled zero", text(Styled:GetStyled("LightDirection")), text(Styled.LightDirection))
Gui:Destroy()
