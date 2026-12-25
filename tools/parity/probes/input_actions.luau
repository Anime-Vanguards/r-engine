-- The Input Action System from scripts: GetState, Fire, signals, where Fire acts, types (a playing client).
local Players = game:GetService("Players")
local PlayerGui = Players.LocalPlayer:WaitForChild("PlayerGui")
local Log = {}
local function fmt(Value)
	local Kind = typeof(Value)
	if Kind == "number" then
		return "number:" .. P.num(Value)
	elseif Kind == "Vector2" then
		return "Vector2:" .. P.f32s(Value.X, Value.Y)
	elseif Kind == "Vector3" then
		return "Vector3:" .. P.f32s(Value.X, Value.Y, Value.Z)
	end
	return Kind .. ":" .. tostring(Value)
end
local function watch(Label, Action)
	Action.StateChanged:Connect(function(...)
		local N = select("#", ...)
		table.insert(Log, Label .. " StateChanged(" .. N .. ") " .. fmt((...)) .. " now " .. fmt(Action:GetState()))
	end)
	Action.Pressed:Connect(function(...)
		table.insert(Log, Label .. " Pressed(" .. select("#", ...) .. ") now " .. fmt(Action:GetState()))
	end)
	Action.Released:Connect(function(...)
		table.insert(Log, Label .. " Released(" .. select("#", ...) .. ") now " .. fmt(Action:GetState()))
	end)
