-- r-engine's offline keyboard controls. Keys are resolved by ContextActionService, including
-- higher-priority actions. The render step samples those actions before PreRender.
local Player = game:GetService("Players").LocalPlayer
local Input = game:GetService("UserInputService")
local Actions = game:GetService("ContextActionService")
local RunService = game:GetService("RunService")

local Bindings = {
	moveForwardAction = Enum.PlayerActions.CharacterForward,
	moveBackwardAction = Enum.PlayerActions.CharacterBackward,
	moveLeftAction = Enum.PlayerActions.CharacterLeft,
	moveRightAction = Enum.PlayerActions.CharacterRight,
	jumpAction = Enum.PlayerActions.CharacterJump,
}
local Controls = {}
local Down = {}
local Enabled = false
local Bound = false
local Destroyed = false
local Mode = Player.DevComputerMovementMode

local function Reset()
	table.clear(Down)
end

local function Change(Name, State)
	if State == Enum.UserInputState.Begin then
		Down[Name] = 1
	elseif State == Enum.UserInputState.End or State == Enum.UserInputState.Cancel then
		Down[Name] = nil
	end
	return Enum.ContextActionResult.Pass
end

function Controls:GetMoveVector()
	if Mode == Enum.DevComputerMovementMode.ClickToMove then return Vector3.zero end
	return Vector3.new(
		(Down.moveRightAction or 0) - (Down.moveLeftAction or 0),
		0,
		(Down.moveBackwardAction or 0) - (Down.moveForwardAction or 0)
	)
end

local function Apply()
	local Character = Player.Character
	local Humanoid = Character and Character:FindFirstChildOfClass("Humanoid")
	if Humanoid then
		Player:Move(Controls:GetMoveVector(), true)
		Humanoid.Jump = Down.jumpAction ~= nil
	end
end

local function Update()
	local NextMode = Player.DevComputerMovementMode
	if Mode ~= NextMode then
		Reset()
		Mode = NextMode
	end
	local Bind = Enabled and Input.KeyboardEnabled and Mode ~= Enum.DevComputerMovementMode.Scriptable
	if Bind == Bound then return end
	Bound = Bind
	if Bind then
		for Name, Action in Bindings do
			Actions:BindActionAtPriority(Name, Change, false, Enum.ContextActionPriority.Default.Value, Action)
		end
		RunService:BindToRenderStep("r-engine keyboard", Enum.RenderPriority.Input.Value, Apply)
	else
		RunService:UnbindFromRenderStep("r-engine keyboard")
		for Name in Bindings do
			Actions:UnbindAction(Name)
		end
		Reset()
		Apply()
	end
end

function Controls:Enable(On)
	Enabled = not Destroyed and On ~= false
	Update()
end

function Controls:Disable()
	self:Enable(false)
end

-- A focused box can take the release of a key that was pressed before it got focus.
local Connections = {
	Input.TextBoxFocusReleased:Connect(Reset),
	Input.WindowFocusReleased:Connect(Reset),
	Input:GetPropertyChangedSignal("KeyboardEnabled"):Connect(Update),
	Player:GetPropertyChangedSignal("DevComputerMovementMode"):Connect(Update),
}
script.Destroying:Connect(function()
	Destroyed = true
	for _, Connection in Connections do
		Connection:Disconnect()
	end
	Controls:Disable()
end)

return {
	GetControls = function() return Controls end,
}
