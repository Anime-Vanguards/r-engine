-- parity: device=desktop rendered
-- UserInputService:CreateVirtualInput(target) at a game script's identity: what it takes and returns, and whether the object's
-- mouse and key input reaches UserInputService's events, GuiButtons (topmost at the point) and a TextBox, and when.
local UserInputService = game:GetService("UserInputService")
local Players = game:GetService("Players")
local PlayerGui = Players.LocalPlayer:WaitForChild("PlayerGui")
P.sync()

local Gui = Instance.new("ScreenGui")
Gui.Name = "VirtualGui"
Gui.ResetOnSpawn = false
local Under = Instance.new("TextButton")
Under.Name = "Under"
Under.Position = UDim2.fromOffset(100, 100)
Under.Size = UDim2.fromOffset(200, 100)
Under.Parent = Gui
local Over = Instance.new("TextButton")
Over.Name = "Over"
Over.Position = UDim2.fromOffset(150, 100)
Over.Size = UDim2.fromOffset(50, 100)
Over.ZIndex = 2
Over.Parent = Gui
local Box = Instance.new("TextBox")
Box.Name = "Box"
Box.Position = UDim2.fromOffset(400, 100)
Box.Size = UDim2.fromOffset(200, 50)
Box.Text = ""
Box.ClearTextOnFocus = false
Box.Parent = Gui
Gui.Parent = PlayerGui
local Other = Instance.new("ScreenGui")
Other.Name = "OtherGui"
Other.ResetOnSpawn = false
Other.Parent = PlayerGui
game:GetService("RunService").RenderStepped:Wait()
P.sync()

local function Describe(Value)
	local Kind = typeof(Value)
	if Kind == "Instance" then
		return "Instance(" .. Value.ClassName .. ")"
	end
	local Parts = { Kind, (string.gsub(tostring(Value), "0x%x+", "ADDR")) }
	for _, Member in { "ClassName", "Name", "Parent" } do
		local Ok, Read = pcall(function()
			return Value[Member]
		end)
		table.insert(Parts, Member .. "=" .. (if Ok then tostring(Read) else "E(" .. P.err(Read) .. ")"))
	end
	for _, Class in { "VirtualInput", "Object", "Instance" } do
		local Ok, Is = pcall(function()
			return Value:IsA(Class)
		end)
		table.insert(Parts, "IsA(" .. Class .. ")=" .. (if Ok then tostring(Is) else "E(" .. P.err(Is) .. ")"))
	end
	return table.concat(Parts, " ")
end

local Made
for _, Case in { { "none" }, { "nil", nil }, { "PlayerGui", PlayerGui }, { "ScreenGui", Gui }, { "Workspace", workspace }, { "Frame", Under }, { "string", "x" } } do
	local Results = table.pack(pcall(function()
		if Case[1] == "none" then
			return UserInputService:CreateVirtualInput()
		end
		return UserInputService:CreateVirtualInput(Case[2])
	end))
	if Results[1] then
		print("create", Case[1], "ok", Describe(Results[2]))
		if Case[1] == "ScreenGui" then
			Made = Results[2]
		end
		Made = Made or Results[2]
	else
		print("create", Case[1], "error", P.err(Results[2]))
	end
end
if not Made then
	print("no virtual input")
	Gui:Destroy()
	Other:Destroy()
	return
end

local Log = {}
local function Note(Text)
	table.insert(Log, Text)
end
local function Input(Prefix, Object, Processed)
	local Text = Prefix .. ":" .. Object.UserInputType.Name
	if Object.KeyCode ~= Enum.KeyCode.Unknown then
		Text ..= "/" .. Object.KeyCode.Name
	end
	if Object.UserInputType.Name:find("Mouse") then
		Text ..= "@" .. P.f32s(Object.Position.X, Object.Position.Y)
	end
	if Processed ~= nil then
		Text ..= "/" .. tostring(Processed)
	end
	Note(Text)
end
local Connections = {
	UserInputService.InputBegan:Connect(function(Object, Processed)
		Input("UB", Object, Processed)
	end),
	UserInputService.InputEnded:Connect(function(Object, Processed)
		Input("UE", Object, Processed)
	end),
	UserInputService.InputChanged:Connect(function(Object, Processed)
		Input("UC", Object, Processed)
	end),
	UserInputService.TextBoxFocused:Connect(function(Object)
		Note("Focused:" .. Object.Name)
	end),
}
for _, Button in { Under, Over } do
	for _, Event in { "Activated", "MouseButton1Down", "MouseButton1Up", "MouseButton1Click", "MouseEnter", "MouseLeave" } do
		table.insert(Connections, Button[Event]:Connect(function()
			Note(Button.Name .. "." .. Event)
		end))
	end
	table.insert(Connections, Button.InputBegan:Connect(function(Object)
		Input(Button.Name .. ".IB", Object)
	end))
end
local function Step(Name, Call)
	local Ok, Message = pcall(Call)
	Note("<" .. Name .. (if Ok then "" else " E(" .. P.err(Message) .. ")") .. ">")
	P.sync()
	Note("|")
	game:GetService("RunService").RenderStepped:Wait()
	P.sync()
	print("step", Name, table.concat(Log, " "), "mouse=" .. P.f32s(UserInputService:GetMouseLocation().X, UserInputService:GetMouseLocation().Y))
	table.clear(Log)
end
Step("move", function()
	Made:SendMousePosition(Vector2.new(170, 150))
end)
Step("down", function()
	Made:SendMouseButton(Vector2.new(170, 150), Enum.UserInputType.MouseButton1, true)
end)
Step("up", function()
	Made:SendMouseButton(Vector2.new(170, 150), Enum.UserInputType.MouseButton1, false)
end)
Step("click under", function()
	Made:SendMouseButton(Vector2.new(120, 150), Enum.UserInputType.MouseButton1, true)
	Made:SendMouseButton(Vector2.new(120, 150), Enum.UserInputType.MouseButton1, false)
end)
Step("delta", function()
	Made:SendMouseDelta(Vector2.new(5, 7))
end)
Step("key", function()
	Made:SendKey(true, Enum.KeyCode.E)
	Made:SendKey(false, Enum.KeyCode.E)
end)
Step("box", function()
	Made:SendMouseButton(Vector2.new(450, 120), Enum.UserInputType.MouseButton1, true)
	Made:SendMouseButton(Vector2.new(450, 120), Enum.UserInputType.MouseButton1, false)
end)
Step("text", function()
	Made:SendTextInput("hi")
end)
print("box text", '"' .. P.text(Box.Text) .. '"', tostring(Box:IsFocused()))
Step("wheel", function()
	Made:SendPointerAction(Vector2.new(170, 150), { Wheel = 1 })
end)
Step("bad", function()
	Made:SendMouseButton(Vector2.new(170, 150), Enum.KeyCode.E, true)
end)
for _, Connection in Connections do
	Connection:Disconnect()
end
Gui:Destroy()
Other:Destroy()
