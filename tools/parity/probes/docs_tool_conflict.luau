-- Tool.Grip as Roblox's reference states it (expected/docs_tool_conflict.txt names the pages): it holds GripPos and the rotation
-- columns GripRight (R00 R10 R20), GripUp (R01 R11 R21) and GripForward (R02 R12 R22); kept apart because r-engine keeps an older
-- default GripForward of the opposite sign, until Studio is recorded
-- members: Tool.Grip
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local function V(Vector)
	return P.nums(Vector.X, Vector.Y, Vector.Z)
end

local Tool = Instance.new("Tool")
Tool.Parent = workspace
-- Grip from a quarter turn about Y at (1, 2, 3): rows (0 0 1) (0 1 0) (-1 0 0)
Show("grip-components", function()
	Tool.Grip = CFrame.new(1, 2, 3, 0, 0, 1, 0, 1, 0, -1, 0, 0)
	return "pos " .. V(Tool.GripPos) .. " right " .. V(Tool.GripRight) .. " up " .. V(Tool.GripUp) .. " forward " .. V(Tool.GripForward)
end)
Tool:Destroy()
