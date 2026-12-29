-- parity: loopback mouse
-- What an InputAction holds when its binding's modifier goes up (expected/loopback/input_action_modifiers.txt names the recording):
-- a stick, a stick's direction, a key and the wheel, each bound with a modifier key (InputBinding.PrimaryModifier) or a GuiButton
-- (InputBinding.UIModifier), and the wheel with neither. After each step the client lists what each action told since the last one, and
-- its state.
-- The input is a person's: in r-engine the harness's Context gives it (`mouse`), in a recording the recorder carries out each request
-- the probe leaves (tools/parity/README.md, "mouse"). The stick is the right one: a client whose player holds a gamepad alone takes the
-- left one for itself.
--- server
P.player()
P.meet("done")
--- client
local Player = P.player()
local Gui = Instance.new("ScreenGui")
Gui.IgnoreGuiInset = true
local Button = Instance.new("TextButton")
Button.Position = UDim2.fromOffset(100, 100)
Button.Size = UDim2.fromOffset(200, 100)
Button.Parent = Gui
Gui.Parent = Player:WaitForChild("PlayerGui")
local Inputs = Instance.new("InputContext")
Inputs.Parent = Player.PlayerGui
local Log = {}
local function Text(Value)
	return if typeof(Value) == "Vector2" then "(" .. P.num(Value.X) .. ", " .. P.num(Value.Y) .. ")" elseif type(Value) == "number" then P.num(Value) else tostring(Value)
end
local Actions = {}
local function Bind(Name, Type, Fields)
	local Action, Binding = Instance.new("InputAction"), Instance.new("InputBinding")
	Action.Name, Action.Type = Name, Type
	for Field, Value in Fields do
		Binding[Field] = Value
	end
	Binding.Parent = Action
	Action.Parent = Inputs
	Action.StateChanged:Connect(function(Value)
		table.insert(Log, Name .. "=" .. Text(Value))
	end)
	table.insert(Actions, Action)
end
local K, T = Enum.KeyCode, Enum.InputActionType
Bind("stick", T.Direction2D, { KeyCode = K.Thumbstick2, PrimaryModifier = K.ButtonL1 })
Bind("way", T.Bool, { KeyCode = K.Thumbstick2Right, PrimaryModifier = K.ButtonL1 })
Bind("key", T.Bool, { KeyCode = K.H, PrimaryModifier = K.J })
Bind("uistick", T.Direction2D, { KeyCode = K.Thumbstick2, UIModifier = Button })
Bind("uikey", T.Bool, { KeyCode = K.G, UIModifier = Button })
Bind("wheel", T.Direction1D, { KeyCode = K.MouseWheel, PrimaryModifier = K.J })
Bind("uiwheel", T.Direction1D, { KeyCode = K.MouseWheel, UIModifier = Button })
Bind("anywheel", T.Direction1D, { KeyCode = K.MouseWheel })
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
-- (Context is r-engine's harness alone: nil in a recording, where each request is a Folder the recorder carries out)
local Hands = if Context and Context.Key then Context else nil
local Requests = 0
local function Request(Kind, Fields)
	Requests += 1
	local Folder = Instance.new("Folder")
	Folder.Name = "ParityInput\t" .. Requests .. "\t" .. Kind .. "\t" .. Fields
	Folder.Parent = game:GetService("ReplicatedStorage")
	local Deadline = os.clock() + 20
	while Folder.Name ~= "ParityInputDone" and os.clock() < Deadline do
		task.wait()
	end
	assert(Folder.Name == "ParityInputDone", Folder.Name)
	Folder:Destroy()
end
local function Key(Code, Down)
	if Hands then
		Hands.Key(Code, Down)
	elseif string.sub(Code.Name, 1, 6) == "Button" then
		Request("GAMEPAD", "1\tbutton\t" .. Code.Value .. "\t" .. (if Down then "down" else "up"))
	else
		Request("KEY", (if Down then "down" else "up") .. "\t" .. Code.Value)
	end
end
local function Stick(Code, X, Y)
	if Hands then
		Hands.Stick(Code, X, Y)
	else
		Request("GAMEPAD", "1\taxis\t" .. Code.Value .. "\t" .. X .. "\t" .. Y .. "\t0")
	end
end
local function Press(Down)
	if Hands then
		Hands.GuiButton(Button, Down)
	else
		Request("MOUSE", "button\tleft\t" .. (if Down then "down" else "up") .. "\t200\t150")
	end
end
-- (off the button, which would take the wheel itself; back on it after, where the button is let go)
local function Wheel(Notches)
	if Hands then
		Hands.Wheel(Notches)
	else
		Request("MOUSE", "move\t600\t500")
		Request("MOUSE", "wheel\t600\t500\t" .. Notches)
		Frames(4)
		Request("MOUSE", "move\t200\t150")
	end
end
if not Hands then
	Request("GAMEPAD", "1\tconnect")
	Request("MOUSE", "move\t200\t150")
end
Frames(20)
local function Step(Label, Act, ...)
	table.clear(Log)
	Act(...)
	Frames(6)
	local States = {}
	for _, Action in Actions do
		local State = Text(Action:GetState())
		if State ~= "false" and State ~= "0" and State ~= "(0, 0)" then
			table.insert(States, Action.Name .. " " .. State)
		end
	end
	print(Label .. ": " .. (if #Log == 0 then "nothing told" else table.concat(Log, " ")) .. "; held " .. (if #States == 0 then "none" else table.concat(States, ", ")))
end
Step("stick right, no modifier", Stick, K.Thumbstick2, 1, 0)
Step("modifier down, stick held", Key, K.ButtonL1, true)
Step("stick up", Stick, K.Thumbstick2, 0, 1)
Step("stick right", Stick, K.Thumbstick2, 1, 0)
Step("modifier up, stick held", Key, K.ButtonL1, false)
Step("stick up, modifier up", Stick, K.Thumbstick2, 0, 1)
Step("modifier down again, stick held", Key, K.ButtonL1, true)
Step("stick at rest", Stick, K.Thumbstick2, 0, 0)
Step("stick right, modifier down", Stick, K.Thumbstick2, 1, 0)
Step("modifier up again", Key, K.ButtonL1, false)
Step("stick at rest, modifier up", Stick, K.Thumbstick2, 0, 0)
Step("key down, no modifier", Key, K.H, true)
Step("key's modifier down", Key, K.J, true)
Step("key up", Key, K.H, false)
Step("key down, modifier down", Key, K.H, true)
Step("key's modifier up", Key, K.J, false)
Step("key up, modifier up", Key, K.H, false)
Step("wheel, no modifier", Wheel, 1)
Step("wheel's modifier down", Key, K.J, true)
Step("wheel, modifier down", Wheel, 1)
Step("wheel's modifier up", Key, K.J, false)
Step("ui stick right, button up", Stick, K.Thumbstick2, 1, 0)
Step("ui key down, button up", Key, K.G, true)
Step("button down, both held", Press, true)
Step("ui key up", Key, K.G, false)
Step("ui key down", Key, K.G, true)
Step("ui stick up", Stick, K.Thumbstick2, 0, 1)
Step("wheel, button down", Wheel, 1)
Step("button up, both held", Press, false)
Step("ui stick right, button up again", Stick, K.Thumbstick2, 1, 0)
Step("ui key up, button up", Key, K.G, false)
Step("ui stick at rest", Stick, K.Thumbstick2, 0, 0)
P.meet("done")
