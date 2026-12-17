-- A Camera's MaxAxisFieldOfView as Roblox's reference states it (expected/docs_camera_fov.txt names the page): the field of view
-- "along the longest viewport axis", so it follows from FieldOfView, the vertical one, by the viewport's sides, both ways
-- (DiagonalFieldOfView: docs_camera_diagonal_fov_conflict.luau)
-- members: Camera.MaxAxisFieldOfView
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Camera = workspace.CurrentCamera
local function Side()
	local Size = Camera.ViewportSize
	return Size.X, Size.Y
end
local function Degrees(Vertical, Length, Height)
	return math.deg(2 * math.atan(math.tan(math.rad(Vertical) / 2) * Length / Height))
end
local function Near(A, B)
	return math.abs(A - B) < 0.01
end
for _, Vertical in { 70, 40 } do
	Show(`from-vertical {Vertical}`, function()
		Camera.FieldOfView = Vertical
		local Width, Height = Side()
		return Near(Camera.MaxAxisFieldOfView, Degrees(Vertical, math.max(Width, Height), Height))
	end)
end
Show("from-longest", function()
	Camera.MaxAxisFieldOfView = 75
	local Width, Height = Side()
	local Vertical = Degrees(75, Height, math.max(Width, Height))
	return `{Near(Camera.MaxAxisFieldOfView, 75)} vertical {Near(Camera.FieldOfView, Vertical)}`
end)