end
local function flush(Label)
	task.wait()
	task.wait()
	print(Label .. ": " .. (#Log == 0 and "(nothing)" or table.concat(Log, " | ")))
	table.clear(Log)
end
local function make(Type, Parent)
	local Context = Instance.new("InputContext")
	local Action = Instance.new("InputAction")
	if Type then
		Action.Type = Type
	end
	Action.Parent = Context
	Context.Parent = Parent
	return Context, Action
end

-- defaults
for _, Type in Enum.InputActionType:GetEnumItems() do
	local Action = Instance.new("InputAction")
	Action.Type = Type
	print("default " .. Type.Name .. " " .. fmt(Action:GetState()))
end
print("default-type " .. tostring(Instance.new("InputAction").Type))

-- where a context must be for Fire to act
local Places = {
	{ "no-context" },
	{ "context-nil", false },
	{ "ReplicatedStorage", game:GetService("ReplicatedStorage") },
	{ "Workspace", workspace },
	{ "PlayerGui", PlayerGui },
	{ "LocalPlayer", Players.LocalPlayer },
	{ "StarterGui", game:GetService("StarterGui") },
	{ "Lighting", game:GetService("Lighting") },
}
for _, Place in Places do
	local Name, Parent = Place[1], Place[2]
	local Action
	if Parent == nil then
		Action = Instance.new("InputAction")
	else
		_, Action = make(nil, Parent or nil)
	end
	watch(Name, Action)
	print("fire " .. Name .. " " .. P.try(function()
		Action:Fire(true)
		return fmt(Action:GetState()), #Log
	end))
	task.defer(function()
		table.insert(Log, "defer-marker")
	end)
	flush("after " .. Name)
	print("fire-false " .. Name .. " " .. P.try(function()
		Action:Fire(false)
		return fmt(Action:GetState()), #Log
	end))
	flush("after-false " .. Name)
end

-- enabled flags
do
	local Context, Action = make(nil, PlayerGui)
	watch("ctx-off", Action)
	Context.Enabled = false
	print("ctx-off fire " .. P.try(function()
		Action:Fire(true)
		return fmt(Action:GetState())
	end))
	flush("ctx-off")
	Context.Enabled = true
	print("ctx-on-again state " .. fmt(Action:GetState()))
	flush("ctx-on-again")
	Action:Fire(true)
	flush("ctx-on fire")
	Context.Enabled = false
	print("ctx-disabled-while-pressed state " .. fmt(Action:GetState()))
	flush("ctx-disabled-while-pressed")
	print("ctx-disabled-while-pressed later " .. fmt(Action:GetState()))
end
do
	local Context, Action = make(nil, PlayerGui)
	watch("act-off", Action)
	print("act-enabled-write " .. P.try(function()
		Action.Enabled = false
		return Action.Enabled
	end))
	print("act-off fire " .. P.try(function()
		Action:Fire(true)
		return fmt(Action:GetState())
	end))
	flush("act-off")
	Action.Enabled = true
	print("act-on-again state " .. fmt(Action:GetState()))
	flush("act-on-again")
end
do
	-- reparenting a pressed action's context away
	local Context, Action = make(nil, PlayerGui)
	watch("moved", Action)
	Action:Fire(true)
	flush("moved fire")
	Context.Parent = nil
	print("moved state " .. fmt(Action:GetState()))
	flush("moved away")
	Context.Parent = PlayerGui
	print("moved back state " .. fmt(Action:GetState()))
	flush("moved back")
end

-- each type: values, repeats, wrong values
local Cases = {
	Bool = { true, true, false, false, 1, 0, "x", Vector2.new(1, 0) },
	Direction1D = { 0.7, 0.7, 0.3, 0, -0.7, 2, -3, true, false, Vector2.new(1, 0), nil, 0 },
	Direction2D = { Vector2.new(0.6, 0.8), Vector2.new(3, 4), Vector2.zero, Vector3.new(1, 2, 3), 1, true },
	Direction3D = { Vector3.new(1, 2, 2), Vector3.new(0.1, 0, 0), Vector3.zero, Vector2.new(1, 1), 1 },
	ViewportPosition = { Vector2.new(100, 200), Vector2.new(-5, 5000), Vector3.new(1, 2, 3), 1 },
	CFrame = { CFrame.new(1, 2, 3), CFrame.identity, Vector3.new(1, 2, 3), 1, true, true, false },
}
for _, Type in Enum.InputActionType:GetEnumItems() do
	local _, Action = make(Type, PlayerGui)
	watch(Type.Name, Action)
	-- (a type a later Studio adds is named here until it has values of its own)
	if not Cases[Type.Name] then
		print(Type.Name .. " no values")
	end
	for _, Value in Cases[Type.Name] or {} do
		print(Type.Name .. " fire " .. fmt(Value) .. " " .. P.try(function()
			Action:Fire(Value)
			return fmt(Action:GetState())
		end))
		flush(Type.Name .. " " .. fmt(Value))
	end
	print(Type.Name .. " fire-nil " .. P.try(function()
		Action:Fire(nil)
		return fmt(Action:GetState())
	end))
	flush(Type.Name .. " nil")
	print(Type.Name .. " fire-noarg " .. P.try(function()
		Action:Fire()
		return fmt(Action:GetState())
	end))
	flush(Type.Name .. " noarg")
end

-- one case: an error of its own is its line, and the next case still runs
local function case(Label, Run)
	local Ok, Message = pcall(Run)
	if not Ok then
		print(Label .. " error " .. P.err(Message))
	end
end

-- order within a frame: two fires before a yield
case("twice", function()
	local _, Action = make(nil, PlayerGui)
	watch("twice", Action)
	Action:Fire(true)
	Action:Fire(false)
	print("twice state " .. fmt(Action:GetState()))
	flush("twice")
end)
case("twice1d", function()
	local _, Action1 = make(Enum.InputActionType.Direction1D, PlayerGui)
	watch("twice1d", Action1)
	Action1:Fire(0.4)
	Action1:Fire(0.9)
	Action1:Fire(0.2)
	flush("twice1d")
end)

-- bindings: an Automatic one's Fire (its Type when made), then Scriptable ones'
local function bound(Type, Props)
	local Context, Action = make(Type, PlayerGui)
	local Binding = Instance.new("InputBinding")
	for Key, Value in Props or {} do
		Binding[Key] = Value
	end
	Binding.Parent = Action
	return Action, Binding, Context
end
local Scriptable = Enum.InputBindingType.Scriptable
for _, Entry in {
	{ "bind-bool", nil, {}, { true, false, 0.7, Vector2.new(1, 0), "x" } },
	{ "bind-1d", Enum.InputActionType.Direction1D, { Type = Scriptable, Scale = 2 }, { 0.25, 0.05, 0.6, true, false, -0.3, 0 } },
	{ "bind-1d-curve", Enum.InputActionType.Direction1D, { Type = Scriptable, ResponseCurve = 2 }, { 0.5, 0.05, 1 } },
	{ "bind-2d", Enum.InputActionType.Direction2D, { Type = Scriptable, Vector2Scale = Vector2.new(2, -1) }, { Vector2.new(0.3, 0.4), Vector2.new(0.05, 0), Vector2.new(3, 4), 0.5, true } },
	{ "bind-thresh", Enum.InputActionType.Bool, { Type = Scriptable, PressedThreshold = 0.8, ReleasedThreshold = 0.4 }, { 0.7, 0.85, 0.5, 0.3, 0.9, true, false } },
} do
	local Name = Entry[1]
	case(Name, function()
		local Action, Binding = bound(Entry[2], Entry[3])
		watch(Name, Action)
		for _, Value in Entry[4] do
			print(Name .. " fire " .. fmt(Value) .. " " .. P.try(function()
				Binding:Fire(Value)
				return fmt(Action:GetState())
			end))
			flush(Name .. " " .. fmt(Value))
		end
	end)
end
print("binding-type-default " .. tostring(Instance.new("InputBinding").Type))
