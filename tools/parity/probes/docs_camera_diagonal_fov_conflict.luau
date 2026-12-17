-- A Camera's DiagonalFieldOfView as Roblox's reference states it (expected/docs_camera_diagonal_fov_conflict.txt names the page):
-- "from one corner of the viewport to its opposite corner", so it follows from FieldOfView by the viewport's diagonal, both ways;
-- kept apart because r-engine keeps an older measurement that disagrees, until Studio is recorded
-- members: Camera.DiagonalFieldOfView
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
		return Near(Camera.DiagonalFieldOfView, Degrees(Vertical, math.sqrt(Width ^ 2 + Height ^ 2), Height))
	end)
end
Show("from-diagonal", function()
	Camera.DiagonalFieldOfView = 80
	local Width, Height = Side()
	local Vertical = Degrees(80, Height, math.sqrt(Width ^ 2 + Height ^ 2))
	return `{Near(Camera.DiagonalFieldOfView, 80)} vertical {Near(Camera.FieldOfView, Vertical)}`
end)
