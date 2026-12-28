-- What a float, double or bool parameter takes beside its own type, over the services whose methods cast alike: text and booleans
-- as TweenService:SmoothDamp's times and speeds, "true" and "false" as a flag; and SmoothDamp's answers to a speed below 0 or no
-- number, and to values of two types
local TweenService = game:GetService("TweenService")
local StarterGui = game:GetService("StarterGui")
local Debris = game:GetService("Debris")
P.sync()
local NaN = 0 / 0
local function Show(Value)
	if type(Value) == "number" then return P.num(Value) end
	return tostring(Value)
end
local function Damp(Label, ...)
	local Got = table.pack(pcall(TweenService.SmoothDamp, TweenService, ...))
	if not Got[1] then
		print("damp " .. Label .. " error " .. P.err(Got[2]))
		return
	end
	print("damp " .. Label .. " " .. Show(Got[2]) .. " " .. Show(Got[3]))
end
Damp("plain", 0, 10, 0, 0.5, 4, 0.1)
Damp("speed-negative", 0, 10, 0, 0.5, -4, 0.1)
Damp("speed-zero", 0, 10, 0, 0.5, 0, 0.1)
Damp("speed-nan", 0, 10, 0, 0.5, NaN, 0.1)
Damp("speed-inf", 0, 10, 0, 0.5, math.huge, 0.1)
Damp("speed-neginf", 0, 10, 0, 0.5, -math.huge, 0.1)
Damp("time-nan", 0, 10, 0, NaN, 4, 0.1)
Damp("time-negative", 0, 10, 0, -1, 4, 0.1)
Damp("delta-nan", 0, 10, 0, 0.5, 4, NaN)
Damp("delta-negative", 0, 10, 0, 0.5, 4, -0.1)
Damp("time-text", 0, 10, 0, "0.5", 4, 0.1)
Damp("time-text-tail", 0, 10, 0, "0.5x", 4, 0.1)
Damp("time-word", 0, 10, 0, "x", 4, 0.1)
Damp("time-true", 0, 10, 0, true, 4, 0.1)
Damp("time-nil", 0, 10, 0, nil, 4, 0.1)
Damp("time-vector", 0, 10, 0, Vector3.one, 4, 0.1)
Damp("speed-text", 0, 10, 0, 0.5, "4", 0.1)
Damp("speed-true", 0, 10, 0, 0.5, true, 0.1)
Damp("speed-word", 0, 10, 0, 0.5, "x", 0.1)
Damp("delta-text", 0, 10, 0, 0.5, 4, "0.1")
Damp("delta-true", 0, 10, 0, 0.5, 4, true)
Damp("delta-word", 0, 10, 0, 0.5, 4, "x")
Damp("vector", Vector3.zero, Vector3.new(10, 0, 0), Vector3.zero, 0.5, 4, 0.1)
Damp("vector-negative", Vector3.zero, Vector3.new(10, 0, 0), Vector3.zero, 0.5, -4, 0.1)
Damp("vector-nan", Vector3.zero, Vector3.new(10, 0, 0), Vector3.zero, 0.5, NaN, 0.1)
Damp("vector2-negative", Vector2.zero, Vector2.new(10, 0), Vector2.zero, 0.5, -4, 0.1)
Damp("cframe-negative", CFrame.identity, CFrame.new(10, 0, 0), CFrame.identity, 0.5, -4, 0.1)
Damp("cframe-nan", CFrame.identity, CFrame.new(10, 0, 0), CFrame.identity, 0.5, NaN, 0.1)
Damp("target-vector2", Vector3.one, Vector2.one, Vector3.zero, 0.5, 4, 0.1)
Damp("velocity-vector2", Vector3.one, Vector3.zero, Vector2.zero, 0.5, 4, 0.1)
Damp("target-number", Vector3.one, 5, Vector3.zero, 0.5, 4, 0.1)
Damp("target-vector", 1, Vector3.one, 0, 0.5, 4, 0.1)
Damp("velocity-vector", 1, 5, Vector3.zero, 0.5, 4, 0.1)
Damp("velocity-nil", 1, 5, nil, 0.5, 4, 0.1)
Damp("target-nil", 1, nil, 0, 0.5, 4, 0.1)
Damp("target-text", 1, "5", 0, 0.5, 4, 0.1)
Damp("target-word", 1, "x", 0, 0.5, 4, 0.1)
Damp("target-true", 5, true, 0, 0.5, 4, 0.1)
Damp("velocity-text", 1, 5, "3", 0.5, 4, 0.1)
Damp("velocity-true", 1, 5, true, 0.5, 4, 0.1)
Damp("target-word-time-word", 1, "x", 0, "x", 4, 0.1)
Damp("frame-target-vector", CFrame.identity, Vector3.one, CFrame.identity, 0.5, 4, 0.1)
Damp("frame-velocity-vector", CFrame.identity, CFrame.new(1, 0, 0), Vector3.one, 0.5, 4, 0.1)
Damp("current-text", "1", 5, 0, 0.5, 4, 0.1)
Damp("speed-negative-back", 10, 0, 0, 0.5, -4, 0.1)
Damp("speed-negative-near", 0, 1, 0, 0.5, -4, 0.1)
Damp("speed-negative-near-back", 1, 0, 0, 0.5, -4, 0.1)
Damp("vector-negative-near", Vector3.zero, Vector3.xAxis, Vector3.zero, 0.5, -4, 0.1)
Damp("moving-delta-zero", 0, 10, 3, 0.5, 4, 0)
Damp("moving-delta-negative", 0, 10, 3, 0.5, 4, -0.1)
Damp("moving-time-zero", 0, 10, 3, 0, 4, 0.1)
Damp("moving-time-small", 0, 10, 3, 0.00001, 4, 0.1)
-- (the shortest smoothTime that smooths: a velocity is left only where it does)
local Low, High = 0.00001, 0.5
for _ = 1, 60 do
	local Middle = (Low + High) / 2
	local _, Velocity = TweenService:SmoothDamp(0, 10, 0, Middle, 4, Middle / 10)
	if Velocity == 0 then Low = Middle else High = Middle end
