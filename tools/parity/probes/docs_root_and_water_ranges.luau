-- Numbers the reference keeps within a range: Terrain.WaterWaveSize 0 to 1, WaterWaveSpeed 0 to 100,
-- Workspace.AirTurbulenceIntensity 0 to 1; a value inside is kept.
local Terrain = workspace.Terrain
local function Show(Object, Name, Inside, Below, Above, Low, High)
	Object[Name] = Inside
	local Kept = math.abs(Object[Name] - Inside) < 1e-3
	local In = true
	for _, Value in { Below, Above } do
		pcall(function()
			Object[Name] = Value
		end)
		In = In and Object[Name] >= Low and Object[Name] <= High
	end
	print(Name, "keeps", Inside, Kept, "stays in range:", In)
end
-- docs: https://create.roblox.com/docs/reference/engine/classes/Terrain#WaterWaveSize: "This is currently constrained to between 0 and 1."
Show(Terrain, "WaterWaveSize", 0.25, -3, 7, 0, 1)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Terrain#WaterWaveSpeed: "This is currently constrained to between 0 and 100."
Show(Terrain, "WaterWaveSpeed", 30, -3, 700, 0, 100)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Workspace#AirTurbulenceIntensity: "Ranges from 0 to 1, with a value of 0 disabling turbulence and a value of 1 providing the most intense turbulence."
Show(workspace, "AirTurbulenceIntensity", 0.5, -3, 7, 0, 1)