end
print("damp shortest time " .. P.num(Low) .. " " .. P.num(High))
Damp("moving-time-zero-delta-zero", 0, 10, 3, 0, 4, 0)
Damp("vector-delta-zero", Vector3.zero, Vector3.xAxis, Vector3.xAxis * 3, 0.5, 4, 0)
Damp("vector-delta-negative", Vector3.zero, Vector3.xAxis, Vector3.xAxis * 3, 0.5, 4, -0.1)
local function Value(Label, ...)
	local Ok, Got = pcall(TweenService.GetValue, TweenService, ...)
	print("value " .. Label .. " " .. (if Ok then Show(Got) else "error " .. P.err(Got)))
end
for _, Alpha in { "0.5", "0.5x", " 0.5", "x", "", "0x1", "nan", "inf", true, false } do
	Value(`{typeof(Alpha)} "{tostring(Alpha)}"`, Alpha, Enum.EasingStyle.Quad, Enum.EasingDirection.In)
end
local Folder = Instance.new("Folder")
local Inner = Instance.new("Folder")
Inner.Parent = Folder
local Deep = Instance.new("Folder")
Deep.Name = "Deep"
Deep.Parent = Inner
local function Flag(Label, Word)
	local Ok, Got = pcall(Folder.FindFirstChild, Folder, "Deep", Word)
	print("find " .. Label .. " " .. (if Ok then tostring(Got) else "error " .. P.err(Got)))
	local Done, Problem = pcall(StarterGui.SetCoreGuiEnabled, StarterGui, Enum.CoreGuiType.Chat, Word)
	print("core " .. Label .. " " .. (if Done then tostring(StarterGui:GetCoreGuiEnabled(Enum.CoreGuiType.Chat)) else "error " .. P.err(Problem)))
end
for _, Word in { "true", "false", "TRUE", "False", "", "x", "1", " true" } do Flag(`"{Word}"`, Word) end
Flag("1", 1)
Flag("0", 0)
Flag("nan", NaN)
Flag("nil", nil)
Flag("vector", Vector3.one)
Flag("cframe", CFrame.identity)
Flag("rect", Rect.new())
Flag("enum", Enum.Material)
Flag("item", Enum.Material.Plastic)
Flag("function", print)
Flag("instance", workspace)
Flag("signal", workspace.Changed)
Flag("table", {})
local function Gone(Label, ...)
	local Item = Instance.new("Folder")
	Item.Parent = workspace
	local Ok, Problem = pcall(Debris.AddItem, Debris, Item, ...)
	print("debris " .. Label .. " " .. (if Ok then "ok" else "error " .. P.err(Problem)))
	if not Ok then Item:Destroy() end
end
Gone("true", true)
Gone("text", "0.1")
Gone("text-tail", "0.1x")
Gone("word", "x")
Gone("vector", Vector3.one)
for _, Item in { newproxy(), Enum.Material, coroutine.create(print), 5, "x", CFrame.identity } do
	local Ok, Problem = pcall(Debris.AddItem, Debris, Item, 1)
	print("debris item " .. typeof(Item) .. " " .. (if Ok then "ok" else "error " .. P.err(Problem)))
end
StarterGui:SetCoreGuiEnabled(Enum.CoreGuiType.Chat, false)
